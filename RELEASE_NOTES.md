## gdstyle 0.8.1

gdstyle 0.8.1 adds `--force-exclude`, and the pre-commit hooks now use it, so
they no longer lint or reformat scripts that your config excludes. If you keep
your own code under `addons`, see [Upgrading](#upgrading).

### Highlights

- **New flag: `--force-exclude`**, for `check` and `fmt`. `exclude` applies
  when gdstyle walks a directory, so a file named directly was always
  processed, even an excluded one. With the flag, `exclude` and `include`
  apply to named files and directories too, and `include` still wins. This
  suits editor hooks and scripts that run gdstyle on single files. Without
  the flag, nothing changes.
  ([#108](https://github.com/atelico/gdstyle/pull/108))
- **The pre-commit hooks honor `exclude`.** pre-commit names every staged
  file, so the `gdstyle` and `gdstyle-fmt` hooks used to lint and reformat
  third-party addons. Both now pass `--force-exclude`.
  ([#108](https://github.com/atelico/gdstyle/pull/108))

Paths are matched relative to the current directory, also when they reach it
through a symlink or `..`, so a project that itself sits under a directory
named `addons` is still checked. A path that does not exist exits `2`, whether
or not it is excluded.

Thanks to [@thrash-d](https://github.com/thrash-d) for the contribution.

### Library

- `PathFilter::with_force_exclude` applies the filter to explicitly named
  paths too. Filters built without it behave as before.

### Changelog

- Added: `--force-exclude` for `check` and `fmt` applies `exclude` and
  `include` to paths named on the command line too (#108).
- Changed: the pre-commit hooks pass `--force-exclude`, so they skip excluded
  scripts, including everything under `addons` by default (#108).
- Library: added `PathFilter::with_force_exclude` (#108).

### Upgrading

- Update the pre-commit `rev` to `v0.8.1`.
- `addons` is excluded by default, so the updated hooks skip it. If your own
  code lives there, add it to `include` in `gdstyle.toml`, for example
  `include = ["addons/my_plugin"]`.
- If you use the raw git hook from the README, add `--force-exclude` to its
  `gdstyle check` call to get the same behavior.
