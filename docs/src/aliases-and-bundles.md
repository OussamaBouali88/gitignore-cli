# Aliases and bundles

## Aliases

An alias is another name for one template. Common ones are built in, such as `py`, `win` and `intellij`.

```sh
gi config aliases                      # list built-in aliases and yours
gi config set aliases.tf Terraform
gi config set aliases.mac global:macOS # change a built-in
gi config unset aliases.mac            # restore it
```

- Your aliases win over built-in aliases and template names. `root:<name>` still reaches a template an alias hides.
- Alias names ignore case.
- A target is a template or a built-in alias, not another of your aliases.
- Built-in aliases are not copied into your config file, so they stay current when you upgrade.

## Bundles

A bundle is a named set of templates.

```sh
gi config set bundles.desktop windows macos linux vscode intellij
gi desktop python      # the five templates in desktop, then Python
```

- Members are templates or aliases, not other bundles.
- A bundle's name wins over a template name, ignores case, and cannot also be an alias.
- A bundle or alias named after a command, such as `list`, needs `gi add <name>`.
