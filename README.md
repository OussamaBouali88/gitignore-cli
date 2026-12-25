# gitignore-cli

`gi` builds `.gitignore` files from [github/gitignore](https://github.com/github/gitignore) templates.

[![CI](https://github.com/d-daemon/gitignore-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/d-daemon/gitignore-cli/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/gitignore-cli)](https://crates.io/crates/gitignore-cli)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

**[Documentation](https://d-daemon.github.io/gitignore-cli/)**

```sh
gi python macos
```

## Features

- **Works offline.** The templates are built into the binary.
- **Keeps your lines.** Each template goes in a marked section; running `gi` again refreshes only that section.
- **Bundles.** Name the set you add to every project, then add it in one word.
- **Current, on your terms.** Templates refresh weekly, less often, only when you ask, or never.

## Install

```sh
brew install d-daemon/tap/gitignore-cli    # macOS and Linux
cargo install gitignore-cli --locked       # needs Rust 1.88+ and a C compiler
mise use -g github:d-daemon/gitignore-cli  # with mise
```

Binaries for macOS, Linux and Windows are on the
[releases page](https://github.com/d-daemon/gitignore-cli/releases). See
[Installation](https://d-daemon.github.io/gitignore-cli/installation.html) to verify a download.

Using Oh My Zsh? Its `gitignore` plugin also defines `gi`, so remove it from `plugins=(...)`.
In PowerShell, `gi` means `Get-Item`; see
[Shell setup](https://d-daemon.github.io/gitignore-cli/shells.html).

## Usage

```sh
gi python macos          # create or update ./.gitignore
gi --dry-run node        # show the change without writing it
gi -p global:vim         # print only
gi -g macos              # Git's global excludes file
gi search jet            # find templates
gi update                # fetch the latest templates
```

Add `--append` to update an existing file without being asked.

### Bundles and aliases

```sh
gi config set bundles.desktop windows macos linux vscode intellij
gi config set aliases.tf Terraform

gi desktop tf python
```

Settings live in `~/.config/gitignore-cli/config.toml`. See
[Configuration](https://d-daemon.github.io/gitignore-cli/configuration.html).

## Contributing

Bug reports and pull requests are welcome. Run `cargo test` before sending one. See
[Contributing and releasing](https://d-daemon.github.io/gitignore-cli/contributing.html).

Template content comes from [github/gitignore](https://github.com/github/gitignore), so send changes to
templates there.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

The templates from github/gitignore are released under
[CC0-1.0](https://github.com/github/gitignore/blob/main/LICENSE).

Unless you say otherwise, any contribution you submit for inclusion is licensed as above, with no extra terms.
