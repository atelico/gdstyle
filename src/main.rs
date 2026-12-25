use clap::{Parser, Subcommand};
use colored::Colorize;
use gdstyle::ast::ClassMember;
use gdstyle::collect::{
    collect_gdscript_files_reporting, collect_scene_files_reporting, PathFilter,
};
use gdstyle::config::Config;
use gdstyle::diagnostic::{Diagnostic, Severity};
use gdstyle::fixer;
use gdstyle::lexer::Lexer;
use gdstyle::linter;
use gdstyle::parser::Parser as GdParser;
use gdstyle::reporter::{self, OutputFormat};
use gdstyle::rules;
use rayon::prelude::*;
use similar::{ChangeTag, TextDiff};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Mutex, PoisonError};

/// Why `check --fix` and `fmt` refuse a file. See
/// `gdstyle::lexer::has_conflict_marker`.
const HOLDS_CONFLICT_MARKER: &str = "it holds a merge conflict marker";

fn parse_members(source: &str) -> Vec<ClassMember> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize();
    GdParser::new(&tokens).parse()
}

#[derive(Parser)]
#[command(name = "gdstyle")]
#[command(about = "A fast, opinionated linter and formatter for GDScript (Godot 4.x)")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Files or directories to lint. Defaults to current directory.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,

    /// Output format: text or json.
    #[arg(long, default_value = "text", value_parser = ["text", "json"])]
    format: String,

    /// Path to configuration file.
    #[arg(long, short)]
    config: Option<PathBuf>,

    /// Only check specific rules (comma-separated).
    #[arg(long)]
    select: Option<String>,

    /// Ignore specific rules (comma-separated).
    #[arg(long)]
    ignore: Option<String>,

    /// Maximum line length override.
    #[arg(long)]
    max_line_length: Option<usize>,

    /// Exit 1 when more than this many warnings are found.
    #[arg(long)]
    max_warnings: Option<usize>,

    /// Apply `exclude` and `include` to files named on the command line too.
    #[arg(long)]
    force_exclude: bool,

    /// Disable colored output.
    #[arg(long)]
    no_color: bool,

    /// Auto-fix safe violations.
    #[arg(long)]
    fix: bool,

    /// Auto-fix all violations including unsafe ones.
    #[arg(long)]
    unsafe_fix: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Lint files (default behavior).
    Check {
        /// Files or directories to lint.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,

        /// Auto-fix safe violations.
        #[arg(long)]
        fix: bool,

        /// Auto-fix all violations including unsafe ones.
        #[arg(long)]
        unsafe_fix: bool,

        /// Output format: text or json.
        #[arg(long, default_value = "text", value_parser = ["text", "json"])]
        format: String,

        /// Path to configuration file.
        #[arg(long, short)]
        config: Option<PathBuf>,

        /// Only check specific rules (comma-separated).
        #[arg(long)]
        select: Option<String>,

        /// Ignore specific rules (comma-separated).
        #[arg(long)]
        ignore: Option<String>,

        /// Maximum line length override.
        #[arg(long)]
        max_line_length: Option<usize>,

        /// Exit 1 when more than this many warnings are found.
        #[arg(long)]
        max_warnings: Option<usize>,

        /// Apply `exclude` and `include` to files named on the command line too.
        #[arg(long)]
        force_exclude: bool,

        /// Disable colored output.
        #[arg(long)]
        no_color: bool,
    },
    /// Format files in place.
    Fmt {
        /// Files or directories to format.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,

        /// Dry-run: exit 1 if any file would change.
        #[arg(long)]
        check: bool,

        /// Print unified diff of what would change.
        #[arg(long)]
        diff: bool,

        /// Path to configuration file.
        #[arg(long, short)]
        config: Option<PathBuf>,

        /// Apply `exclude` and `include` to files named on the command line too.
        #[arg(long)]
        force_exclude: bool,

        /// Disable colored output.
        #[arg(long)]
        no_color: bool,
    },
    /// Apply one rule's fix at a line in a single file.
    FixAt {
        path: PathBuf,
        /// 1-based diagnostic line.
        #[arg(long)]
        line: std::num::NonZeroUsize,
        /// Exact rule name.
        #[arg(long)]
        rule: String,
        /// Path to configuration file.
        #[arg(long, short)]
        config: Option<PathBuf>,
    },
    /// List all available lint rules.
    Rules {
        /// Disable colored output.
        #[arg(long)]
        no_color: bool,
    },
    /// Generate a starter gdstyle.toml configuration file.
    Init {
        /// Overwrite existing config file.
        #[arg(long)]
        force: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Check {
            paths,
            fix,
            unsafe_fix,
            format,
            config,
            select,
            ignore,
            max_line_length,
            max_warnings,
            force_exclude,
            no_color,
        }) => {
            run_check(CheckOptions {
                paths: &paths,
                fix,
                unsafe_fix,
                format: &format,
                config_path: config.as_deref(),
                select: select.as_deref(),
                ignore: ignore.as_deref(),
                max_line_length,
                max_warnings,
                force_exclude,
                no_color,
            });
        }
        Some(Commands::Fmt {
            paths,
            check,
            diff,
            config,
            force_exclude,
            no_color,
        }) => {
            run_fmt(
                &paths,
                check,
                diff,
                config.as_deref(),
                force_exclude,
                no_color,
            );
        }
        Some(Commands::FixAt {
            path,
            line,
            rule,
            config,
        }) => {
            if let Err(error) = run_fix_at(&path, line.get(), &rule, config.as_deref()) {
                eprintln!("error: {error}");
                process::exit(2);
            }
        }
        Some(Commands::Rules { no_color }) => {
            if no_color {
                colored::control::set_override(false);
            }
            print_rules();
        }
        Some(Commands::Init { force }) => {
            run_init(force);
        }
        None => {
            run_check(CheckOptions {
                paths: &cli.paths,
                fix: cli.fix,
                unsafe_fix: cli.unsafe_fix,
                format: &cli.format,
                config_path: cli.config.as_deref(),
                select: cli.select.as_deref(),
                ignore: cli.ignore.as_deref(),
                max_line_length: cli.max_line_length,
                max_warnings: cli.max_warnings,
                force_exclude: cli.force_exclude,
                no_color: cli.no_color,
            });
        }
    }
}

