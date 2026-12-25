# Installation

## Homebrew (macOS and Linux)

```sh
brew install d-daemon/tap/gitignore-cli
```

This also installs shell completions and man pages. Using the full name tells Homebrew to trust this
formula only, not the whole tap.

## mise

```sh
mise use -g github:d-daemon/gitignore-cli
```

`mise` installs `gi` from this repository. Drop `-g` to install it only for the current project.

## Cargo

```sh
cargo install gitignore-cli --locked
```

Needs Rust 1.88 or later and a C compiler. On Windows, also install [NASM](https://www.nasm.us), or set
`AWS_LC_SYS_PREBUILT_NASM=1`.

## Prebuilt binaries

Download the archive for your system from the
[latest release](https://github.com/d-daemon/gitignore-cli/releases/latest), extract it and put `gi` on
your `PATH`.

| System | Archive ends in |
|---|---|
| macOS, Apple silicon | `aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `x86_64-apple-darwin.tar.gz` |
| Linux, x86_64 | `x86_64-unknown-linux-musl.tar.gz` |
| Linux, arm64 | `aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86_64 | `x86_64-pc-windows-msvc.zip` |

### Check a download

Each release has a `SHA256SUMS` file and a signed record of the workflow that built each archive.

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
gh attestation verify <archive> --repo d-daemon/gitignore-cli
```

The checksum shows the download is intact. The second command shows it was built by this repository.

The macOS binaries are not notarized. If macOS blocks one you downloaded in a browser, run
`xattr -d com.apple.quarantine gi` after checking it.

## From source

```sh
git clone https://github.com/d-daemon/gitignore-cli
cd gitignore-cli
cargo install --path . --locked
```
