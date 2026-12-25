# Updates and offline use

`gi` has a copy of the templates built in. Newer ones are downloaded from
[github/gitignore](https://github.com/github/gitignore) and cached. `gi` uses whichever of the two is newer.

## Automatic refresh

When the templates are more than 7 days old, adding, listing or searching first checks for new ones. If that
fails, `gi` prints a warning and carries on with the local copy. A failed check still counts, so the next
automatic try is one interval later. `gi update` tries at once.

## Controlling it

| Setting | Automatic refresh | `gi update` |
|---|---|---|
| default | yes | yes |
| `update.auto = false` | no | yes |
| `offline = true` | no | refused |

```sh
gi config set update.max_age_days 14
gi config set update.auto false
gi config set offline true
```

For a single run, use `gi --offline python`, or put the flag after a subcommand: `gi list --offline`.
Setting `GI_NO_AUTO_UPDATE=1` turns off the automatic refresh only.

With `offline = true`, templates change only when you upgrade `gi`, apart from any already cached. It is a
personal preference, not an enforced policy.

## The cache

Downloads are kept in `$XDG_CACHE_HOME/gitignore-cli`, else `%LOCALAPPDATA%\gitignore-cli` on Windows,
else `~/.cache/gitignore-cli`. It is safe to delete.

## Where the built-in templates come from

The archive in the binary is made with `git archive` from a commit of `github/gitignore`; `gi --version`
shows which. Every change to it is compared with that commit by CI, and a scheduled job proposes a newer one
each quarter.
