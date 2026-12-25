# gitignore-cli: completions for the `gi` binary. All behaviour lives in the binary.
if (( $+functions[gi] )); then
  print -u2 "gitignore-cli: a 'gi' function is shadowing the binary. Remove 'gitignore' from plugins=(...)."
elif (( ! $+commands[gi] )); then
  print -u2 "gitignore-cli: 'gi' is not on PATH."
elif (( $+functions[compdef] )); then
  source <(command gi completions zsh)
fi
