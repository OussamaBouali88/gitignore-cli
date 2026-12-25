# Commands

`gi --help` and `gi help <command>` print the same information for your installed version.

| Command | Does |
|---|---|
| `gi <template>...` | add templates to `./.gitignore` |
| `gi add <template>...` | the same, for names that are also commands |
| `gi list [scope]` | list templates |
| `gi search <text>` | find templates whose name contains the text |
| `gi update` | download the latest templates |
| `gi config init [--force]` | write a starter config file |
| `gi config show` | print the config file |
| `gi config path` | print its location |
| `gi config set-path <file>` | keep the config in another file |
| `gi config reset-path` | go back to the default location |
| `gi config aliases` | list built-in aliases and yours |
| `gi config set <key> <value>...` | change a setting |
| `gi config unset <key>` | remove a setting |
| `gi completions <shell>` | print a completion script |

## Options for adding templates

| Option | Does |
|---|---|
| `-p`, `--print` | write to standard output only |
| `-g`, `--global` | target Git's global excludes file |
| `--append` | update an existing file without asking |
| `--force` | overwrite the file, discarding its contents |
| `--dry-run` | show the change without writing it |
| `--offline` | never use the network |

## Config keys

| Key | Value |
|---|---|
| `offline` | `true` or `false` |
| `update.auto` | `true` or `false` |
| `update.max_age_days` | days, at least 1 |
| `aliases.<name>` | one template name |
| `bundles.<name>` | one or more template names or aliases |

## Environment variables

| Variable | Effect |
|---|---|
| `GI_NO_AUTO_UPDATE` | if not empty, no automatic refresh |
| `XDG_CONFIG_HOME` | where the config is looked for |
| `XDG_CACHE_HOME` | where downloads are cached |
| `HTTPS_PROXY` | proxy for downloads |

## Exit status

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | failure |
| 2 | usage error |
| 3 | template not found |
