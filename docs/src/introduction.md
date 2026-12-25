# Introduction

`gi` builds `.gitignore` files from the [github/gitignore](https://github.com/github/gitignore) templates.

```sh
gi python macos
```

That writes both templates to `./.gitignore`, creating the file if needed.

- **Works offline.** The templates are built into the binary.
- **Keeps your lines.** Each template goes in a marked section, and only those sections are rewritten.
- **Remembers your setup.** Name a set of templates once, then add it to any project.
- **Stays current.** New templates are fetched weekly, on your terms.

Start with [Installation](installation.md), then [Creating ignore files](usage.md).