/// Everything `run_check` needs from the CLI. The same options are
/// reachable both as `gdstyle check ...` and as a bare `gdstyle ...`, so
/// bundling them keeps the two call sites from drifting apart as flags
/// are added.
struct CheckOptions<'a> {
    paths: &'a [PathBuf],
    fix: bool,
    unsafe_fix: bool,
    format: &'a str,
    config_path: Option<&'a Path>,
    select: Option<&'a str>,
    ignore: Option<&'a str>,
    max_line_length: Option<usize>,
    max_warnings: Option<usize>,
    force_exclude: bool,
    no_color: bool,
}

/// Warn about `[rules]` entries naming no known rule. A misspelled name
/// is valid TOML and is then ignored, so without this the config looks
/// like it took effect when it silently did nothing.
fn warn_unknown_rules(config: &Config) {
    let unknown = rules::unknown_rule_names(config);
    if unknown.is_empty() {
        return;
    }
    eprintln!(
        "{}: unknown rule {} in [rules]: {}",
        "warning".yellow(),
        if unknown.len() == 1 { "name" } else { "names" },
        unknown.join(", ")
    );
    eprintln!("         run `gdstyle rules` to see the available rules");
}

fn validate_rule_filter<'a>(
    flag: &str,
    value: &'a str,
    known_rules: &[&str],
    matches: impl Fn(&str, &str) -> bool,
) -> Vec<&'a str> {
    let queries: Vec<_> = value
        .split(',')
        .map(str::trim)
        .filter(|query| !query.is_empty())
        .collect();
    if queries.is_empty() {
        eprintln!("error: {flag} requires at least one rule");
        process::exit(2);
    }
    for query in &queries {
        if !known_rules.iter().any(|rule| matches(rule, query)) {
            eprintln!("error: {flag} matches no rule for {query:?}");
            process::exit(2);
        }
    }
    queries
}

