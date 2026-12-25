use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn gi(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gi"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("GI_NO_AUTO_UPDATE", "1")
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_COUNT")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn creates_then_refuses_to_change_without_a_flag() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join(".gitignore");
    assert!(gi(d.path(), &["python"]).status.success());
    let first = fs::read_to_string(&file).unwrap();
    assert!(
        gi(d.path(), &["python"]).status.success(),
        "no change needs no prompt"
    );
    assert_eq!(gi(d.path(), &["node"]).status.code(), Some(2));
    assert_eq!(fs::read_to_string(&file).unwrap(), first);
    assert!(gi(d.path(), &["node", "--append"]).status.success());
    assert!(fs::read_to_string(&file).unwrap().starts_with(&first));
}

#[test]
fn unknown_names_write_nothing_and_exit_3() {
    let d = tempfile::tempdir().unwrap();
    for args in [&["python", "nope"][..], &["-p", "nope"]] {
        let out = gi(d.path(), args);
        assert_eq!(out.status.code(), Some(3));
        assert!(out.stdout.is_empty());
    }
    assert!(!d.path().join(".gitignore").exists());
}

#[test]
fn flags_work_after_names_and_dry_run_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let out = gi(d.path(), &["python", "-p"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("__pycache__/"));
    assert!(gi(d.path(), &["python", "--dry-run"]).status.success());
    assert!(!d.path().join(".gitignore").exists());
}

#[test]
fn global_honours_git_config_then_xdg() {
    let d = tempfile::tempdir().unwrap();
    assert!(gi(d.path(), &["-g", "macos"]).status.success());
    assert!(d.path().join("config/git/ignore").exists());
    fs::write(
        d.path().join(".gitconfig"),
        "[core]\n\texcludesFile = ~/mine\n",
    )
    .unwrap();
    assert!(gi(d.path(), &["-g", "macos"]).status.success());
    assert!(d.path().join("mine").exists());
}

#[cfg(unix)]
#[test]
fn keeps_symlinks_and_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real");
    fs::write(&real, "x\n").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
    symlink("real", d.path().join(".gitignore")).unwrap();
    assert!(gi(d.path(), &["python", "--append"]).status.success());
    assert!(d.path().join(".gitignore").is_symlink());
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[test]
fn reads_aliases_from_the_config_file() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("config/gitignore-cli");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("config.toml"), "[aliases]\ntf = \"Terraform\"\n").unwrap();
    let out = gi(d.path(), &["-p", "tf"]);
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("# >>> gi: root:Terraform >>>"));
    fs::write(dir.join("config.toml"), "[aliases").unwrap();
    let out = gi(d.path(), &["-p", "python"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("config.toml"));
    assert_eq!(gi(d.path(), &["list"]).status.code(), Some(1));
    assert!(gi(d.path(), &["completions", "bash"]).status.success());
}

#[test]
fn config_set_and_unset_keep_comments_and_reject_bad_values() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("config/gitignore-cli/config.toml");
    let set = |args: &[&str]| gi(d.path(), &[&["config", "set"], args].concat());
    assert!(set(&["aliases.tf", "Terraform"]).status.success());
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        // Anchored to the line start: a template comment shows the same pair.
        text.replace("\ntf = \"Terraform\"", "\ntf = \"Terraform\" # infra"),
    )
    .unwrap();
    assert!(set(&["aliases.TF", "Node"]).status.success());
    assert!(set(&["offline", "true"]).status.success());
    assert!(set(&["update.max_age_days", "14"]).status.success());
    // Only the values differ from the starter file; every comment stays put.
    let expected = gitignore_cli::config::TEMPLATE
        .replace("offline = false", "offline = true")
        .replace("max_age_days = 7\n", "max_age_days = 14\n")
        .replace("[aliases]\n", "[aliases]\ntf = \"Node\" # infra\n");
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text, expected);

    for (args, code) in [
        (&["aliases.x", "nope"][..], 3),
        (&["bundles.x", "python", "nope"], 3),
        (&["bundles.tf", "python"], 1),
        (&["offline", "maybe"], 1),
        (&["update.auto", "maybe"], 1),
        (&["update.max_age_days", "0"], 1),
        (&["colour", "red"], 2),
    ] {
        assert_eq!(set(args).status.code(), Some(code), "{args:?}");
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), text);

    for key in ["aliases.Tf", "update.max_age_days"] {
        assert!(gi(d.path(), &["config", "unset", key]).status.success());
    }
    let expected = expected
        .replace("tf = \"Node\" # infra\n", "")
        .replace("max_age_days = 14\n", "");
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    let again = gi(d.path(), &["config", "unset", "aliases.tf"]);
    assert_eq!(again.status.code(), Some(1));
}

