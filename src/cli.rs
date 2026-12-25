use crate::config;
use crate::index::{self, Scope, Store};
use crate::source::{self, Updated};
use crate::writer::{self, Section};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

const AFTER_HELP: &str = "\
Templates: NAME or SCOPE:NAME, where SCOPE is root, global or community.
A bundle from your config can be used wherever a template name can.

Examples:
  gi python macos            add two templates to ./.gitignore
  gi -p global:vim           print without writing
  gi -g macos                add to Git's global excludes file

Configuration (see `gi config --help`):
  gi config init                          write a starter config file
  gi config set aliases.tf Terraform      add an alias
  gi config aliases                       list built-in aliases and yours
  gi config set bundles.desktop windows macos linux vscode intellij
  gi desktop python                       use the bundle
  gi config set offline true              never use the network
  gi config set update.auto false         update only with `gi update`
  gi config set update.max_age_days 14    days between refreshes (default 7)
  gi config unset aliases.tf              remove a setting
  gi config show                          print the config file
  gi config set-path ~/dotfiles/gi.toml   keep the config elsewhere

The config file is ~/.config/gitignore-cli/config.toml ($XDG_CONFIG_HOME is
honoured) unless changed with `gi config set-path`; `gi config path` prints it.

Environment:
  GI_NO_AUTO_UPDATE=1        disable the automatic refresh

Exit status: 0 success, 1 failure, 2 usage error, 3 template not found.";

#[derive(Parser)]
#[command(
    name = "gi",
    version,
    about = "Build .gitignore files from github/gitignore templates",
    after_help = AFTER_HELP,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(flatten)]
    add: AddArgs,
    /// Never use the network
    #[arg(long, global = true)]
    offline: bool,
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Args)]
struct AddArgs {
    /// Templates to add
    templates: Vec<String>,
    /// Write to standard output only
    #[arg(short, long, conflicts_with_all = ["global", "append", "force", "dry_run"])]
    print: bool,
    /// Target Git's global excludes file
    #[arg(short, long)]
    global: bool,
    /// Update an existing file without asking
    #[arg(long, conflicts_with = "force")]
    append: bool,
    /// Overwrite the file, discarding its current contents
    #[arg(long)]
    force: bool,
    /// Show the change without writing it
    #[arg(long)]
    dry_run: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Add templates (the default command)
    Add(AddArgs),
    /// List available templates
    List {
        /// root, global or community
        #[arg(value_parser = ["root", "global", "community"], ignore_case = true)]
        scope: Option<String>,
    },
    /// Find templates whose name contains a string
    Search { query: String },
    /// Download the latest templates
    Update,
    /// Create and change the config file
    Config {
        #[command(subcommand)]
        action: ConfigCmd,
    },
    /// Print a shell completion script
    Completions { shell: clap_complete::Shell },
    /// Write man pages into a directory
    #[command(hide = true)]
    Man { dir: PathBuf },
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// Write a starter config file
    Init {
        /// Replace an existing file
        #[arg(long)]
        force: bool,
    },
    /// Print the location of the config file
    Path,
    /// Keep the config in another file, creating it if needed
    SetPath { file: PathBuf },
    /// Go back to the default location
    ResetPath,
    /// Print the config file
    Show,
    /// List built-in aliases and yours
    Aliases,
    /// Change a setting
    #[command(after_help = "\
Keys:
  offline               true or false
  update.auto           true or false
  update.max_age_days   days between automatic refreshes, at least 1
  aliases.<NAME>        one template name
  bundles.<NAME>        one or more template names or aliases

Examples:
  gi config set offline true
  gi config set update.max_age_days 14
  gi config set aliases.ml community:Python/JupyterNotebooks
  gi config set bundles.desktop windows macos linux vscode intellij")]
    Set {
        key: String,
        #[arg(required = true)]
        values: Vec<String>,
    },
    /// Remove a setting
    Unset {
        /// A key listed in `gi config set --help`
        key: String,
    },
}

enum Failure {
    Run(String),
    Usage(String),
    NotFound,
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Run(e.to_string())
    }
}

pub fn run() -> ExitCode {
    let matches = command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    match dispatch(cli) {
        Ok(()) => ExitCode::SUCCESS,
        // A closed pipe, as in `gi list | head`, is not an error.
        Err(Failure::Run(m)) if m.contains("Broken pipe") => ExitCode::SUCCESS,
        Err(Failure::Run(m)) => {
            eprintln!("gi: {m}");
            ExitCode::from(1)
        }
        Err(Failure::Usage(m)) => {
            eprintln!("gi: {m}");
            ExitCode::from(2)
        }
        Err(Failure::NotFound) => ExitCode::from(3),
    }
}

