//! File discovery: walk directories and pick the `.gd` (and, for scene-aware
//! renames, `.tscn`/`.tres`) files to lint or format, honoring the config's
//! `exclude`/`include` globs.
//!
//! Shared by the CLI (`src/main.rs`) and the Godot GDExtension
//! (`gdstyle-gdext`) so both apply identical selection rules.

use crate::config::Config;
use colored::Colorize;
use globset::Glob;
use std::path::{Path, PathBuf};

/// Compile pattern strings into matchers. Each pattern is tried first as
/// `**/{pattern}` (so a bare name like `addons` matches at any depth) and then
/// verbatim, so an already-anchored pattern still works. Invalid globs are
/// skipped rather than aborting the run.
fn build_glob_patterns(patterns: &[String]) -> Vec<globset::GlobMatcher> {
    patterns
        .iter()
        .filter_map(|p| {
            Glob::new(&format!("**/{}", p))
                .or_else(|_| Glob::new(p))
                .ok()
                .map(|g| g.compile_matcher())
        })
        .collect()
}

/// Decides which paths are walked and linted, combining `exclude` and
/// `include` globs. An `include` always wins over an `exclude`, regardless of
/// order, so a broad exclude (e.g. `addons`) can be carved out with a narrower
/// include (e.g. `addons/my_plugin`).
///
/// Excluding a directory normally prunes its whole subtree, so the walkers
/// can't reach a nested include by matching alone. When any include is
/// configured, they instead keep descending into excluded (non-hidden)
/// directories, carrying an inherited-exclusion flag so only force-included
/// paths beneath survive and their excluded siblings don't leak back in.
/// Hidden directories (`.godot`, `.git`, …) and hidden files are always
/// skipped regardless.
pub struct PathFilter {
    exclude: Vec<globset::GlobMatcher>,
    include: Vec<globset::GlobMatcher>,
    force_exclude: bool,
}

impl PathFilter {
    /// Build a filter from raw exclude/include pattern strings.
    pub fn new(exclude: &[String], include: &[String]) -> Self {
        Self {
            exclude: build_glob_patterns(exclude),
            include: build_glob_patterns(include),
            force_exclude: false,
        }
    }

    /// Apply `exclude`/`include` to paths named explicitly too, not only to
    /// what a directory walk finds.
    ///
    /// # Example
    /// ```
    /// use gdstyle::collect::{collect_gdscript_files, PathFilter};
    /// use std::path::PathBuf;
    ///
    /// let filter = PathFilter::new(&["tests".into()], &[]).with_force_exclude(true);
    /// let files = collect_gdscript_files(&[PathBuf::from("tests/fixtures")], &filter);
    /// assert!(files.is_empty());
    /// ```
    pub fn with_force_exclude(mut self, force_exclude: bool) -> Self {
        self.force_exclude = force_exclude;
        self
    }

    /// Build a filter from a loaded [`Config`]'s `exclude`/`include` lists.
    pub fn from_config(config: &Config) -> Self {
        Self::new(&config.exclude, &config.include)
    }

    fn is_excluded(&self, path: &str) -> bool {
        self.exclude.iter().any(|m| m.is_match(path))
    }

    fn is_included(&self, path: &str) -> bool {
        self.include.iter().any(|m| m.is_match(path))
    }

    fn has_includes(&self) -> bool {
        !self.include.is_empty()
    }

    /// Whether `path` is excluded once inherited exclusion and force-includes
    /// are resolved. An include wins over an exclude, whether the exclusion is
    /// local to `path` or inherited from an excluded ancestor.
    fn resolve_excluded(&self, path: &str, subtree_excluded: bool) -> bool {
        (subtree_excluded || self.is_excluded(path)) && !self.is_included(path)
    }

    /// Whether an explicitly named path is excluded. Each of its ancestors is
    /// resolved in turn, as a walk from the current directory would. A path
    /// under the current directory is taken relative to it, so a directory
    /// above the project never counts.
    ///
    /// The current directory is found by resolving the path's ancestors, so
    /// it is recognized through a symlink or a `..` too. What follows it is
    /// matched as written: an addon symlinked into `addons` stays excluded.
    fn excludes_explicit(&self, path: &Path) -> bool {
        if !self.force_exclude {
            return false;
        }
        let cwd = std::env::current_dir().unwrap_or_default();
        let absolute = cwd.join(path);
        let relative = std::fs::canonicalize(&cwd).ok().and_then(|cwd| {
            let project = absolute
                .ancestors()
                .find(|dir| std::fs::canonicalize(dir).is_ok_and(|dir| dir == cwd))?;
            absolute.strip_prefix(project).ok()
        });
        let mut prefix = PathBuf::new();
        let mut excluded = false;
        for component in relative.unwrap_or(path).components() {
            prefix.push(component);
            excluded = self.resolve_excluded(&prefix.to_string_lossy(), excluded);
        }
        excluded
    }
}

