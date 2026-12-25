# Contributing and releasing

Bug reports and pull requests are welcome on
[GitHub](https://github.com/d-daemon/gitignore-cli).

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
mdbook serve docs     # preview this site
```

Template content belongs upstream: send changes to
[github/gitignore](https://github.com/github/gitignore).

## Templates

`vendor/templates.tar.gz` is a `git archive` of `github/gitignore`, released under CC0.

```sh
./scripts/update-templates.sh    # rebuild from upstream main
./scripts/verify-templates.sh    # compare with the upstream commit it names
```

Never edit the archive by hand. CI rejects anything that differs from upstream.

A workflow runs the update each quarter and opens a pull request. CI on that pull request waits until you
choose **Approve workflows to run**. GitHub switches off scheduled workflows in public repositories after 60
days without activity, so re-enable it, or run it by hand, if the project has been quiet.

## Releasing

1. Set `version` in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and merge to `main`.
2. Tag that commit and push the tag:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

The release workflow tests, builds the five binaries, creates the GitHub release, updates the Homebrew tap
and publishes to crates.io. A version such as `v0.2.0-rc.1` becomes a pre-release and leaves Homebrew alone.

To try the builds without releasing, run the **Release** workflow by hand from the Actions tab.

## First-time setup

1. Create the public repositories `gitignore-cli` and `homebrew-tap`, and push both.
2. In **Settings → Pages**, set the source to **GitHub Actions**.
3. In **Settings → Actions → General**, allow GitHub Actions to create pull requests.
4. Create a fine-grained token with **Contents: read and write** on `homebrew-tap` only. Save it in this
   repository as the secret `HOMEBREW_TAP_TOKEN`. Renew it before it expires.
5. Run the **Release** workflow by hand to check all five builds.
6. Publish the first version yourself with `cargo publish`, which crates.io requires for a new crate.
7. In the crate's settings on crates.io, add a Trusted Publisher: repository `d-daemon/gitignore-cli`,
   workflow `release.yml`.
8. Tag `v0.1.0` and push the tag.

## License

Unless you say otherwise, any contribution you submit for inclusion is licensed as `MIT OR Apache-2.0`,
with no extra terms.
