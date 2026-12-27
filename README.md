# licens

A small Rust CLI that adds a license file to your project. Works offline.

This README contains the following sections:


- [licens](#licens)
  - [Installation](#installation)
    - [Install from crates.io](#install-from-cratesio)
    - [Install from source](#install-from-source)
  - [Usage](#usage)
  - [License aliases](#license-aliases)
  - [Configuration](#configuration)
  - [Author and year](#author-and-year)
  - [For Development](#for-development)
  - [License](#license)

## Installation

In order to use this CLI tool, make sure you first have [Rust](https://www.rust-lang.org/tools/install) installed on your machine. Then, you can install `licens` using Cargo, Rust's package manager.

### Install from crates.io

From crates.io, available universally on your system:

```sh
cargo install licens --locked
```

This installs the latest version of licens from crates.io. The `--locked` flag ensures that Cargo uses the exact versions of dependencies specified in the `Cargo.lock` file.

### Install from source

To install from a clone of this project, clone this repository:

```sh
git clone https://github.com/intelligent-username/licens
cd licens
cargo install --path . --locked
```

This builds and installs `licens` directly from the local checkout instead of crates.io. Note that you need a working Rust toolchain and the repository files on disk.

## Usage

```sh
licens list # See the list of available licenses (running `licens` with no arguments also lists them)
licens mit
licens generate apache-2.0
licens mit --author "John Doe" --email "john@varak.dev" --year 2026
licens mit --output docs/LICENSE.txt
```

The default output is `LICENSE` in the current directory. Missing parent directories for a custom path are created. Run `licens --help` (or `licens -h`) for all options and `licens --version` (or `-V`) for the version. `licens list` shows all 15 available templates; keys, SPDX IDs, and full names are matched case-insensitively.

If the destination already exists, licens asks whether to overwrite it. Enter, No, or an unrecognized response cancels. In noninteractive use, existing files are left untouched unless you explicitly pass `--force`:

```sh
licens mit --force
```

Directories, symbolic links, and other non-regular destinations are not overwritten, even with `--force`.

## License aliases

Save a shortcut once and use it in any project:

```sh
licens assign m=mit
licens m
licens generate m --author "Jane Doe" --output LICENSE.md
```

Aliases are case-insensitive. Names must start with an ASCII letter and contain only ASCII letters, digits, `-`, or `_`. Existing license keys, SPDX identifiers, full license names, and command names (`list`, `generate`, `assign`, `config`, `help`, `version`) are reserved. Targets must be built-in licenses, not other aliases. Running `assign` again updates that alias without changing the others.

`licens list` shows saved aliases beside their original license keys: originals in green and aliases in cyan. Redirected output stays plain text; setting `NO_COLOR=1` or `TERM=dumb` also disables colors.

Aliases and saved preferences are stored together in `licens/config.json` under your user configuration directory: `%APPDATA%` on Windows, `~/Library/Application Support` on macOS, and `$XDG_CONFIG_HOME` (or `~/.config`) on Linux. They are not stored in your project. If `config.json` does not exist yet, a legacy `licens/aliases.json` file is still read read-only; if that legacy file cannot be read, built-in licenses still work. An invalid `config.json` returns an error.

## Configuration

Save user-wide generation defaults across projects with `licens config key=value ...`:

```sh
licens config author="Jane Doe" email=--ignore
licens config output=LICENSE.md year=2026
licens config author= # Clear saved author and return to discovery
```

Supported keys (lowercase):

- `author`: Default author name, or `--ignore` to skip discovery and omit the author.
- `email`: Default author email, or `--ignore` to skip discovery and omit the email.
- `year`: Default year as a 32-bit integer, or `--ignore` to omit the year.
- `output`: Default output path (defaults to `LICENSE`; `--ignore` also uses `LICENSE`).

Values are trimmed. Setting a key to an empty value removes it so normal defaults and discovery apply again. Multiple assignments can be passed in one command; later duplicates win. Invalid assignments fail without modifying `licens/config.json`.

Saved preferences are stored under the `preferences` section of `licens/config.json`. Explicit CLI flags always take precedence over saved preferences.

## Author and year

When creating a license file, `licens` tries to discover the author's name and the current year and fill in the `<author>` and `<year>` placeholders in the template. If a template does not use an author or year, those fields are ignored. This is just for convenience and you can always pass `--author`, `--email`, or `--year` to override discovery or put in your own placeholders/blanks/etc. (just ensure the string you input as the default isn't FULLY blank, but contains a space or something like that so as not to trigger the automatic discovery). You can also save defaults with `licens config` so you don't have to pass them every time. 

The two fields, author and email, are resolved separately, in this order:

1. `--author` and `--email` flags.
2. Saved `author` and `email` preferences from `licens config` (`--ignore` stops discovery and omits the field).
3. Git's effective `user.name` and `user.email` settings, if Git is installed.
4. The current directory's `package.json` author, as a string or object.
5. `GIT_AUTHOR_NAME` and `GIT_AUTHOR_EMAIL`; for the name, `USER` or `USERNAME` is also used as a fallback.

The year uses `--year`, then the saved `year` preference (`--ignore` omits it), and otherwise defaults to the current UTC year. If no author is found for a template that uses one (and `author` is not set to `--ignore`), licens writes an `<author>` placeholder and prints a warning. Set an author source, pass `--author`, or edit the generated file. Email is optional.

## For Development

If you want to build and test this project locally, you can run the following commands:

```sh
cargo test --locked
cargo build --release --locked
```

The release executable is built for size. Cargo's compiler and build cache are separate from the size of the installed executable.

## License

This project is licensed under the [MIT License](LICENSE).