fn run_check(options: CheckOptions) {
    let CheckOptions {
        paths,
        fix,
        unsafe_fix,
        format,
        config_path,
        select,
        ignore,
        max_line_length,
        max_warnings,
        force_exclude,
        no_color,
    } = options;

    if no_color {
        colored::control::set_override(false);
    }

    // Load config.
    let mut config = match config_path {
        Some(path) => match Config::from_file(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("{}: {}", "error".red(), e);
                process::exit(2);
            }
        },
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            Config::find_and_load(&cwd)
        }
    };

    warn_unknown_rules(&config);

    // Apply CLI overrides.
    if let Some(max_len) = max_line_length {
        config.max_line_length = max_len;
    }

    // Validate every filter before applying it. A typo in --select would
    // otherwise disable the entire lint suite and report a clean run.
    let known_rules = if select.is_some() || ignore.is_some() {
        rules::all_rule_names()
    } else {
        Vec::new()
    };
    if let Some(select) = select {
        let selected = validate_rule_filter("--select", select, &known_rules, |rule, query| {
            rule.contains(query)
        });
        for rule in &known_rules {
            if !selected.iter().any(|s| rule.contains(s)) {
                config
                    .rules
                    .insert(rule.to_string(), gdstyle::config::RuleSeverityConfig::Off);
            }
        }
    }
    if let Some(ignore) = ignore {
        for rule in validate_rule_filter("--ignore", ignore, &known_rules, |rule, query| {
            rule == query
        }) {
            config
                .rules
                .insert(rule.to_string(), gdstyle::config::RuleSeverityConfig::Off);
        }
    }

    let output_format = match format {
        "json" => OutputFormat::Json,
        _ => OutputFormat::Text,
    };

    // Paths the run could not finish its work on: a file or directory that
    // could not be read, a file that could not be written, a conflicted file
    // a fix had to stay out of. One is enough for the run to exit 2. A set,
    // because the `--unsafe-fix` passes come back to files the lint pass
    // already failed on, and each path is reported once.
    let failed_paths: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let report_failure = |action: &str, path: &Path, reason: &dyn std::fmt::Display| {
        // An insert cannot leave the set half-updated, so a lock poisoned by
        // a panic on another thread is still safe to use.
        let is_first_failure = failed_paths
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_path_buf());
        if is_first_failure {
            eprintln!(
                "{}: cannot {} {}: {}",
                "error".red(),
                action,
                path.display(),
                reason
            );
        }
    };

    // Collect files. A path that does not exist or a directory that cannot
    // be listed hides the scripts under it, so it counts as a failure too.
    let filter =
        PathFilter::new(&config.exclude, &config.include).with_force_exclude(force_exclude);
    let files = collect_gdscript_files_reporting(paths, &filter, &mut |path, error| {
        report_failure("read", path, error);
    });

    let is_every_path_readable = failed_paths
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_empty();
    if files.is_empty() && is_every_path_readable {
        eprintln!("{}: no .gd files found", "warning".yellow());
        process::exit(0);
    }

    let do_fix = fix || unsafe_fix;
    let safe_only = fix && !unsafe_fix;

    // Fixes are written to disk in place. No backup, no prompt. Remind the
    // user to have a clean working tree they can revert to.
    if do_fix {
        eprintln!(
            "{}: fixes are applied in place. Commit or back up your work first, \
             then review the diff.",
            "note".cyan()
        );
        if unsafe_fix {
            eprintln!(
                "{}: --unsafe-fix renames identifiers and rewrites references \
                 across .gd and .tscn/.tres files; review carefully.",
                "note".cyan()
            );
        }
    }

    // Lint (and optionally fix) all files. The per-file work is independent,
    // so we run it across rayon's thread pool and aggregate the results.
    struct LintFileResult {
        diagnostics: Vec<Diagnostic>,
        renames: Vec<fixer::AppliedRename>,
        was_fixed: bool,
        /// False when the file could not be read, so it was never linted.
        was_checked: bool,
    }

    let mut lint_results: Vec<LintFileResult> = files
        .par_iter()
        .map(|file_path| {
            let mut result = LintFileResult {
                diagnostics: Vec::new(),
                renames: Vec::new(),
                was_fixed: false,
                was_checked: false,
            };
            let source = match std::fs::read_to_string(file_path) {
                Ok(s) => s,
                Err(e) => {
                    report_failure("read", file_path, &e);
                    return result;
                }
            };
            result.was_checked = true;
            let file_str = file_path.to_string_lossy().to_string();
            let diagnostics = linter::lint_source(&source, &file_str, &config);

            if !do_fix {
                result.diagnostics = diagnostics;
                return result;
            }

            let Some((fixed_source, remaining_diagnostics)) = fixer::apply_fixes_until_settled(
                &source,
                &diagnostics,
                &file_str,
                &config,
                safe_only,
            ) else {
                // `apply_fixes` leaves a conflicted file as it is, the way
                // `fmt` does. With something to fix, the run did not do what
                // it was asked to, and fails as `fmt` fails on that file.
                let has_fix_to_apply = diagnostics
                    .iter()
                    .any(|d| d.fix.as_ref().is_some_and(|fix| fix.is_safe || !safe_only));
                if has_fix_to_apply && gdstyle::lexer::has_conflict_marker(&source) {
                    report_failure("fix", file_path, &HOLDS_CONFLICT_MARKER);
                }
                result.diagnostics = diagnostics;
                return result;
            };
            if let Err(e) = std::fs::write(file_path, &fixed_source) {
                // The file on disk is unchanged: it keeps its diagnostics,
                // and its renames must not reach the files that reference it.
                report_failure("write", file_path, &e);
                result.diagnostics = diagnostics;
                return result;
            }
            result.was_fixed = true;
            // Track renames for cross-file reference updates.
            if unsafe_fix {
                let members = parse_members(&source);
                result.renames = fixer::extract_renames(&source, &diagnostics, &file_str, &members);
            }
            result.diagnostics = remaining_diagnostics;
            result
        })
        .collect();

    let all_renames: Vec<_> = lint_results
        .iter_mut()
        .flat_map(|result| std::mem::take(&mut result.renames))
        .collect();
    let mut scene_fixed_count = 0;

    // Cross-file reference updates for --unsafe-fix. Each file's refs are
    // independent now that `all_renames` is fully gathered, so this fans out
    // across the thread pool too.
    if unsafe_fix && !all_renames.is_empty() {
        files
            .par_iter()
            .zip(&mut lint_results)
            .for_each(|(file_path, result)| {
                let source = match std::fs::read_to_string(file_path) {
                    Ok(s) => s,
                    Err(e) => {
                        report_failure("read", file_path, &e);
                        return;
                    }
                };
                let file_str = file_path.to_string_lossy().to_string();
                let refs = fixer::find_cross_file_references(&source, &file_str, &all_renames);
                if refs.is_empty() {
                    return;
                }
                let mut remaining_refs = refs;
                if gdstyle::lexer::has_conflict_marker(&source) {
                    report_failure("fix", file_path, &HOLDS_CONFLICT_MARKER);
                } else {
                    let fixed = fixer::apply_cross_file_fixes(&source, &remaining_refs);
                    if fixed != source {
                        if let Err(e) = std::fs::write(file_path, &fixed) {
                            report_failure("write", file_path, &e);
                        } else {
                            result.was_fixed = true;
                            result.diagnostics = linter::lint_source(&fixed, &file_str, &config);
                            remaining_refs =
                                fixer::find_cross_file_references(&fixed, &file_str, &all_renames);
                        }
                    }
                }

                if !remaining_refs.is_empty() {
                    report_failure(
                        "fully update",
                        file_path,
                        &"one or more references were not updated",
                    );
                }
                for r in &remaining_refs {
                    eprintln!(
                        "{}: {}:{}:{} reference to '{}' (renamed to '{}' in {}) was not updated",
                        "warning".yellow(),
                        r.file,
                        r.line,
                        r.column,
                        r.old_name,
                        r.new_name,
                        r.source_file,
                    );
                }
            });

        // Rewrite editor-wired signal/method connections in scene files.
        // A `.gd`-only signal/function rename leaves `[connection signal="…"
        // method="…"]` rows stale, and the connection fails silently at
        // runtime, so `--unsafe-fix` must touch `.tscn`/`.tres` too.
        let scene_files = collect_scene_files_reporting(paths, &filter, &mut |path, error| {
            report_failure("read", path, error);
        });
        for scene_path in &scene_files {
            let scene_source = match std::fs::read_to_string(scene_path) {
                Ok(s) => s,
                Err(e) => {
                    // Its connections keep the old names, so say so.
                    report_failure("read", scene_path, &e);
                    continue;
                }
            };
            let result = fixer::apply_scoped_scene_renames(&scene_source, scene_path, &all_renames);
            if !result.unresolved.is_empty() {
                let reason = if result.conflicted {
                    HOLDS_CONFLICT_MARKER
                } else {
                    "one or more connection endpoints could not be resolved to the declaring script"
                };
                report_failure("fully update", scene_path, &reason);
                for reference in &result.unresolved {
                    eprintln!(
                        "warning: {}:{} scene {} connection '{}' was not updated",
                        scene_path.display(),
                        reference.line,
                        reference.attribute,
                        reference.old_name,
                    );
                }
            }
            if result.applied.is_empty() {
                continue;
            }
            match std::fs::write(scene_path, &result.source) {
                Ok(()) => {
                    scene_fixed_count += 1;
                    for r in &result.applied {
                        eprintln!(
                            "{}: {}:{} scene {} connection '{}' updated to '{}'",
                            "fixed".green(),
                            scene_path.display(),
                            r.line,
                            r.attribute,
                            r.old_name,
                            r.new_name,
                        );
                    }
                }
                Err(e) => report_failure("write", scene_path, &e),
            }
        }
    }

    let mut all_diagnostics: Vec<Diagnostic> = Vec::new();
    let mut fixed_count = scene_fixed_count;
    let mut checked_count = 0;
    for r in lint_results {
        all_diagnostics.extend(r.diagnostics);
        if r.was_fixed {
            fixed_count += 1;
        }
        if r.was_checked {
            checked_count += 1;
        }
    }
    // Sort diagnostics for deterministic output across runs (parallel
    // iteration produces them in non-deterministic order).
    all_diagnostics.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.span.line.cmp(&b.span.line))
            .then_with(|| a.span.column.cmp(&b.span.column))
    });

    // Output results.
    match output_format {
        OutputFormat::Text => {
            if !all_diagnostics.is_empty() {
                print!("{}", reporter::format_text(&all_diagnostics));
            }
            // No file was read: "0 files checked, no issues found" would
            // read as a pass.
            if checked_count > 0 {
                println!(
                    "{}",
                    reporter::format_summary(&all_diagnostics, checked_count)
                );
            }
            if do_fix && fixed_count > 0 {
                println!(
                    "{}",
                    format!(
                        "Fixed {} file{}.",
                        fixed_count,
                        if fixed_count == 1 { "" } else { "s" }
                    )
                    .green()
                );
            }
        }
        OutputFormat::Json => {
            println!("{}", reporter::format_json(&all_diagnostics));
        }
    }

    // Exit code. A path the run could not finish its work on outranks the
    // diagnostics: the report above is incomplete. The per-file errors were
    // printed before the report, so repeat the reason here, on stderr so
    // `--format json` keeps stdout machine-readable.
    let failed_path_count = failed_paths
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .len();
    if failed_path_count > 0 {
        eprintln!(
            "{}: {} path{} could not be processed, see above",
            "error".red(),
            failed_path_count,
            if failed_path_count == 1 { "" } else { "s" }
        );
        process::exit(2);
    }

    let has_errors = all_diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error);
    if has_errors {
        process::exit(1);
    }

    // `--max-warnings` is the escape hatch for projects that want CI to
    // fail on warnings without escalating every rule to "error". Reported
    // on stderr so `--format json` keeps stdout machine-readable.
    if let Some(limit) = max_warnings {
        let warning_count = all_diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count();
        if warning_count > limit {
            eprintln!(
                "{}: {} warning{} found, exceeding the --max-warnings limit of {}",
                "error".red(),
                warning_count,
                if warning_count == 1 { "" } else { "s" },
                limit
            );
            process::exit(1);
        }
    }
}