fn command() -> clap::Command {
    let store = source::embedded();
    let short = store.commit.get(..7).unwrap_or("unknown");
    Cli::command().long_version(format!(
        "{} (embedded templates {short})",
        env!("CARGO_PKG_VERSION")
    ))
}

/// Read before any network use: a broken config must not be treated as online.
fn settings() -> Result<config::Config, Failure> {
    config::load().map_err(Failure::Run)
}

/// The current store, refreshed first when it is due and the settings allow.
fn store(offline: bool, config: &config::Config) -> Store {
    let store = source::load();
    let disabled = env::var_os("GI_NO_AUTO_UPDATE").is_some_and(|v| !v.is_empty());
    if offline || config.offline || disabled || !source::needs_refresh(&store, &config.update) {
        return store;
    }
    let Some(dir) = source::cache_dir() else {
        return store;
    };
    match source::update(source::URL, &dir, Duration::from_secs(3)) {
        Ok(Updated::Fresh(_)) => source::load(),
        Ok(Updated::Unchanged) => store,
        Err(e) => {
            eprintln!("gi: could not refresh templates, using local copy ({e})");
            store
        }
    }
}

fn dispatch(cli: Cli) -> Result<(), Failure> {
    let offline = cli.offline;
    let mut out = io::stdout().lock();
    match cli.command {
        None => add(cli.add, offline),
        Some(Cmd::Add(args)) => add(args, offline),
        Some(Cmd::List { scope }) => {
            let config = settings()?;
            let scope = scope.as_deref().and_then(Scope::parse);
            for t in &store(offline, &config).templates {
                if scope.is_none_or(|s| s == t.scope) {
                    writeln!(out, "{}", t.id())?;
                }
            }
            Ok(())
        }
        Some(Cmd::Search { query }) => {
            let store = store(offline, &settings()?);
            let hits = store.search(&query);
            if hits.is_empty() {
                eprintln!("gi: nothing matches '{query}'");
                return Err(Failure::NotFound);
            }
            for t in hits {
                writeln!(out, "{}", t.id())?;
            }
            Ok(())
        }
        Some(Cmd::Update) => {
            if offline {
                return Err(Failure::Usage("update cannot run with --offline".into()));
            }
            if settings()?.offline {
                return Err(Failure::Usage(
                    "update is disabled by offline = true in the config file".into(),
                ));
            }
            let dir =
                source::cache_dir().ok_or_else(|| Failure::Run("no cache directory".into()))?;
            match source::update(source::URL, &dir, Duration::from_secs(30))
                .map_err(Failure::Run)?
            {
                Updated::Fresh(n) => eprintln!("Updated: {n} templates."),
                Updated::Unchanged => eprintln!("Already up to date."),
            }
            Ok(())
        }
        Some(Cmd::Config { action }) => configure(action),
        Some(Cmd::Completions { shell }) => {
            // Built in memory so a closed pipe cannot panic.
            let mut script = Vec::new();
            clap_complete::generate(shell, &mut command(), "gi", &mut script);
            if shell == clap_complete::Shell::PowerShell {
                // `gi` is a built-in alias for Get-Item, which would win over gi.exe.
                out.write_all(&script)?;
                writeln!(
                    out,
                    "Remove-Item Alias:gi -Force -ErrorAction SilentlyContinue"
                )?;
                return Ok(());
            }
            out.write_all(&script)?;
            Ok(())
        }
        Some(Cmd::Man { dir }) => {
            fs::create_dir_all(&dir)?;
            clap_mangen::generate_to(command(), &dir)?;
            Ok(())
        }
    }
}

fn location() -> Result<config::Location, Failure> {
    config::location()
        .map_err(Failure::Run)?
        .ok_or_else(|| Failure::Run("cannot locate the home directory".into()))
}

fn read_config(path: &Path) -> Result<Option<String>, Failure> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Failure::Run(format!("cannot read {}: {e}", path.display()))),
    }
}

fn write_config(path: &Path, text: &str) -> Result<(), Failure> {
    writer::write_atomic(path, text.as_bytes())
        .map_err(|e| Failure::Run(format!("cannot write {}: {e}", path.display())))
}

