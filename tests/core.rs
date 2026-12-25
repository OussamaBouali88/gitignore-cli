use gitignore_cli::config::Update;
use gitignore_cli::index::{Scope, Store, builtin_aliases};
use gitignore_cli::source::{self, Updated};
use gitignore_cli::writer::{Section, merge};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, UNIX_EPOCH};

fn section(id: &str, body: &str) -> Section {
    Section {
        id: id.into(),
        body: body.into(),
    }
}

/// Written by scripts/update-templates.sh along with the archive.
fn template_count() -> usize {
    include_str!("../vendor/templates.count")
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn every_template_resolves_by_id() {
    let store = source::embedded();
    assert_eq!(store.templates.len(), template_count());
    assert_eq!(store.commit.len(), 40);
    for t in &store.templates {
        assert_eq!(store.resolve(&t.id()).unwrap().template.id(), t.id());
    }
    // An upstream rename must not leave a built-in alias pointing nowhere.
    for (name, target) in builtin_aliases() {
        assert!(store.resolve(target).is_some(), "{name} -> {target}");
    }
}

#[test]
fn symlinked_templates_hold_patterns_not_filenames() {
    let store = source::embedded();
    for (link, target) in [
        ("root:Clojure", "root:Leiningen"),
        ("root:Fortran", "root:C++"),
        ("global:Octave", "global:MATLAB"),
    ] {
        let body = &store.resolve(link).unwrap().template.content;
        assert_eq!(body, &store.resolve(target).unwrap().template.content);
        assert!(!body.trim().ends_with(".gitignore"));
    }
}

#[test]
fn aliases_scopes_and_precedence() {
    let store = source::embedded();
    let id = |q: &str| store.resolve(q).map(|m| m.template.id());
    assert_eq!(id("py").unwrap(), "root:Python");
    assert_eq!(id("PyCharm").unwrap(), "global:JetBrains");
    assert_eq!(id("nb").unwrap(), "community:Python/JupyterNotebooks");
    assert_eq!(id("GLOBAL:mac").unwrap(), "global:macOS");
    assert_eq!(id("racket").unwrap(), "root:Racket");
    assert_eq!(id("community:racket").unwrap(), "community:Racket");
    assert_eq!(
        store.resolve("racket").unwrap().others[0].scope,
        Scope::Community
    );
    assert_eq!(id("bogus:python"), None);
    assert_eq!(id("nope"), None);
}

#[test]
fn merge_is_idempotent_and_keeps_hand_written_lines() {
    let sections = [section("root:A", "*.a\n!keep.a\n")];
    let once = merge("mine.txt\n", &sections).unwrap();
    assert_eq!(
        once,
        "mine.txt\n\n# >>> gi: root:A >>>\n*.a\n!keep.a\n# <<< gi: root:A <<<\n"
    );
    assert_eq!(merge(&once, &sections).unwrap(), once);
    let after = format!("{once}tail\n");
    let replaced = merge(&after, &[section("root:A", "*.b")]).unwrap();
    assert_eq!(
        replaced,
        "mine.txt\n\n# >>> gi: root:A >>>\n*.b\n# <<< gi: root:A <<<\ntail\n"
    );
}

#[test]
fn merge_keeps_crlf_and_rejects_broken_markers() {
    let out = merge("x\r\n", &[section("root:A", "a\nb")]).unwrap();
    assert!(!out.replace("\r\n", "").contains('\n'));
    assert!(merge("# >>> gi: root:A >>>\nmine\n", &[section("root:A", "a")]).is_err());
    assert!(merge("# <<< gi: root:A <<<\n", &[section("root:A", "a")]).is_err());
}

#[test]
fn refresh_is_due_only_when_enabled_and_old_enough() {
    let day = |n: u64| UNIX_EPOCH + Duration::from_secs(n * 24 * 60 * 60);
    let every = |max_age_days| Update {
        auto: true,
        max_age_days,
    };
    let due = |built, checked, now| source::refresh_due(&every(14), built, checked, now);
    let second = Duration::from_secs(1);

    assert!(!due(day(100), None, day(114)));
    assert!(due(day(100), None, day(114) + second));
    // Whichever of the build and the last check is newer counts.
    assert!(!due(day(100), Some(day(120)), day(130)));
    assert!(!due(day(120), Some(day(100)), day(130)));
    assert!(due(day(100), Some(day(110)), day(130)));
    // A clock set before the build date is not a reason to refresh.
    assert!(!due(day(100), None, day(90)));

    let off = Update {
        auto: false,
        max_age_days: 1,
    };
    assert!(!source::refresh_due(&off, day(100), None, day(999)));
}

#[test]
fn bad_archives_are_rejected() {
    assert!(Store::from_tar_gz(b"not a tarball").is_err());
}

/// Serve one canned HTTP response and return its URL.
fn serve(status: &str, headers: &str, body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/t", listener.local_addr().unwrap());
    let head = format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]);
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
    });
    url
}

#[test]
fn update_stores_good_archives_and_keeps_them_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("templates.tar.gz");
    let bytes = include_bytes!("../vendor/templates.tar.gz").to_vec();
    let go = |url: String| source::update(&url, dir.path(), Duration::from_secs(5));

    let ok = serve("200 OK", "etag: \"v1\"\r\n", bytes.clone());
    assert_eq!(go(ok), Ok(Updated::Fresh(template_count())));
    assert_eq!(
        go(serve("304 Not Modified", "", vec![])),
        Ok(Updated::Unchanged)
    );
    let limited = go(serve(
        "429 Too Many Requests",
        "retry-after: 60\r\n",
        vec![],
    ));
    assert!(limited.unwrap_err().contains("retry after 60"));
    assert!(go(serve("200 OK", "", bytes[..bytes.len() / 2].to_vec())).is_err());
    assert_eq!(std::fs::read(archive).unwrap(), bytes);
}

#[test]
fn user_aliases_add_override_and_shadow() {
    let store = source::embedded();
    let config = gitignore_cli::config::parse(
        "[aliases]\nTF = \"Terraform\"\nmac = \"global:Windows\"\npython = \"node\"\na = \"tf\"\n",
    )
    .unwrap();
    let id = |q: &str| {
        store
            .resolve_with(q, &config.aliases)
            .map(|m| m.template.id())
    };
    assert_eq!(id("tf").unwrap(), "root:Terraform");
    assert_eq!(id("Mac").unwrap(), "global:Windows");
    assert_eq!(id("python").unwrap(), "root:Node");
    assert_eq!(id("root:python").unwrap(), "root:Node");
    assert_eq!(id("py").unwrap(), "root:Python");
    assert_eq!(id("a"), None, "aliases do not chain");
}

#[test]
fn config_mistakes_are_errors() {
    use gitignore_cli::config::parse;
    assert!(!parse("").unwrap().offline);
    assert!(parse("offline = true\n[aliases]").unwrap().offline);
    assert!(parse("[aliases]\noffline = \"true\"").is_err());
    assert!(parse("[aliases]\noffline = true").is_err());
    for bad in [
        "[alias]\nx = \"Node\"",
        "[aliases]\nx = 1",
        "[aliases]\n\"a:b\" = \"Node\"",
        "[aliases]\nx = \"\"",
        "[aliases]\nx = \"Node\"\nX = \"Python\"",
        "[aliases",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}