fn run_fix_at(path: &Path, line: usize, rule: &str, config: Option<&Path>) -> Result<(), String> {
    let config = match config {
        Some(path) => Config::from_file(path).map_err(|err| err.to_string())?,
        None => Config::find_and_load(&std::env::current_dir().map_err(|err| err.to_string())?),
    };
    if !rules::all_rule_names().contains(&rule) {
        return Err(format!("unknown rule {rule:?}"));
    }
    warn_unknown_rules(&config);
    let file = path.display().to_string();
    if !path.is_file() {
        return Err(format!("cannot read {file}: not a regular file"));
    }
    let source =
        std::fs::read_to_string(path).map_err(|err| format!("cannot read {file}: {err}"))?;
    if gdstyle::lexer::has_conflict_marker(&source) {
        return Err(format!("cannot fix {file}: {HOLDS_CONFLICT_MARKER}"));
    }
    let fixed = fixer::apply_fix_at_line(&source, &file, &config, line, rule);
    if fixed != source {
        std::fs::write(path, fixed).map_err(|err| format!("cannot write {file}: {err}"))?;
    }
    Ok(())
}

fn run_fmt(
    paths: &[PathBuf],
    check: bool,
    diff: bool,
    config_path: Option<&Path>,
    force_exclude: bool,
    no_color: bool,
) {
    if no_color {
        colored::control::set_override(false);
    }

    let config = match config_path {
        Some(path) => match Config::from_file(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("{}: {}", "error".red(), e);
                process::exit(2);
            }
        },
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            Config::find_and_load(&cwd)
        }
    };

    // `fmt` applies safe lint fixes too, so a typo'd rule name silently
    // changes what gets formatted just as it changes what gets reported.
    warn_unknown_rules(&config);

    // A path that does not exist or a directory that cannot be listed hides
    // the scripts under it, so it counts as a failure like an unreadable file.
    let filter =
        PathFilter::new(&config.exclude, &config.include).with_force_exclude(force_exclude);
    // A set: a path named twice is reported once.
    let mut unreadable_paths = BTreeSet::new();
    let files = collect_gdscript_files_reporting(paths, &filter, &mut |path, error| {
        if unreadable_paths.insert(path.to_path_buf()) {
            eprintln!(
                "{}: cannot read {}: {}",
                "error".red(),
                path.display(),
                error
            );
        }
    });
    let unreadable_path_count = unreadable_paths.len();

    if files.is_empty() && unreadable_path_count == 0 {
        eprintln!("{}: no .gd files found", "warning".yellow());
        process::exit(0);
    }

    // Per-file format work runs in parallel; output is then printed in path
    // order so the result is identical across runs.
    struct FormatFileResult {
        path: PathBuf,
        changed: bool,
        source: Option<String>,
        formatted: Option<String>,
        read_error: Option<String>,
        write_error: Option<String>,
        conflict: bool,
    }

    let format_results: Vec<FormatFileResult> = files
        .par_iter()
        .map(|file_path| {
            let mut r = FormatFileResult {
                path: file_path.clone(),
                changed: false,
                source: None,
                formatted: None,
                read_error: None,
                write_error: None,
                conflict: false,
            };
            let source = match std::fs::read_to_string(file_path) {
                Ok(s) => s,
                Err(e) => {
                    r.read_error = Some(e.to_string());
                    return r;
                }
            };
            let formatted = match gdstyle::formatter::try_format_source(&source, &config) {
                Ok(formatted) => formatted,
                Err(gdstyle::formatter::ConflictMarkerError) => {
                    r.conflict = true;
                    return r;
                }
            };
            if formatted == source {
                return r;
            }
            r.changed = true;
            if !check && !diff {
                if let Err(e) = std::fs::write(file_path, &formatted) {
                    r.write_error = Some(e.to_string());
                }
            } else if diff {
                r.source = Some(source);
                r.formatted = Some(formatted);
            }
            r
        })
        .collect();

    let mut changed_count = 0;
    let mut formatted_count = 0;
    // Files `fmt` could not process: unreadable, unwritable, or holding a
    // conflict marker. One is enough for the run to exit 2.
    let mut failed_file_count = 0;
    for r in &format_results {
        if let Some(e) = &r.read_error {
            eprintln!("{}: cannot read {}: {}", "error".red(), r.path.display(), e);
            failed_file_count += 1;
            continue;
        }
        if r.conflict {
            eprintln!(
                "{}: cannot format {}: {}",
                "error".red(),
                r.path.display(),
                HOLDS_CONFLICT_MARKER
            );
            failed_file_count += 1;
            continue;
        }
        if let Some(e) = &r.write_error {
            eprintln!(
                "{}: cannot write {}: {}",
                "error".red(),
                r.path.display(),
                e
            );
            failed_file_count += 1;
            continue;
        }
        if !r.changed {
            continue;
        }
        changed_count += 1;
        if diff {
            if let (Some(src), Some(fmt)) = (&r.source, &r.formatted) {
                print_diff(&r.path, src, fmt);
            }
        } else if check {
            println!("{} {}", "Would reformat:".yellow(), r.path.display());
        } else {
            formatted_count += 1;
            println!("Formatted {}", r.path.display());
        }
    }

    let failed_count = failed_file_count + unreadable_path_count;
    if check || diff {
        if changed_count > 0 {
            println!(
                "{}",
                format!(
                    "{} file{} would be reformatted.",
                    changed_count,
                    if changed_count == 1 { "" } else { "s" }
                )
                .yellow()
            );
        } else if failed_count == 0 {
            println!(
                "{}",
                format!(
                    "{} file{} already formatted.",
                    files.len(),
                    if files.len() == 1 { "" } else { "s" }
                )
                .green()
            );
        }
    } else if failed_file_count < files.len() {
        // At least one file was processed. With none, a green "Formatted 0
        // files." would read as a pass.
        println!(
            "{}",
            format!(
                "Formatted {} file{}.",
                formatted_count,
                if formatted_count == 1 { "" } else { "s" }
            )
            .green()
        );
    }

    // Exit code. A path that could not be formatted outranks "would be
    // reformatted". Its error is among the lines for the other files, so
    // repeat the reason at the end, the way `check` does.
    if failed_count > 0 {
        eprintln!(
            "{}: {} path{} could not be formatted, see above",
            "error".red(),
            failed_count,
            if failed_count == 1 { "" } else { "s" }
        );
        process::exit(2);
    }
    if (check || diff) && changed_count > 0 {
        process::exit(1);
    }
}