fn configure(action: ConfigCmd) -> Result<(), Failure> {
    match action {
        ConfigCmd::Init { force } => {
            let path = location()?.path;
            if !force && path.exists() {
                return Err(Failure::Usage(format!(
                    "{} exists; pass --force to replace it",
                    path.display()
                )));
            }
            write_config(&path, config::TEMPLATE)?;
            eprintln!("Created {}", path.display());
        }
        ConfigCmd::Path => writeln!(io::stdout(), "{}", location()?.path.display())?,
        ConfigCmd::SetPath { file } => {
            let path = config::set_path(&file).map_err(Failure::Run)?;
            eprintln!("Config file is now {}", path.display());
        }
        ConfigCmd::ResetPath => {
            config::reset_path().map_err(Failure::Run)?;
            eprintln!("Config file is now {}", location()?.path.display());
        }
        ConfigCmd::Show => {
            let path = location()?.path;
            match read_config(&path)? {
                Some(text) => io::stdout().write_all(text.as_bytes())?,
                None => eprintln!(
                    "gi: no config file at {}; run `gi config init`",
                    path.display()
                ),
            }
        }
        ConfigCmd::Aliases => list_aliases()?,
        ConfigCmd::Set { key, values } => {
            let key = config::Key::parse(&key).map_err(Failure::Usage)?;
            let path = location()?.path;
            let text = read_config(&path)?.unwrap_or_else(|| config::TEMPLATE.into());
            let next = config::set(&text, &key, &values)
                .map_err(|e| Failure::Run(format!("{}: {e}", path.display())))?;
            check_targets(&key, &values, &next)?;
            write_config(&path, &next)?;
            eprintln!("Set {key} in {}", path.display());
            if let config::Key::Alias(name) | config::Key::Bundle(name) = &key {
                let name = name.to_lowercase();
                if name == "help" || command().find_subcommand(&name).is_some() {
                    eprintln!("gi: '{name}' is also a command; use it as `gi add {name}`");
                }
            }
        }
        ConfigCmd::Unset { key } => {
            let key = config::Key::parse(&key).map_err(Failure::Usage)?;
            let path = location()?.path;
            let text = read_config(&path)?.unwrap_or_default();
            let next = config::unset(&text, &key)
                .map_err(|e| Failure::Run(format!("{}: {e}", path.display())))?
                .ok_or_else(|| Failure::Run(format!("{key} is not set")))?;
            write_config(&path, &next)?;
            eprintln!("Removed {key} from {}", path.display());
        }
    }
    Ok(())
}

/// The aliases in effect: the user's replace built-ins of the same name.
fn list_aliases() -> Result<(), Failure> {
    let mut all: BTreeMap<String, (String, &str)> = index::builtin_aliases()
        .map(|(name, target)| (name.into(), (target.into(), "built-in")))
        .collect();
    for (name, target) in settings()?.aliases {
        let source = if all.contains_key(&name) {
            "yours (overrides built-in)"
        } else {
            "yours"
        };
        all.insert(name, (target, source));
    }
    let width = |heading: &str, values: &mut dyn Iterator<Item = &String>| {
        values
            .map(|v| v.chars().count())
            .fold(heading.len(), usize::max)
    };
    let names = width("ALIAS", &mut all.keys());
    let targets = width("TEMPLATE", &mut all.values().map(|(target, _)| target));
    let mut out = io::stdout().lock();
    writeln!(out, "{:names$}  {:targets$}  SOURCE", "ALIAS", "TEMPLATE")?;
    for (name, (target, source)) in &all {
        writeln!(out, "{name:names$}  {target:targets$}  {source}")?;
    }
    Ok(())
}

/// Refuse an alias or bundle naming a template that does not exist.
fn check_targets(key: &config::Key, values: &[String], next: &str) -> Result<(), Failure> {
    if !matches!(key, config::Key::Alias(_) | config::Key::Bundle(_)) {
        return Ok(());
    }
    let aliases = config::parse(next).map_err(Failure::Run)?.aliases;
    let store = source::load();
    let mut missing = false;
    for value in values {
        let found = match key {
            // Aliases do not chain, so only bundles may use the user's.
            config::Key::Bundle(_) => store.resolve_with(value, &aliases),
            _ => store.resolve(value),
        };
        if found.is_none() {
            missing = true;
            eprintln!("gi: no template named '{value}'");
        }
    }
    if missing {
        return Err(Failure::NotFound);
    }
    Ok(())
}