/// Collect every `.gd` file reachable from `paths`, applying `filter`. Explicit
/// file paths are kept unless the filter was built
/// [`with_force_exclude`](PathFilter::with_force_exclude); directories are
/// walked recursively. Hidden
/// files and directories (a name starting with `.`) are skipped inside a
/// directory, along with symbolic links and other non-regular entries. Godot skips
/// hidden files too: editor lock files such as `.#player.gd`
/// end in `.gd` too. The result is sorted for deterministic output.
///
/// A path that cannot be read (one of `paths` that does not exist, or a
/// directory that cannot be listed) is skipped with a warning on stderr. Use
/// [`collect_gdscript_files_reporting`] to be told about those instead.
///
/// # Example
/// ```no_run
/// use gdstyle::collect::{collect_gdscript_files, PathFilter};
/// use std::path::PathBuf;
///
/// let filter = PathFilter::new(&["addons".into()], &["addons/my_plugin".into()]);
/// let files = collect_gdscript_files(&[PathBuf::from("res-project")], &filter);
/// # let _ = files;
/// ```
pub fn collect_gdscript_files(paths: &[PathBuf], filter: &PathFilter) -> Vec<PathBuf> {
    collect_gdscript_files_reporting(paths, filter, &mut |path, error| {
        // Otherwise a permission error reads as "no .gd files found".
        eprintln!(
            "{}: cannot read {}: {}",
            "warning".yellow(),
            path.display(),
            error
        );
    })
}

/// [`collect_gdscript_files`], but every path that cannot be read is handed
/// to `on_unreadable` with its error, and nothing is printed. The files under
/// such a path are missing from the result, so a caller that must not pass
/// over them in silence can count the calls.
///
/// # Example
/// ```
/// use gdstyle::collect::{collect_gdscript_files_reporting, PathFilter};
/// use std::path::PathBuf;
///
/// let mut unreadable = Vec::new();
/// let files = collect_gdscript_files_reporting(
///     &[PathBuf::from("no-such-directory")],
///     &PathFilter::new(&[], &[]),
///     &mut |path, _error| unreadable.push(path.to_path_buf()),
/// );
/// assert!(files.is_empty());
/// assert_eq!(unreadable, [PathBuf::from("no-such-directory")]);
/// ```
pub fn collect_gdscript_files_reporting(
    paths: &[PathBuf],
    filter: &PathFilter,
    on_unreadable: &mut dyn FnMut(&Path, &std::io::Error),
) -> Vec<PathBuf> {
    collect_files(paths, filter, |ext| ext == "gd", on_unreadable)
}

/// Collect scene and resource files for scene-aware renames.
pub fn collect_scene_files(paths: &[PathBuf], filter: &PathFilter) -> Vec<PathBuf> {
    collect_scene_files_reporting(paths, filter, &mut |path, error| {
        eprintln!(
            "{}: cannot read {}: {}",
            "warning".yellow(),
            path.display(),
            error
        );
    })
}

/// Collect scene and resource files and report discovery failures to the caller.
pub fn collect_scene_files_reporting(
    paths: &[PathBuf],
    filter: &PathFilter,
    on_unreadable: &mut dyn FnMut(&Path, &std::io::Error),
) -> Vec<PathBuf> {
    collect_files(
        paths,
        filter,
        |ext| ext == "tscn" || ext == "tres",
        on_unreadable,
    )
}