fn print_diff(path: &Path, original: &str, formatted: &str) {
    let path_str = path.display().to_string();
    println!("--- a/{}", path_str);
    println!("+++ b/{}", path_str);

    // A unified diff: changed lines grouped into hunks with three lines of
    // context and `@@` headers, as `diff -u` prints. Each line keeps its
    // `\r`, so a change that only touches line endings still shows up.
    let diff = TextDiff::from_lines(original, formatted);
    for hunk in diff.unified_diff().context_radius(3).iter_hunks() {
        println!("{}", hunk.header());
        for change in hunk.iter_changes() {
            let line = change.value().strip_suffix('\n').unwrap_or(change.value());
            match change.tag() {
                ChangeTag::Equal => println!(" {}", line.trim_end_matches('\r')),
                ChangeTag::Delete => {
                    println!("{}", format!("-{}", show_carriage_returns(line)).red())
                }
                ChangeTag::Insert => {
                    println!("{}", format!("+{}", show_carriage_returns(line)).green())
                }
            }
            if change.missing_newline() {
                println!("\\ No newline at end of file");
            }
        }
    }
}

/// `line` with each `\r` shown as `^M`, so lines that differ only in line
/// endings don't print identically.
fn show_carriage_returns(line: &str) -> String {
    line.replace('\r', "^M")
}

