# Shell setup

Homebrew installs completions for bash, zsh and fish. See
[Homebrew's shell completion guide](https://docs.brew.sh/Shell-Completion) if they don't load. For other
installs, use the steps below.

## zsh

After `compinit` in `~/.zshrc`:

```sh
source <(gi completions zsh)
```

### Oh My Zsh

The bundled `gitignore` plugin also defines `gi`, and it hides this program. Remove `gitignore` from
`plugins=(...)`.

For completions, you can use the plugin in this repository: copy `shell/gitignore-cli.plugin.zsh` to
`$ZSH_CUSTOM/plugins/gitignore-cli/` and add `gitignore-cli` to `plugins=(...)`.

## bash

```sh
source <(gi completions bash)
```

## fish

```sh
gi completions fish > ~/.config/fish/completions/gi.fish
```

## PowerShell

`gi` is a built-in alias for `Get-Item`. Add to `$PROFILE`:

```powershell
Remove-Item Alias:gi -Force -ErrorAction SilentlyContinue
gi completions powershell | Out-String | Invoke-Expression
```

## Elvish

`gi completions elvish` prints a script to load from `rc.elv`.

## Man pages

Homebrew installs them, so `man gi` works. Otherwise:

```sh
gi man ./man
man ./man/gi.1
```