fn collect_files(
    paths: &[PathBuf],
    filter: &PathFilter,
    matches_extension: fn(&std::ffi::OsStr) -> bool,
    on_unreadable: &mut dyn FnMut(&Path, &std::io::Error),
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        let excluded = filter.excludes_explicit(path);
        // Explicit paths may be symlinks; directory walks never follow them.
        match std::fs::metadata(path) {
            // A missing path is reported below even when it is excluded.
            Ok(_) if excluded && !filter.has_includes() => {}
            Ok(metadata) if metadata.is_dir() => {
                collect_from_directory(
                    path,
                    filter,
                    excluded,
                    matches_extension,
                    &mut files,
                    on_unreadable,
                );
            }
            Ok(metadata) if !excluded && path.extension().is_some_and(matches_extension) => {
                if metadata.is_file() {
                    files.push(path.clone());
                } else {
                    on_unreadable(path, &std::io::Error::other("not a regular file"));
                }
            }
            Ok(_) => {}
            Err(error) => on_unreadable(path, &error),
        }
    }

    files.sort();
    files.dedup();
    if paths.len() > 1 {
        // Relative, absolute and symlink arguments may name the same file.
        // Keep one path so parallel fixes cannot race to rewrite its bytes.
        let mut seen = std::collections::HashSet::new();
        files.retain(|path| {
            seen.insert(std::fs::canonicalize(path).unwrap_or_else(|_| path.clone()))
        });
    }
    files
}

