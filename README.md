# gdstyle

[![Crates.io](https://img.shields.io/crates/v/gdstyle.svg)](https://crates.io/crates/gdstyle)
[![docs.rs](https://img.shields.io/docsrs/gdstyle)](https://docs.rs/gdstyle)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![CI](https://github.com/atelico/gdstyle/actions/workflows/ci.yml/badge.svg)](https://github.com/atelico/gdstyle/actions/workflows/ci.yml)
[![Build](https://github.com/atelico/gdstyle/actions/workflows/release.yml/badge.svg)](https://github.com/atelico/gdstyle/actions/workflows/release.yml)

<video src="https://github.com/user-attachments/assets/314e0f55-33e2-4365-bef8-87cf4fdaaa1e" controls autoplay loop muted playsinline width="900">
  gdstyle running in the Godot editor: linting, format-on-save, and right-click single-fix on the bottom panel.
</video>

A fast, opinionated linter and formatter for GDScript (Godot 4.x), built in Rust.

gdstyle catches style violations, naming inconsistencies, and common code-quality issues, and auto-formats GDScript to the [official Godot style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html). Many of the conventions are taken from Nathan Lovato and [GDQuest's GDScript style guide](https://gdquest.gitbook.io/gdquests-guidelines).

## Features

- 58 lint rules across syntax, naming, formatting, ordering, and code quality.
- Formatter (`gdstyle fmt`) that's in-place and idempotent, and reorders class members into the canonical Godot order.
- Use `check --fix` for safe edits, `check --unsafe-fix` for project-wide renames, or `fix-at` for one rule on one line.
- Single static binary. No Python, no Rust toolchain, no Godot install required to run it.
- Optional Godot editor plugin: bottom panel with clickable diagnostics, single-click fixes, Lint/Format on save. Uses the GDExtension when present, falls back to the CLI binary otherwise.
- [pre-commit](https://pre-commit.com) framework integration out of the box (`gdstyle` and `gdstyle-fmt` hooks).
- Text and JSON output with configurable exit codes, so it slots into CI.
- TOML config (`gdstyle.toml`) with per-rule overrides and CLI flags for one-off tweaks.
- Per-line (`# gdstyle:ignore`) and per-file (`# gdstyle:ignore-file`) suppression comments, both with optional rule-list narrowing.
- Usable as a Rust library, not just a CLI.

## Installation

Pre-built binaries are available for all major platforms. You don't need a Rust toolchain unless you want to build from source.

### Pre-built binaries (recommended)

1. Go to the [latest release](https://github.com/atelico/gdstyle/releases/latest)
2. Download the archive for your platform:
   - **Linux**: `gdstyle-x86_64-unknown-linux-gnu.tar.gz`
   - **macOS (Intel)**: `gdstyle-x86_64-apple-darwin.tar.gz`
   - **macOS (Apple Silicon)**: `gdstyle-aarch64-apple-darwin.tar.gz`
   - **Windows**: `gdstyle-x86_64-pc-windows-msvc.zip`
3. Extract the `gdstyle` binary and place it somewhere on your `PATH`:

```bash
# Example for Linux / macOS
tar xzf gdstyle-*.tar.gz
cp gdstyle ~/.local/bin/   # or /usr/local/bin/, or anywhere on your PATH
```

### Building from source

To build from source you need a [Rust toolchain](https://rustup.rs/).

```bash
git clone https://github.com/atelico/gdstyle.git
cd gdstyle
cargo build --release

# The binary is at target/release/gdstyle
cp target/release/gdstyle ~/.local/bin/
```

### From crates.io

```bash
cargo install gdstyle
```

## Quick start

```bash
# Lint the current directory (recursively finds all .gd files)
gdstyle

# Lint specific files or directories
gdstyle check src/player.gd src/enemies/

# Auto-fix safe violations
gdstyle check --fix

# Auto-fix all violations including unsafe ones
gdstyle check --unsafe-fix

# Apply one rule's fix on line 12
gdstyle fix-at src/player.gd --line 12 --rule format/trailing-whitespace

# Format all GDScript files in place
gdstyle fmt

# Check formatting without modifying files (exit 1 if changes needed)
gdstyle fmt --check

# Show formatting diff without modifying files
gdstyle fmt --diff

# Output lint results as JSON (for CI integration)
gdstyle check --format json

# List all available rules
gdstyle rules

# Generate a starter config file
gdstyle init

# Only check naming rules
gdstyle check --select naming

# Ignore specific rules
gdstyle check --ignore "format/max-line-length,format/double-quotes"

# Override max line length
gdstyle check --max-line-length 120
```

## Rules

gdstyle ships with 58 rules organized into five categories. Most rules are enabled by default (a few advisory rules are opt-in).

### Syntax (2 rules)

| Rule | Description | Fixable |
|------|-------------|---------|
| `syntax/lex-error` | Report lexer errors: unterminated strings, invalid numbers, unexpected characters, merge conflict markers | - |
| `syntax/reserved-identifier` | Reserved words (`namespace`, `trait`, `yield`, `self`, ...) used as a function, parameter, variable, constant, signal, enum, class or loop-variable name. Godot refuses to parse these files, so this defaults to `error` | - |

### Naming (11 rules)

| Rule | Description | Fixable |
|------|-------------|---------|
| `naming/class-name-pascal-case` | Class names must use `PascalCase` | unsafe |
| `naming/function-name-snake-case` | Function names must use `snake_case` | unsafe |
| `naming/variable-name-snake-case` | Variable names must use `snake_case` | unsafe |
| `naming/constant-name-screaming-case` | Constants must use `SCREAMING_SNAKE_CASE` (or `PascalCase` for preloads) | unsafe |
| `naming/signal-name-snake-case` | Signal names must use `snake_case` | unsafe |
| `naming/enum-name-pascal-case` | Enum type names must use `PascalCase` | unsafe |
| `naming/enum-member-screaming-case` | Enum members must use `SCREAMING_SNAKE_CASE` | unsafe |
| `naming/file-name-snake-case` | File names must use `snake_case` | - |
| `naming/signal-past-tense` | Signal names should use past tense (handles irregular verbs, gerunds, nouns) | unsafe |
| `naming/private-underscore-prefix` | Private members with `_` should not have `@export` | - |
| `naming/node-name-pascal-case` | `$NodePath` references should use `PascalCase` | unsafe |

### Formatting (21 rules)

| Rule | Description | Fixable |
|------|-------------|---------|
| `format/max-line-length` | Lines must not exceed the configured max length (default: 100) | fmt |
| `format/trailing-whitespace` | No trailing whitespace on any line | safe |
| `format/trailing-newline` | Files must end with exactly one newline (no blank lines after the last line of code) | safe |
| `format/no-tabs-as-spaces` | Indentation must use tabs (configurable to spaces) | safe |
| `format/boolean-operators` | Use `and`/`or`/`not` instead of `&&`/`\|\|`/`!` | safe |
| `format/double-quotes` | Prefer double quotes for strings | safe |
| `format/comment-spacing` | Comments must have a space after `#` | safe |
| `format/no-unnecessary-parens` | No unnecessary parentheses in `if`/`while`/`elif` conditions | safe |
| `format/number-literals` | Hex and binary literals must be lowercase (`0xff`, not `0xFF`; `0b1`, not `0B1`) | safe |
| `format/one-statement-per-line` | One statement per line (no semicolons to separate statements); a trailing `;` is removed. Match arms and inline callable bodies are exempt, since their statements are not peers of the enclosing line | safe |
| `format/blank-lines` | Collapse 3+ blank lines to 2 | safe |
| `format/trailing-comma` | Trailing comma on last item of multi-line collections whose closing bracket starts its own line | safe |
| `format/operator-spacing` | One space around binary operators (none before a `,` or a `:` other than the one of `:=` while comma- / colon-spacing is on, since those attach to the left) | safe |
| `format/colon-spacing` | No space before `:`, one space after (except `:=`, end of line, before a closing bracket, or before a `,` / `:` while comma- / colon-spacing is on) | safe |
| `format/comma-spacing` | No space before `,`, one space after (except newline, closing bracket, or before a `,` / `:` while comma- / colon-spacing is on) | safe |
| `format/brace-spacing` | Single-line dictionary literals need a space after `{` (unless a `,` or `:` follows while comma- / colon-spacing is on) and before `}` | safe |
| `format/call-paren-spacing` | No space between a callee and its opening `(` | safe |
| `format/extra-spacing` | No extra spaces or tabs between tokens on a line: no alignment with spaces, and no padding inside `()` and `[]` (`f( a )` becomes `f(a)`). A gap becomes one space, or nothing where the style wants none (inside `()` and `[]`, around `.`). A single-line dictionary keeps its one space of padding (`{ "k": 1 }`, while `{ }` becomes `{}`), and a trailing comma keeps its space (`[1, ]`). Indentation, strings and the gap before a comment are left alone | safe |
| `format/float-literal-zeros` | Float literals need leading/trailing zeros (`0.5`, not `.5`) | safe |
| `format/large-number-underscores` | Numbers at or above `large_number_threshold` (default `10_000`) should use underscores (`10_000`). Covers ints and the integer part of floats (`1_000_000.5`); hex/binary literals are skipped | safe |
| `format/enum-one-per-line` | Each enum member on its own line, including enums in inner classes | safe |

### Ordering (1 rule)

| Rule | Description | Fixable |
|------|-------------|---------|
| `order/class-member-order` | Class members must follow the canonical Godot ordering | fmt |

The canonical ordering enforced by `order/class-member-order` is:

1. `@tool`
2. `@icon`
3. `class_name`
4. `extends`
5. Doc comments (`##`)
6. Signals
7. Enums
8. Constants
9. Static variables
10. `@export` variables
11. Regular variables
12. `@onready` variables
13. Virtual methods (`_init`, `_ready`, `_process`, etc.)
14. Regular methods
15. Inner classes

### Quality (23 rules)

| Rule | Description | Default | Fixable |
|------|-------------|---------|---------|
| `quality/max-function-length` | Functions must not exceed the configured max body length (default: 50 lines) | on | - |
| `quality/max-file-length` | Files must not exceed the configured max length (default: 1000 lines) | on | - |
| `quality/max-parameters` | Functions must not have more than the configured max parameters (default: 5) | on | - |
| `quality/unnecessary-pass` | `pass` alongside other statements is unnecessary | on | - |
| `quality/no-debug-print` | Debug `print()`/`prints()`/`printerr()` calls left in code | **off** | - |
| `quality/self-comparison` | Comparing a value with itself (`x == x`) | on | - |
| `quality/no-self-assign` | Self-assignment (`x = x`) | on | - |
| `quality/duplicate-dict-key` | Duplicate keys in dictionary literals | on | - |
| `quality/duplicated-load` | Same path passed to `load()`/`preload()` multiple times | on | - |
| `quality/type-hint` | Missing type hints on variables, parameters, and return types | **off** | - |
| `quality/empty-function` | Empty or pass-only functions | **off** | - |
| `quality/max-class-variables` | Too many class-level variables (default: 15) | on | - |
| `quality/max-public-methods` | Too many public methods per class (default: 20) | on | - |
| `quality/max-inner-classes` | Too many inner classes per file, nested ones included (default: 5) | on | - |
| `quality/no-else-return` | Unnecessary `else`/`elif` after `return` | on | - |
| `quality/unreachable-code` | Code after `return`, `break`, or `continue` | on | - |
| `quality/await-in-loop` | `await` used inside a `for`/`while` loop | on | - |
| `quality/allocation-in-loop` | Object allocation (`.new()`) inside a loop | on | - |
| `quality/process-get-node` | Node lookups (`$`, `get_node()`) in `_process`/`_physics_process` | on | - |
| `quality/max-nesting-depth` | Nesting depth exceeds limit (default: 4) | on | - |
| `quality/max-returns` | Too many `return` statements per function (default: 6) | on | - |
| `quality/max-branches` | Too many branches (`if`/`elif`/`match`) per function (default: 8) | on | - |
| `quality/max-local-variables` | Too many local variables per function (default: 10) | on | - |

## Auto-fix

gdstyle can automatically fix many violations:

```bash
# Fix safe violations only (formatting, naming conventions)
gdstyle check --fix

# Fix all violations including unsafe ones (signal renaming, member reordering)
gdstyle check --unsafe-fix
```

> **Fixes are written to disk in place.** There's no backup and no
> confirmation prompt. Commit or stash before running `--fix` or
> `--unsafe-fix`, then review the diff. (`gdstyle fmt --diff` previews
> formatter changes without writing.)

Safe fixes preserve behavior. Unsafe fixes can change semantics (renaming signals, variables, and other identifiers), so review the diff before committing. Both flags repeat safe fixes until they settle, so one run is normally enough. Fixes that would undo each other stop the repetition early, and `fix-at` (the editor's per-line Fix) applies only the one fix it is asked for.

When `--unsafe-fix` renames an identifier, gdstyle looks for references in
the selected scripts and scene files. It updates a scene's signal or method
only if the corresponding connection endpoint has the declaring script
attached directly. Connections through instanced or inherited nodes,
built-in scripts, or missing project context may need manual updates.
gdstyle reports unresolved references and exits `2` when a rename is
incomplete. Pass a project directory to discover its scripts and scenes
together, or name the files you want to process explicitly.

## Formatter

The `fmt` subcommand reformats GDScript files in a single pass:

```bash
# Format all .gd files in place
gdstyle fmt

# Check if files are already formatted (exit 1 if not)
gdstyle fmt --check

# Show a diff of what would change
gdstyle fmt --diff
```

The formatter normalizes indentation, trailing whitespace, blank lines (including the spacing between class members), boolean operators (`&&`/`||`/`!` to `and`/`or`/`not`), string quotes, comment spacing, colon and comma spacing, extra spaces between tokens (which removes padding inside parentheses and brackets, and alignment of assignments and table-like literals, but not of trailing comments), float and hex literals, trailing newlines, and single-line enums (expanded to multi-line). It reorders class members to match the canonical style guide order, and wraps long lines at commas inside parentheses, brackets, and braces. Running it twice produces the same output. A rule set to `"off"` in the config, or suppressed with a `# gdstyle:ignore` comment, is not applied (see [Suppressing diagnostics](#suppressing-diagnostics)).

Code aligned with spaces loses its alignment, because `format/extra-spacing` turns every run of spaces between tokens into one. To keep a hand-aligned table, end each of its lines with `# gdstyle:ignore=format/extra-spacing`, or set the rule to `"off"` in `gdstyle.toml` to keep alignment everywhere:

```toml
[rules]
"format/extra-spacing" = "off"
```

Consecutive variables sit together with no blank line between them, except a property with an indented `set` / `get` block, which gets one blank line on each side so it reads like a small function.

A comment line longer than `max_line_length` is wrapped at word boundaries. `comment_wrap` picks how:

| `comment_wrap` | What `fmt` does with a long comment line |
|---|---|
| `"line"` (default) | Wraps that line on its own. The lines after it stay as they are, so the words moved off it can end up on a short line in the middle of a paragraph. |
| `"paragraph"` | Wraps that line and refills the rest of its paragraph. |
| `"off"` | Leaves comments alone. `format/max-line-length` still reports them. |

In `"paragraph"` mode a paragraph is the long line plus the comment lines right below it with the same indent and the same `#` or `##` marker. It ends at an empty comment line, a list item (`- `, `* `, `1. `), a tag like `TODO:`, or a line that looks like code or a table. Lines above the long one are never touched.

In both wrapping modes, a long list item, nested ones included, wraps under its text. Lines that look like commented-out code or a table, lines with a URL or a `gdstyle:` directive, and the contents of a `[codeblock]` in a doc comment are never wrapped; `format/max-line-length` still reports them. A wrapped line never starts with `gdstyle:`, so wrapping can't create a suppression comment, and in a `##` doc comment it never starts with an `@` word, so it can't create a doc tag like `@deprecated`. A table row may also start with `|` (`# | name | type |`).

With the default `max_line_length = 100`, this comment's first line is 102 columns:

```gdscript
# This comment is long enough that it runs past the one hundred column limit by a word or two, so that
# the paragraph goes on with here.
```

```gdscript
# "line":
# This comment is long enough that it runs past the one hundred column limit by a word or two, so
# that
# the paragraph goes on with here.

# "paragraph":
# This comment is long enough that it runs past the one hundred column limit by a word or two, so
# that the paragraph goes on with here.
```

The contents of multi-line strings are data, so the formatter leaves them alone: indentation, trailing whitespace, blank lines and line length inside a string that spans lines (a `"""..."""` literal, or a quoted string with a raw newline or a backslash continuation) are kept. The layout rules don't report those lines either. The one exception is `format/max-line-length` on a string's closing line: when the code after the closing quote is what makes the line too long, it is still reported.

Line endings are kept too, by `fmt` and `check --fix` alike. A file keeps the style most of its line breaks outside strings use, so a CRLF file stays CRLF. A string keeps its own line endings even when they differ from the rest of the file, because Godot keeps a `\r` inside a string as part of its value.

A line starting with seven or more `<`, `=`, `>` or `|` outside a string is a
merge conflict marker. `check` reports each marker as a `syntax/lex-error`.
`fmt` and `fix-at` leave the script untouched and exit `2`. With
`check --fix` or `check --unsafe-fix`, the script is also left untouched,
and the run exits `2` if it had an edit to apply. A conflicted scene that
needs a connection update is handled the same way by `--unsafe-fix`.

> **Note:** Line wrapping breaks at comma boundaries inside delimiters (parentheses, brackets, braces), `and`/`or` operators in `if`/`elif`/`while` conditions, and word boundaries in long comments. Lines without any breakable pattern (e.g., long strings, property chains, continuation lines without enclosing delimiters) are left alone.

## Configuration

gdstyle looks for a config file named `gdstyle.toml` or `.gdstyle.toml` in the current directory and walks up the directory tree until it finds one. You can also specify a config file explicitly with `--config`, or generate a starter one:

```bash
gdstyle init
```

### Example config file

```toml
# gdstyle.toml

# Maximum line length (default: 100)
max_line_length = 100

# Use tabs for indentation (default: true)
use_tabs = true

# Maximum function body length in lines (default: 50)
max_function_length = 50

# Maximum file length in lines (default: 1000)
max_file_length = 1000

# Maximum number of function parameters (default: 5)
max_parameters = 5

# Maximum return statements per function (default: 6)
max_returns = 6

# Maximum nesting depth inside a function (default: 4)
max_nesting_depth = 4

# Maximum local variables per function (default: 10)
max_local_variables = 10

# Maximum branches (if/elif/match) per function (default: 8)
max_branches = 8

# Maximum class-level variables (default: 15)
max_class_variables = 15

# Maximum public methods per class (default: 20)
max_public_methods = 20

# Maximum inner classes per file (default: 5)
max_inner_classes = 5

# Smallest number format/large-number-underscores asks to group (default: 10_000).
# For floats the integer part is compared. Raise it to 1_000_000 to leave
# five- and six-digit constants (sample rates, PCM limits) ungrouped.
large_number_threshold = 10_000

# Put one blank line between public and private (`_`-prefixed) constants and
# variables of the same kind when formatting (default: false). Applies to
# script-level members; inner-class bodies keep their blank lines as written.
blank_line_between_public_and_private = false

# How fmt handles a comment line over max_line_length: "line" wraps that line
# alone, "paragraph" also refills the lines after it, "off" leaves comments
# alone (default: "line").
comment_wrap = "line"

# File/directory patterns to exclude
exclude = [".godot", "addons"]

# Patterns to force-include even when `exclude` matches them. An include always
# wins over an exclude, so you can lint one plugin inside an otherwise-excluded
# directory. Empty by default.
include = ["addons/my_plugin"]

# Per-rule severity overrides
# Values: "off", "warn", "error"
[rules]
"format/double-quotes" = "off"             # Disable a rule entirely
"naming/class-name-pascal-case" = "error"   # Escalate to error
"quality/max-function-length" = "warn"      # Keep as warning
"quality/no-debug-print" = "warn"          # Enable an off-by-default rule
```

A rule set to `"off"` is off for `fmt` and `check --fix` too: the formatter
no longer applies it, so `"format/double-quotes" = "off"` keeps single-quoted
strings as written. Member spacing has no rule and always applies.

### Default configuration

When no config file is found, gdstyle uses these defaults:

| Setting | Default |
|---------|---------|
| `max_line_length` | 100 |
| `use_tabs` | `true` |
| `max_function_length` | 50 |
| `max_file_length` | 1000 |
| `max_parameters` | 5 |
| `max_returns` | 6 |
| `max_nesting_depth` | 4 |
| `max_local_variables` | 10 |
| `max_branches` | 8 |
| `max_class_variables` | 15 |
| `max_public_methods` | 20 |
| `max_inner_classes` | 5 |
| `large_number_threshold` | `10_000` |
| `blank_line_between_public_and_private` | `false` |
| `comment_wrap` | `"line"` |
| `exclude` | `[".godot", "addons"]` |
| `include` | `[]` |

Hidden files and directories (a name starting with `.`, such as `.godot` or an editor lock file like `.#player.gd`) are always skipped when a directory is walked, whatever `exclude` and `include` say. Directory walks also skip symbolic links and non-regular files. An explicitly named path may be hidden or a symbolic link. It is also checked when `exclude` matches it, unless you pass `--force-exclude`, which the [pre-commit hooks](#pre-commit-hook) do.

Most rules are enabled by default with `warn` severity. Three advisory rules (`quality/type-hint`, `quality/empty-function`, `quality/no-debug-print`) are off by default and must be explicitly enabled.

Severity is the CI knob: `check` exits `1` as soon as one diagnostic has
`error` severity, and `0` when everything is a warning. Set the rules you
want to block a build to `"error"` in `[rules]`, or use
[`--max-warnings <N>`](#exit-codes) to cap warnings without escalating
individual rules.

A `[rules]` key that matches no known rule is reported on stderr rather
than silently ignored, so a typo doesn't look like a setting that took
effect:

```
$ gdstyle check
warning: unknown rule name in [rules]: naming/variable-snake-case
         run `gdstyle rules` to see the available rules
```

## Suppressing diagnostics

gdstyle has two ways to silence a warning from source: **per-line** for
spot exemptions and **per-file** for class- or file-scope rules. Both
use a `# gdstyle:ignore` comment, with the same `=rule1,rule2` syntax
for narrowing to specific rules.

| Directive | Scope | Form |
|---|---|---|
| `# gdstyle:ignore` | the **next** line | standalone (own line) |
| `# gdstyle:ignore` | the **same** code line | inline (end of a code line) |
| `# gdstyle:ignore-file` | every diagnostic in the file | anywhere in the file |

Add `=rule1,rule2` to any of the above to narrow the suppression to a
comma-separated list of rule IDs. Without the `=...` suffix, every rule
is suppressed within that scope. Rule IDs are the full
`category/rule-name` shown in the diagnostic output (e.g.
`naming/variable-name-snake-case`). A directive is a comment that starts
with `# gdstyle:ignore`; the same text inside a string or later in another
comment doesn't count.

`fmt` and `check --fix` honor the same directives: a suppressed line or
file is not rewritten for that rule. A run of blank lines is suppressed
from its first line (put the directive on the line above the run), which
is where `format/blank-lines` reports it. A directive for
`format/no-tabs-as-spaces` that keeps a line's indentation as it is keeps
the whole file's indentation as written: converting only the other lines
would mix tabs and spaces, which Godot rejects. The spacing between class members has no rule, so
`fmt` always applies it.

### Per-line suppression

Standalone (applies to the next line):

```gdscript
# gdstyle:ignore=naming/variable-name-snake-case
var BadName: int = 5
```

Inline (applies to the same line):

```gdscript
var BadName: int = 5  # gdstyle:ignore=naming/variable-name-snake-case
```

Bare (suppresses every rule on the target line):

```gdscript
# gdstyle:ignore
var BadName: int = 5
```

Multiple rules in one directive:

```gdscript
# gdstyle:ignore=naming/variable-name-snake-case,format/max-line-length
var SomeReallyLongVariableNameThatExceedsTheMaxLineLengthAndAlsoUsesTheBadNamingConvention: int = 5
```

### Per-file suppression

Use `# gdstyle:ignore-file` when the diagnostic isn't attached to a
single line, or when you genuinely want a whole-file exemption.
Anchor it at the top of the file by convention so future readers see
it immediately, but the parser accepts it anywhere.

```gdscript
# gdstyle:ignore-file=quality/max-public-methods
class_name OrchestrationFacade
extends Node
# ... 25 public methods follow
```

Multiple rules on one directive, or several directives stacked, both
work:

```gdscript
# gdstyle:ignore-file=quality/max-public-methods,quality/max-class-variables
# gdstyle:ignore-file=quality/max-inner-classes
class_name BigConfigDocument
```

A bare `# gdstyle:ignore-file` (no `=...`) disables *every* rule in
the file. Useful for generated code or third-party drops you don't
own:

```gdscript
# gdstyle:ignore-file
# This file is generated by build/gen.py, do not edit.
```

#### When to use which

- **Per-line** is the right tool for one-off exemptions where the
  diagnostic clearly belongs to a single line (a deliberately weird
  variable name, a long string literal, a public field you want to
  keep snake_case-violating because it mirrors a JSON key).
- **Per-file** is the right tool for rules that report against the
  whole class or file rather than a specific statement:
  - `quality/max-public-methods` (reports at the class header)
  - `quality/max-class-variables` (same)
  - `quality/max-inner-classes` (same)
  - `quality/max-file-length` (reports at line 1)
  - Generated files where any rule is moot.

  Trying to suppress these per-line is awkward at best (you have to
  put the comment inline on the `class_name` line, which makes the
  signature noisy) and impossible at worst (generated files have no
  natural spot for 50 inline comments).

#### Project-wide silencing

If you want to disable a rule across the entire project rather than
file-by-file, set it to `"off"` in `gdstyle.toml` instead:

```toml
[rules]
"quality/max-public-methods" = "off"
```

The TOML config and inline suppressions are independent; either one
silencing a rule is enough to drop the diagnostic.

#### Pinning a member against reordering

`order/class-member-order` is enforced by the formatter, so ignoring it
does double duty: it silences the `check` diagnostic *and* pins the
member where you wrote it, so `gdstyle fmt` won't move it. Everything
else still reorders around the pinned member. This is handy when two
declarations are meant to sit together, for example a `const` lookup
table kept next to the `enum` it mirrors:

```gdscript
enum SaveGameFormat {
	BINARY,
	TEXT,
}
# gdstyle:ignore=order/class-member-order
const SAVE_GAME_FORMAT_DISPLAY_NAMES: PackedStringArray = [
	"OPTIONS_GENERAL_BINARY",
	"OPTIONS_GENERAL_TEXT",
]
```

The directive may sit directly above the declaration (or above its
annotations). A `# gdstyle:ignore-file=order/class-member-order` pins
every member, disabling reordering for the whole file. Setting
`"order/class-member-order" = "off"` under `[rules]` in `gdstyle.toml`
does the same for every file in the project.

#### When the formatter leaves the order alone

`gdstyle fmt` skips reordering a file when moving members could change
what the code does:

- A class-level `var`/`const` initializer refers to another class-level
  declaration. GDScript runs initializers in source order.
- The move would change which code sits between `@warning_ignore_start`
  and `@warning_ignore_restore`. The region would otherwise end up
  silencing warnings on different members.
- The move would change which code sits inside a `#region` /
  `#endregion` fold. Members would otherwise land in another region.
- The move would put an `@export` variable under a different
  `@export_category`, `@export_group` or `@export_subgroup`, which changes
  where the inspector shows it. A group marker moves with the member below
  it, so sorting can carry an export past an `@export_group("")`.

`check` still reports `order/class-member-order` for such a file, so you
can fix the order by hand.

## CLI reference

```
gdstyle [COMMAND] [OPTIONS] [PATHS]...
```

### Subcommands

| Command | Description |
|---------|-------------|
| `check` | Lint files (default when no subcommand given) |
| `fmt` | Format files in place |
| `fix-at` | Apply one rule's fix at a given line in a single file |
| `rules` | List all available lint rules |
| `init` | Generate a starter `gdstyle.toml` configuration file |

### `check` options

| Option | Description |
|--------|-------------|
| `--fix` | Auto-fix safe violations |
| `--unsafe-fix` | Auto-fix all violations including unsafe ones |
| `--format <FORMAT>` | Output format: `text` (default) or `json` |
| `-c, --config <PATH>` | Path to configuration file |
| `--select <RULES>` | Only check specific rules (comma-separated, supports partial matching) |
| `--ignore <RULES>` | Ignore specific rules (comma-separated exact rule names) |
| `--max-line-length <N>` | Override the maximum line length |
| `--max-warnings <N>` | Exit 1 when more than N warnings are found |
| `--force-exclude` | Apply `exclude` and `include` to files named on the command line too |
| `--no-color` | Disable colored output |

An unknown output format or a rule filter that matches no rules exits `2`.

### `fmt` options

| Option | Description |
|--------|-------------|
| `--check` | Dry-run: exit 1 if any file would change |
| `--diff` | Print a unified diff of what would change (applies with `git apply`) |
| `-c, --config <PATH>` | Path to configuration file |
| `--force-exclude` | Apply `exclude` and `include` to files named on the command line too |
| `--no-color` | Disable colored output |

### `fix-at` options

| Option | Description |
|--------|-------------|
| `--line <N>` | Required 1-based diagnostic line |
| `--rule <RULE>` | Required exact rule name |
| `-c, --config <PATH>` | Path to configuration file |

`fix-at` re-lints the file and applies fixes for the matching rule and line,
including unsafe fixes when the rule provides one. It exits `0` when no
matching fix applies.

### `init` options

| Option | Description |
|--------|-------------|
| `--force` | Overwrite existing config file |

### Exit codes

| Code | Meaning |
|------|---------|
| `0` | Linting, formatting, or fixing completed successfully |
| `1` | Linting found errors, `--max-warnings` was exceeded, or `fmt --check` or `fmt --diff` found changes |
| `2` | Invalid arguments or configuration, a path could not be read or written, conflict markers prevented an edit, or an unsafe rename left references unresolved |

Exit code `2` takes precedence over `1`. For incomplete runs, `check` and `fmt` report each affected path and print a final count on stderr.

There are two ways to make warnings fail a build. Set the rules you care
about to `"error"` in `[rules]` to fail on those specifically, or pass
`--max-warnings <N>` to cap the total regardless of rule. `--max-warnings 0`
means "no warnings at all"; `--max-warnings 5` fails only at six or more.

## CI/CD integration

### GitHub Actions

```yaml
name: GDScript Style

on: [push, pull_request]

jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install gdstyle
        run: cargo install gdstyle

      - name: Check formatting
        run: gdstyle fmt --check

      - name: Lint GDScript files
        run: gdstyle check

      # Or fail on warnings too, without escalating individual rules:
      # run: gdstyle check --max-warnings 0
```

### Pre-commit hook

gdstyle ships hooks for the [pre-commit](https://pre-commit.com) framework.
Add the following to your project's `.pre-commit-config.yaml`:

```yaml
repos:
  - repo: https://github.com/atelico/gdstyle
    rev: v0.8.1   # pin to a released tag; bump with `pre-commit autoupdate`
    hooks:
      - id: gdstyle          # lint (fails the commit on diagnostics)
      - id: gdstyle-fmt      # format in place
```

Then install the git hook with `pre-commit install`. The first run builds
gdstyle from source via cargo, so the user needs a Rust toolchain on their
machine; subsequent runs are cached.

The hooks honor `exclude`, which covers `addons` by default. If your own code
lives there, add it to `include` (for example `include = ["addons/my_plugin"]`),
or the hooks skip it.

If you'd rather not depend on the pre-commit framework, a minimal raw git
hook also works:

```bash
#!/bin/bash
# .git/hooks/pre-commit

GD_FILES=$(git diff --cached --name-only --diff-filter=ACM -- '*.gd')

if [ -n "$GD_FILES" ]; then
    gdstyle check --force-exclude $GD_FILES
    if [ $? -ne 0 ]; then
        echo "GDScript lint failed. Fix with 'gdstyle check --fix' or suppress with '# gdstyle:ignore'."
        exit 1
    fi
fi
```

### JSON output format

When using `--format json`, gdstyle outputs a JSON array of diagnostics:

```json
[
  {
    "rule": "naming/variable-name-snake-case",
    "message": "Variable 'BadName' should use snake_case: 'bad_name'",
    "severity": "warning",
    "span": {
      "line": 5,
      "column": 1
    },
    "file": "src/player.gd"
  }
]
```

## Using as a library

You can also use gdstyle as a Rust library. Full API docs live at
[**docs.rs/gdstyle**](https://docs.rs/gdstyle).

```rust
use gdstyle::config::Config;
use gdstyle::linter;
use gdstyle::formatter;

fn main() {
    let config = Config::default();

    // Lint a file
    let diagnostics = linter::lint_file(
        std::path::Path::new("player.gd"),
        &config,
    ).unwrap();

    for d in &diagnostics {
        println!("line {}: [{}] {}", d.span.line, d.rule, d.message);
    }

    // Format a source string
    let source = "var x = 'hello'\n";
    let formatted = formatter::format_source(source, &config);
    assert!(formatted.contains("\"hello\""));

    // `format_source` returns a file that holds a merge conflict marker as
    // it is; `try_format_source` tells that apart from an already formatted
    // file.
    let conflicted = "var x = 1\n<<<<<<< HEAD\n";
    assert_eq!(
        formatter::try_format_source(conflicted, &config),
        Err(formatter::ConflictMarkerError)
    );
}
```

## Project structure

```
gdstyle/
├── src/
│   ├── main.rs              # CLI entry point (clap subcommands)
│   ├── lib.rs               # Library root
│   ├── token.rs             # Token types (Span, TokenKind, Token)
│   ├── lexer.rs             # Tokenizer (indentation-aware, GDScript 4.x)
│   ├── ast.rs               # AST node types for linting
│   ├── parser.rs            # Lightweight parser (just enough for linting)
│   ├── diagnostic.rs        # Diagnostic, Fix, and Replacement types
│   ├── config.rs            # TOML configuration loading
│   ├── linter.rs            # Main lint pipeline (tokenize -> parse -> rules -> filter)
│   ├── reporter.rs          # Text and JSON output formatting
│   ├── fixer.rs             # Auto-fix engine (applies replacements)
│   ├── formatter.rs         # Multi-pass formatter
│   └── rules/
│       ├── mod.rs           # Rule dispatcher
│       ├── naming.rs        # 11 naming convention rules
│       ├── formatting.rs    # 21 formatting rules
│       ├── ordering.rs      # Class member ordering rule
│       └── quality.rs       # 23 code quality rules
├── gdstyle-gdext/           # GDExtension wrapper (exposes linter/formatter to Godot)
│   ├── Cargo.toml
│   └── src/lib.rs
├── godot-plugin/            # Godot 4.x editor plugin
│   └── addons/gdstyle/
│       ├── plugin.cfg
│       ├── plugin.gd
│       ├── gdstyle_panel.gd
│       └── gdstyle.gdextension
├── tests/
│   ├── integration_test.rs  # End-to-end integration tests
│   └── fixtures/            # GDScript test fixtures
├── .github/workflows/
│   ├── ci.yml               # rustfmt, clippy, and tests on every PR
│   └── release.yml          # builds + publishes CLI + GDExtension for all platforms
├── examples/                # Example GDScript files for trying out gdstyle
├── Cargo.toml
└── gdstyle.example.toml
```

## Examples

The `examples/` directory contains sample GDScript files you can use to try out linting and formatting:

```bash
# Lint the examples. Expect warnings about naming, formatting, and quality.
gdstyle check examples/

# See what the formatter would change
gdstyle fmt --diff examples/

# Auto-fix all safe violations
gdstyle check --fix examples/

# Format everything
gdstyle fmt examples/
```

## Testing

gdstyle has 383 tests: 161 unit tests, 219 integration tests, and 3 doctests.

```bash
cargo test           # Run all tests
cargo test --lib     # Unit tests only
cargo test --test integration_test  # Integration tests only
cargo clippy         # Lint check
```

## Godot editor plugin

A Godot 4.x editor plugin lives in `godot-plugin/`. It adds a bottom panel that runs gdstyle and shows clickable diagnostics inside the editor.

The plugin supports two backends:

- **GDExtension (native).** If the GDExtension library is present, it calls into Rust directly with no process overhead. Requires Godot 4.6+.
- **CLI fallback.** Spawns the `gdstyle` binary. If it isn't on `PATH`, a **Download** button fetches the right release from GitHub.

You can switch between backends at any time from the mode dropdown in the toolbar.

### Plugin features

- **Lint Project / Lint File.** Run the linter on every script in the project, or just the one you have open. Project-wide runs honor your `exclude`/`include` config, matching the CLI.
- **Fix File.** Apply all available auto-fixes to the current script in one click.
- **Format Project / Format File.** Same split for the formatter (also config-aware for project runs).
- **Lint on Save.** Lint after every save (on by default).
- **Format on Save.** Format before linting on save.
- **Right-click Fix.** Open the diagnostic's script, then right-click the diagnostic to apply its fix. The CLI backend requires gdstyle 0.7.0 or later for this action.
- **Click to navigate.** Double-click a diagnostic to jump to the source line.
- **In-memory editing.** Lint, fix, and format use the current editor buffer. The CLI backend uses a temporary copy, so unsaved changes are included without writing to the original script.

### Installation (pre-built plugin)

1. Download `gdstyle-godot-plugin.zip` from the [latest release](https://github.com/atelico/gdstyle/releases)
2. Extract the `addons/gdstyle/` folder into your Godot project
3. Enable the plugin in **Project > Project Settings > Plugins**

### GDExtension API

When using the GDExtension backend, you can use `GdStyle` directly in GDScript:

```gdscript
var style = GdStyle.new()

# Lint a file.
var diagnostics = style.lint_res_file("res://player.gd")
for d in diagnostics:
    print("Line %d: [%s] %s" % [d["line"], d["rule"], d["message"]])
    if d["has_fix"]:
        print("  (auto-fixable, safe=%s)" % d["is_safe_fix"])

# Format a source string. A source that holds a merge conflict marker comes
# back unchanged, from fix_source too.
var formatted = style.format_source(source_code)

# Auto-fix violations. Safe fixes repeat until the source settles, like
# `check --fix`.
var fixed = style.fix_source(source_code, "player.gd")

# Fix a single diagnostic by line and rule.
style.fix_at_line("res://player.gd", 12, "naming/variable-name-snake-case")

# Configure.
style.set_max_line_length(120)
style.disable_rule("format/double-quotes")
style.load_config_res("res://gdstyle.toml")

# Set a rule's severity: "off", "warn", or "error", the same vocabulary
# gdstyle.toml uses. Returns false and logs an error for anything else.
style.set_rule_severity("naming/variable-name-snake-case", "error")

# Report [rules] keys in the loaded config that match no known rule.
for name in style.unknown_rule_names():
    push_warning("gdstyle: unknown rule name %s" % name)

# Collect the project's .gd files the config would lint (honors exclude/include).
# Load the config first so the walk reflects it.
for res_path in style.collect_project_gd_files():
    style.lint_res_file(res_path)
```

## Contributing

1. Fork the repository
2. Create a feature branch: `git checkout -b my-feature`
3. Write tests first, then implement
4. Run the full test suite: `cargo test`
5. Run clippy: `cargo clippy`
6. Commit and push
7. Open a pull request

## License

MIT
