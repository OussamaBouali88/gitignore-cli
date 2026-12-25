# Configuration

The config file is optional. It is `~/.config/gitignore-cli/config.toml`, or under `$XDG_CONFIG_HOME` if set.
On Windows it is `%USERPROFILE%\.config\gitignore-cli\config.toml`.

```toml
offline = false     # true: never use the network; must be above the tables

[update]
auto = true         # false: update only with `gi update`
max_age_days = 7    # days between automatic refreshes, at least 1

[aliases]
tf = "Terraform"                               # new alias
ml = "community:Python/JupyterNotebooks"       # new alias with a scope
mac = "global:macOS"                           # changes a built-in alias

[bundles]
desktop = ["windows", "macos", "linux", "vscode", "intellij"]
```

## Editing it

Edit the file by hand, or with `gi config`, which keeps your comments.

```sh
gi config init                       # write a starter file (--force replaces it)
gi config show                       # print the file
gi config path                       # print its location
gi config set offline true
gi config set update.auto false
gi config set update.max_age_days 14
gi config set aliases.tf Terraform
gi config set bundles.desktop windows macos linux vscode intellij
gi config unset aliases.tf
```

`set` replaces the whole value, so list every member when changing a bundle. It refuses template names that
don't exist.

## Keeping it elsewhere

```sh
gi config set-path ~/dotfiles/gi.toml
gi config reset-path                 # back to the default location
```

`set-path` creates the file if needed and records its location in `config-path`, next to the default config
file. It does not copy your current settings. If the custom file goes missing, `gi` stops with an error
instead of running without your settings.

## Errors

Invalid TOML or an unknown key stops `gi <template>`, `list`, `search` and `update` with an error. A broken
config is never ignored, since it may have said `offline = true`.
