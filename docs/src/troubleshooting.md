# Troubleshooting

## `gi` does something else

Run `type gi` (or `Get-Command gi` in PowerShell).

- A shell function usually means Oh My Zsh's `gitignore` plugin. Remove it from `plugins=(...)`.
- In PowerShell, `gi` is an alias for `Get-Item`. See [Shell setup](shells.md#powershell).

## `.gitignore exists; pass --append or --force`

There is no terminal to ask in, as in a script or CI job. Choose one of the two flags.

## `section ... has no end marker`

A marker line was removed or edited. Restore the matching `# >>> gi:` or `# <<< gi:` line, or delete both
and run `gi` again.

## The same template appears twice

The older section's markers were changed, so `gi` could not find it and added a new one. Delete the old copy.

## A file is still tracked by Git

Ignore rules don't apply to files Git already tracks. Untrack it, keeping it on disk:

```sh
git rm --cached <file>
```

`git check-ignore -v <file>` shows which rule ignores a file.

## `could not refresh templates`

`gi` used the local copy. Check your connection or set `HTTPS_PROXY`. To stop trying, see
[Updates and offline use](updates.md).

## `config file ... does not exist`

A custom config file set with `gi config set-path` has moved. Run `gi config init` to recreate it there, or
`gi config reset-path`.