#[test]
fn config_aliases_lists_built_ins_and_overrides() {
    let d = tempfile::tempdir().unwrap();
    for (key, value) in [("aliases.mac", "global:macOS"), ("aliases.tf", "Terraform")] {
        assert!(
            gi(d.path(), &["config", "set", key, value])
                .status
                .success()
        );
    }
    let out = gi(d.path(), &["config", "aliases"]);
    let text = String::from_utf8_lossy(&out.stdout);
    let rows: Vec<Vec<_>> = text
        .lines()
        .map(|l| l.split_whitespace().collect())
        .collect();
    for row in [
        "mac global:macOS yours (overrides built-in)",
        "py Python built-in",
        "tf Terraform yours",
    ] {
        let row: Vec<_> = row.split(' ').collect();
        assert!(rows.contains(&row), "{row:?} missing from:\n{text}");
    }
    assert_eq!(rows.iter().filter(|r| r[0] == "mac").count(), 1);
}

#[test]
fn bundles_expand_to_their_templates() {
    let d = tempfile::tempdir().unwrap();
    let out = gi(
        d.path(),
        &[
            "config",
            "set",
            "bundles.Desktop",
            "windows",
            "macos",
            "linux",
            "vscode",
            "intellij",
        ],
    );
    assert!(out.status.success());
    let out = gi(d.path(), &["-p", "desktop", "macos", "python"]);
    let text = String::from_utf8_lossy(&out.stdout);
    let ids: Vec<_> = text
        .lines()
        .filter_map(|l| l.strip_prefix("# >>> gi: ")?.strip_suffix(" >>>"))
        .collect();
    assert_eq!(
        ids,
        [
            "global:Windows",
            "global:macOS",
            "global:Linux",
            "global:VisualStudioCode",
            "global:JetBrains",
            "root:Python",
        ]
    );
}

#[test]
fn custom_config_path_is_used_and_must_exist() {
    let d = tempfile::tempdir().unwrap();
    let custom = d.path().join("dotfiles/gi.toml");
    assert!(
        gi(d.path(), &["config", "set-path", "dotfiles/gi.toml"])
            .status
            .success()
    );
    assert!(
        gi(d.path(), &["config", "set", "aliases.tf", "Terraform"])
            .status
            .success()
    );
    assert!(fs::read_to_string(&custom).unwrap().contains("Terraform"));
    assert!(gi(d.path(), &["-p", "tf"]).status.success());

    // It may have held `offline = true`, so it must not count as empty.
    fs::remove_file(&custom).unwrap();
    assert_eq!(gi(d.path(), &["-p", "python"]).status.code(), Some(1));
    assert!(gi(d.path(), &["config", "reset-path"]).status.success());
    assert!(gi(d.path(), &["-p", "python"]).status.success());

    fs::write(&custom, "not toml [").unwrap();
    let out = gi(d.path(), &["config", "set-path", "dotfiles/gi.toml"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(gi(d.path(), &["-p", "python"]).status.success());
}

/// Like `gi`, but with auto-update left enabled. The dead proxy stops it
/// reaching GitHub.
fn gi_auto_update(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gi"))
        .args(args)
        .current_dir(dir)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env_remove("GI_NO_AUTO_UPDATE")
        .env_remove("ALL_PROXY")
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .output()
        .unwrap()
}

#[test]
fn settings_that_forbid_refreshing_make_no_attempt() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("config/gitignore-cli");
    fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| gi_auto_update(d.path(), args);
    // The shortest interval, so only the setting under test holds a refresh back.
    for settings in [
        "offline = true\n[update]\nmax_age_days = 1\n",
        "[update]\nauto = false\nmax_age_days = 1\n",
    ] {
        fs::write(dir.join("config.toml"), settings).unwrap();
        for args in [&["-p", "python"][..], &["list"], &["search", "py"]] {
            assert!(run(args).status.success());
        }
        // Every attempt is recorded here before connecting.
        let checked = d.path().join("cache/gitignore-cli/checked");
        assert!(!checked.exists(), "{settings}");
    }
    fs::write(dir.join("config.toml"), "offline = true\n").unwrap();
    assert_eq!(run(&["update"]).status.code(), Some(2));
}