fn collect_from_directory(
    dir: &Path,
    filter: &PathFilter,
    subtree_excluded: bool,
    matches_extension: fn(&std::ffi::OsStr) -> bool,
    files: &mut Vec<PathBuf>,
    on_unreadable: &mut dyn FnMut(&Path, &std::io::Error),
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            on_unreadable(dir, &error);
            return;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                on_unreadable(dir, &error);
                continue;
            }
        };
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let excluded = filter.resolve_excluded(&path.to_string_lossy(), subtree_excluded);
        if excluded && !filter.has_includes() {
            continue;
        }
        // Inspect the entry itself, not its target. Symlinks could escape the
        // walk root, revisit it through a cycle, or race a second path's write.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect_from_directory(
                &path,
                filter,
                excluded,
                matches_extension,
                files,
                on_unreadable,
            ),
            Ok(kind)
                if kind.is_file()
                    && !excluded
                    && path.extension().is_some_and(matches_extension) =>
            {
                files.push(path);
            }
            Ok(_) => {}
            Err(error) => on_unreadable(&path, &error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;
    use tempfile::TempDir;

    /// Create an empty `.gd` file at `root/rel`, making parent directories.
    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"extends Node\n").unwrap();
    }

    /// Collect `.gd` files under `root` with the given exclude/include globs,
    /// returning their paths relative to `root` with forward slashes.
    fn collected(root: &Path, exclude: &[&str], include: &[&str]) -> BTreeSet<String> {
        let to_owned = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let filter = PathFilter::new(&to_owned(exclude), &to_owned(include));
        collect_gdscript_files(&[root.to_path_buf()], &filter)
            .into_iter()
            .map(|p| {
                p.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect()
    }

    #[test]
    fn exclude_prunes_subtree_when_no_include() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "src/player.gd");
        touch(root, "addons/plugin_a/a.gd");

        let got = collected(root, &["addons"], &[]);
        assert!(got.contains("src/player.gd"), "{:?}", got);
        assert!(
            !got.iter().any(|p| p.starts_with("addons/")),
            "excluded addons must be pruned: {:?}",
            got
        );
    }

    #[test]
    fn include_carves_one_plugin_out_of_excluded_addons() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "src/player.gd");
        touch(root, "addons/my_plugin/main.gd");
        touch(root, "addons/my_plugin/nested/deep.gd");
        touch(root, "addons/third_party/lib.gd");

        let got = collected(root, &["addons"], &["addons/my_plugin"]);
        assert!(got.contains("src/player.gd"), "{:?}", got);
        assert!(got.contains("addons/my_plugin/main.gd"), "{:?}", got);
        // The whole included subtree is linted, nested files included.
        assert!(got.contains("addons/my_plugin/nested/deep.gd"), "{:?}", got);
        // A sibling plugin under the same excluded dir must not leak back in.
        assert!(!got.contains("addons/third_party/lib.gd"), "{:?}", got);
    }

    #[test]
    fn hidden_dirs_are_pruned_even_with_include_set() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, ".godot/imported/cache.gd");
        touch(root, "src/player.gd");

        // A configured include must not cause hidden dirs to be walked.
        let got = collected(root, &["addons"], &["addons/my_plugin"]);
        assert!(got.contains("src/player.gd"), "{:?}", got);
        assert!(
            !got.iter().any(|p| p.starts_with(".godot/")),
            "hidden .godot must stay pruned: {:?}",
            got
        );
    }

    #[test]
    fn include_can_reinclude_a_single_file() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "gen/keep.gd");
        touch(root, "gen/skip.gd");

        let got = collected(root, &["gen"], &["gen/keep.gd"]);
        assert!(got.contains("gen/keep.gd"), "{:?}", got);
        assert!(!got.contains("gen/skip.gd"), "{:?}", got);
    }

    #[test]
    fn hidden_files_are_skipped() {
        // Emacs writes a lock file `.#player.gd` next to `player.gd`, and
        // macOS a `._player.gd` companion. Neither is a script.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "player.gd");
        touch(root, ".#player.gd");
        touch(root, "scenes/._enemy.gd");
        touch(root, "scenes/enemy.gd");
        fs::write(root.join("scenes/main.tscn"), b"[gd_scene]\n").unwrap();
        fs::write(root.join("scenes/._main.tscn"), b"\0").unwrap();

        let got = collected(root, &[], &[]);
        let expected: BTreeSet<String> = ["player.gd", "scenes/enemy.gd"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(got, expected);

        let scenes = collect_scene_files(&[root.to_path_buf()], &PathFilter::new(&[], &[]));
        assert_eq!(scenes, [root.join("scenes/main.tscn")]);
    }

    #[test]
    fn a_hidden_file_named_explicitly_is_kept() {
        let tmp = TempDir::new().unwrap();
        touch(tmp.path(), ".hidden.gd");
        let hidden = tmp.path().join(".hidden.gd");

        let got = collect_gdscript_files(std::slice::from_ref(&hidden), &PathFilter::new(&[], &[]));
        assert_eq!(got, [hidden]);
    }

    #[test]
    fn force_exclude_applies_to_explicit_paths() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "main.gd");
        touch(root, "addons/other/o.gd");
        touch(root, "addons/mine/m.gd");
        let paths = [
            root.join("main.gd"),
            root.join("addons/other/o.gd"),
            root.join("addons/mine/m.gd"),
        ];
        let filter = |include: &[String]| PathFilter::new(&["addons".to_string()], include);

        assert_eq!(collect_gdscript_files(&paths, &filter(&[])).len(), 3);

        let forced = filter(&[]).with_force_exclude(true);
        assert_eq!(
            collect_gdscript_files(&paths, &forced),
            [root.join("main.gd")]
        );
        assert!(collect_gdscript_files(&[root.join("addons")], &forced).is_empty());

        // An include still wins, for a file and beneath a named directory.
        let forced = filter(&["addons/mine".to_string()]).with_force_exclude(true);
        let mine = root.join("addons/mine/m.gd");
        assert_eq!(
            collect_gdscript_files(&paths, &forced),
            [mine.clone(), root.join("main.gd")]
        );
        assert_eq!(
            collect_gdscript_files(&[root.join("addons")], &forced),
            [mine]
        );
    }

    #[test]
    fn a_file_reachable_twice_is_collected_once() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "player.gd");
        fs::write(root.join("main.tscn"), b"[gd_scene]\n").unwrap();
        let player = root.join("player.gd");
        let filter = PathFilter::new(&[], &[]);

        let got = collect_gdscript_files(&[player.clone(), root.to_path_buf(), player], &filter);
        assert_eq!(got, [root.join("player.gd")]);

        let scenes = collect_scene_files(&[root.to_path_buf(), root.to_path_buf()], &filter);
        assert_eq!(scenes, [root.join("main.tscn")]);
    }

    #[test]
    fn a_missing_path_is_reported_and_the_rest_is_collected() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "player.gd");
        let missing = root.join("missing.gd");

        let mut unreadable = Vec::new();
        let got = collect_gdscript_files_reporting(
            &[missing.clone(), root.join("player.gd")],
            &PathFilter::new(&[], &[]),
            &mut |path, error| unreadable.push((path.to_path_buf(), error.kind())),
        );
        assert_eq!(got, [root.join("player.gd")]);
        assert_eq!(unreadable, [(missing, std::io::ErrorKind::NotFound)]);
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_that_cannot_be_listed_is_reported() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        touch(root, "player.gd");
        touch(root, "locked/enemy.gd");
        let locked = root.join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // A privileged user (root in a container) can list it anyway, and
        // then there is nothing to report.
        let is_listable = fs::read_dir(&locked).is_ok();

        let mut unreadable = Vec::new();
        let got = collect_gdscript_files_reporting(
            &[root.to_path_buf()],
            &PathFilter::new(&[], &[]),
            &mut |path, _error| unreadable.push(path.to_path_buf()),
        );
        // Listable again, so the temporary directory can be removed.
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if is_listable {
            eprintln!("skipped: this user can list a directory without permissions");
            return;
        }

        assert_eq!(got, [root.join("player.gd")]);
        assert_eq!(unreadable, [locked]);
    }
}