fn run_init(force: bool) {
    let config_name = "gdstyle.toml";
    let path = PathBuf::from(config_name);

    if path.exists() && !force {
        eprintln!(
            "{}: {} already exists. Use --force to overwrite.",
            "error".red(),
            config_name
        );
        process::exit(1);
    }

    let content = r#"# gdstyle.toml: starter configuration
#
# Place this file as `gdstyle.toml` or `.gdstyle.toml` in your project root.
# gdstyle will search for it starting from the current directory and walking
# up the directory tree.

# Maximum line length (default: 100)
max_line_length = 100

# Use tabs for indentation (default: true).
# Set to false if your project uses spaces.
use_tabs = true

# Maximum function body length in lines (default: 50)
max_function_length = 50

# Maximum file length in lines (default: 1000)
max_file_length = 1000

# Maximum number of function parameters (default: 5)
max_parameters = 5

# Smallest number format/large-number-underscores asks to group with
# underscores (default: 10_000). Floats compare their integer part. Raise it
# (e.g. to 1_000_000) to leave sample rates like 44100 ungrouped.
# large_number_threshold = 10_000

# Put one blank line between public and private (`_`-prefixed) constants and
# variables of the same kind when formatting (default: false).
# blank_line_between_public_and_private = false

# How fmt handles a comment line over max_line_length: "line" wraps that line
# alone, "paragraph" also refills the lines after it, "off" leaves comments
# alone (default: "line").
# comment_wrap = "line"

# File and directory patterns to exclude from linting.
# These are matched as glob patterns against file paths.
exclude = [".godot", "addons"]

# Patterns to force-include even when `exclude` matches them. An include always
# wins over an exclude, so you can lint one plugin inside an otherwise-excluded
# directory. Empty by default.
# include = ["addons/my_plugin"]

# Per-rule severity overrides.
# Values: "off" (disable), "warn" (warning), "error" (error)
#
# Rules are enabled with "warn" severity by default, except the syntax rules
# (which default to "error") and a few opt-in advisory rules.
# Uncomment any line below to change its severity.
[rules]
# --- Syntax (error by default: Godot cannot load these files) ---
# "syntax/lex-error" = "error"
# "syntax/reserved-identifier" = "error"

# --- Naming ---
# "naming/class-name-pascal-case" = "warn"
# "naming/function-name-snake-case" = "warn"
# "naming/variable-name-snake-case" = "warn"
# "naming/constant-name-screaming-case" = "warn"
# "naming/signal-name-snake-case" = "warn"
# "naming/enum-name-pascal-case" = "warn"
# "naming/enum-member-screaming-case" = "warn"
# "naming/file-name-snake-case" = "warn"
# "naming/signal-past-tense" = "warn"
# "naming/private-underscore-prefix" = "warn"
# "naming/node-name-pascal-case" = "warn"

# --- Formatting ---
# "format/max-line-length" = "warn"
# "format/trailing-whitespace" = "warn"
# "format/trailing-newline" = "warn"
# "format/no-tabs-as-spaces" = "warn"
# "format/boolean-operators" = "warn"
# "format/double-quotes" = "warn"
# "format/comment-spacing" = "warn"
# "format/no-unnecessary-parens" = "warn"
# "format/number-literals" = "warn"
# "format/one-statement-per-line" = "warn"
# "format/blank-lines" = "warn"
# "format/trailing-comma" = "warn"
# "format/operator-spacing" = "warn"
# "format/float-literal-zeros" = "warn"
# "format/large-number-underscores" = "warn"
# "format/enum-one-per-line" = "warn"

# --- Ordering ---
# "order/class-member-order" = "warn"

# --- Quality ---
# "quality/max-function-length" = "warn"
# "quality/max-file-length" = "warn"
# "quality/max-parameters" = "warn"
"#;

    if let Err(e) = std::fs::write(&path, content) {
        eprintln!("{}: cannot write {}: {}", "error".red(), config_name, e);
        process::exit(2);
    }

    println!("{}", format!("Created {}", config_name).green());
}

fn print_rules() {
    let rules = rules::all_rules();
    println!(
        "{}",
        format!("Available lint rules ({}):", rules.len()).bold()
    );
    println!();

    for (name, description) in rules {
        println!("  {} {}", name.cyan(), description.dimmed());
    }
}