fn add(args: AddArgs, offline: bool) -> Result<(), Failure> {
    if args.templates.is_empty() {
        eprintln!("{}", command().render_help());
        return Err(Failure::Usage("name at least one template".into()));
    }
    let config = settings()?;
    let store = store(offline, &config);
    let mut sections: Vec<Section> = Vec::new();
    let mut missing = false;
    for (query, bundle) in config.expand(&args.templates) {
        let Some(found) = store.resolve_with(query, &config.aliases) else {
            missing = true;
            eprintln!("gi: no template named '{query}'");
            if let Some(bundle) = bundle {
                eprintln!("    listed in your bundle '{bundle}'");
            }
            let bare = query.rsplit(':').next().unwrap_or(query).to_lowercase();
            if let Some(target) = config.aliases.get(&bare) {
                eprintln!("    your config maps '{bare}' to '{target}'");
            }
            let name = query.rsplit(':').next().unwrap_or(query);
            let hints: Vec<_> = store.search(name).iter().take(5).map(|t| t.id()).collect();
            if !name.is_empty() && !hints.is_empty() {
                eprintln!("    did you mean: {}", hints.join(", "));
            }
            continue;
        };
        let id = found.template.id();
        if !found.others.is_empty() {
            let others: Vec<_> = found.others.iter().map(|t| t.id()).collect();
            eprintln!(
                "gi: '{query}' resolved to {id}; also: {}",
                others.join(", ")
            );
        }
        if !sections.iter().any(|s| s.id == id) {
            sections.push(Section {
                id,
                body: found.template.content.clone(),
            });
        }
    }
    // All or nothing: one unknown name writes nothing.
    if missing {
        return Err(Failure::NotFound);
    }

    if args.print {
        let text = writer::merge("", &sections).map_err(Failure::Run)?;
        io::stdout().write_all(text.as_bytes())?;
        return Ok(());
    }

    let path = if args.global {
        global_excludes()?
    } else {
        PathBuf::from(".gitignore")
    };
    let shown = path.display();
    let existing = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(Failure::Run(format!("cannot read {shown}: {e}"))),
    };
    let base = match &existing {
        Some(bytes) if !args.force => std::str::from_utf8(bytes)
            .map_err(|_| Failure::Run(format!("{shown} is not UTF-8; left unchanged")))?,
        _ => "",
    };
    let mut next = writer::merge(base, &sections).map_err(Failure::Run)?;
    if existing.as_deref() == Some(next.as_bytes()) {
        eprintln!("{shown} is already up to date.");
        return Ok(());
    }
    if args.dry_run {
        let before = String::from_utf8_lossy(existing.as_deref().unwrap_or_default());
        let label = shown.to_string();
        let diff = similar::TextDiff::from_lines(before.as_ref(), next.as_str());
        write!(
            io::stdout(),
            "{}",
            diff.unified_diff().header(&label, &label)
        )?;
        return Ok(());
    }
    if existing.is_some() && !args.append && !args.force {
        match ask(&shown.to_string())? {
            'a' => {}
            'o' => next = writer::merge("", &sections).map_err(Failure::Run)?,
            'p' => {
                io::stdout().write_all(existing.as_deref().unwrap_or_default())?;
                return Ok(());
            }
            _ => return Err(Failure::Run(format!("cancelled; {shown} was not changed"))),
        }
    }
    writer::write_atomic(&path, next.as_bytes())
        .map_err(|e| Failure::Run(format!("cannot write {shown}: {e}")))?;
    let verb = if existing.is_some() {
        "Updated"
    } else {
        "Created"
    };
    eprintln!("{verb} {shown} ({} template(s)).", sections.len());
    Ok(())
}

fn ask(label: &str) -> Result<char, Failure> {
    if !io::stdin().is_terminal() {
        return Err(Failure::Usage(format!(
            "{label} exists; pass --append or --force when not in a terminal"
        )));
    }
    eprint!("{label} already exists.\n\n[a]ppend, [o]verride, [p]rint, or [c]ancel: ");
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    Ok(match line.trim().to_lowercase().as_str() {
        "a" | "append" => 'a',
        "o" | "override" => 'o',
        "p" | "print" => 'p',
        _ => 'c',
    })
}

/// `core.excludesFile` if set, otherwise Git's documented default.
fn global_excludes() -> Result<PathBuf, Failure> {
    let configured = Command::new("git")
        .args([
            "config",
            "--global",
            "--includes",
            "--path",
            "--get",
            "core.excludesFile",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim_end_matches(['\r', '\n']).to_string())
        .filter(|s| !s.is_empty());
    if let Some(path) = configured {
        return Ok(PathBuf::from(path));
    }
    config::config_home()
        .map(|d| d.join("git").join("ignore"))
        .ok_or_else(|| Failure::Run("cannot locate the home directory".into()))
}
