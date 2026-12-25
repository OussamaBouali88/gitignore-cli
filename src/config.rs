//! Optional user configuration.

use crate::writer::write_atomic;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

/// Starting content of a new config file.
pub const TEMPLATE: &str = "\
# gitignore-cli configuration
# Edit by hand, or with `gi config set` and `gi config unset`.

# Use gitignore-cli in offline mode
# false: allow new `.gitignore` templates to be fetched (default)
# true: disable network access and use only packaged or cached templates
offline = false

# Template updates. Defaults:
#   auto = true         refresh templates automatically; `gi update` works for ad-hoc updates
#   max_age_days = 7    days between automatic refreshes
[update]
auto = true
max_age_days = 7

# Add aliases for fetching templates, e.g. tf = \"Terraform\"
# `gi list` shows available templates
[aliases]

# Bundle sets of templates, e.g. desktop = [\"windows\", \"macos\", \"linux\"]
# `gi desktop` will generate a .gitignore with all templates from the bundle.
[bundles]
";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Never use the network.
    #[serde(default)]
    pub offline: bool,
    #[serde(default)]
    pub update: Update,
    /// Alias (lower case after loading) to `name` or `scope:name`.
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    /// Bundle name (lower case after loading) to template names or aliases.
    #[serde(default)]
    pub bundles: BTreeMap<String, Vec<String>>,
}

/// How the cached templates are kept current.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Update {
    /// Refresh without being asked.
    pub auto: bool,
    /// Days between automatic refreshes, at least 1.
    pub max_age_days: u32,
}

impl Default for Update {
    fn default() -> Self {
        Self {
            auto: true,
            max_age_days: 7,
        }
    }
}

impl Config {
    /// Replace bundle names by their members, each paired with its bundle.
    /// Bundles do not nest.
    pub fn expand<'a>(&'a self, queries: &'a [String]) -> Vec<(&'a str, Option<&'a str>)> {
        let mut expanded = Vec::new();
        for query in queries {
            match self.bundles.get(&query.to_lowercase()) {
                Some(members) => {
                    expanded.extend(members.iter().map(|m| (m.as_str(), Some(query.as_str()))))
                }
                None => expanded.push((query.as_str(), None)),
            }
        }
        expanded
    }
}

/// `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn config_home() -> Option<PathBuf> {
    let var = |k| env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_CONFIG_HOME").or_else(|| {
        var("HOME")
            .or_else(|| var("USERPROFILE"))
            .map(|h| h.join(".config"))
    })
}

fn own_dir() -> Option<PathBuf> {
    config_home().map(|d| d.join("gitignore-cli"))
}

pub fn default_path() -> Option<PathBuf> {
    own_dir().map(|d| d.join("config.toml"))
}

/// Holds the custom config location. It stays in the default directory.
fn pointer_path() -> Option<PathBuf> {
    own_dir().map(|d| d.join("config-path"))
}

pub struct Location {
    pub path: PathBuf,
    /// Set with `set_path`, so the file is expected to exist.
    pub custom: bool,
}

/// The config file in use; `None` when there is no home directory.
pub fn location() -> Result<Option<Location>, String> {
    let (Some(default), Some(pointer)) = (default_path(), pointer_path()) else {
        return Ok(None);
    };
    let text = match fs::read_to_string(&pointer) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read {}: {e}", pointer.display())),
    };
    let custom = text.trim_end_matches(['\r', '\n']);
    if custom.is_empty() {
        return Ok(Some(Location {
            path: default,
            custom: false,
        }));
    }
    let path = PathBuf::from(custom);
    if !path.is_absolute() {
        return Err(format!(
            "{} must hold an absolute path; run `gi config reset-path`",
            pointer.display()
        ));
    }
    Ok(Some(Location { path, custom: true }))
}

/// Use `file` as the config from now on, creating it if it does not exist.
/// Returns its absolute path.
pub fn set_path(file: &Path) -> Result<PathBuf, String> {
    let (Some(default), Some(pointer)) = (default_path(), pointer_path()) else {
        return Err("cannot locate the home directory".into());
    };
    let file =
        std::path::absolute(file).map_err(|e| format!("invalid path {}: {e}", file.display()))?;
    let shown = file.display();
    let name = file
        .to_str()
        .ok_or_else(|| format!("{shown} is not UTF-8"))?;
    match fs::read_to_string(&file) {
        Ok(text) => {
            parse(&text).map_err(|e| format!("{shown}: {e}"))?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            write_atomic(&file, TEMPLATE.as_bytes())
                .map_err(|e| format!("cannot write {shown}: {e}"))?;
        }
        Err(e) => return Err(format!("cannot read {shown}: {e}")),
    }
    if file == default {
        reset_path()?;
    } else {
        write_atomic(&pointer, format!("{name}\n").as_bytes())
            .map_err(|e| format!("cannot write {}: {e}", pointer.display()))?;
    }
    Ok(file)
}

/// Go back to the default location. The custom file is left in place.
pub fn reset_path() -> Result<(), String> {
    let Some(pointer) = pointer_path() else {
        return Ok(());
    };
    match fs::remove_file(&pointer) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {e}", pointer.display()))
        }
        _ => Ok(()),
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let raw: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut aliases = BTreeMap::new();
    for (name, target) in raw.aliases {
        if name.is_empty() || name.contains(':') || target.is_empty() {
            return Err(format!(
                "invalid alias \"{name}\" = \"{target}\": the name needs to be non-empty \
                 without ':', and the target non-empty"
            ));
        }
        // A quoted "true" below the table header would otherwise become an alias
        // and leave the user online.
        if name.eq_ignore_ascii_case("offline") {
            return Err("`offline` must be set above [aliases], as offline = true".into());
        }
        if aliases.insert(name.to_lowercase(), target).is_some() {
            return Err(format!(
                "alias \"{name}\" is defined twice (names ignore case)"
            ));
        }
    }
    let mut bundles = BTreeMap::new();
    for (name, members) in raw.bundles {
        if name.is_empty()
            || name.contains(':')
            || members.is_empty()
            || members.iter().any(String::is_empty)
        {
            return Err(format!(
                "invalid bundle \"{name}\": the name needs to be non-empty without ':', \
                 and the list needs at least one non-empty template name"
            ));
        }
        if name.eq_ignore_ascii_case("offline") {
            return Err("`offline` must be set above [bundles], as offline = true".into());
        }
        let lower = name.to_lowercase();
        if aliases.contains_key(&lower) {
            return Err(format!("\"{name}\" is both an alias and a bundle"));
        }
        if bundles.insert(lower, members).is_some() {
            return Err(format!(
                "bundle \"{name}\" is defined twice (names ignore case)"
            ));
        }
    }
    if raw.update.max_age_days == 0 {
        return Err(
            "update.max_age_days must be at least 1; use update.auto = false to disable".into(),
        );
    }
    Ok(Config {
        offline: raw.offline,
        update: raw.update,
        aliases,
        bundles,
    })
}

/// A missing default file is an empty config. A missing custom file or a broken
/// one is an error, never ignored.
pub fn load() -> Result<Config, String> {
    let Some(Location { path, custom }) = location()? else {
        return Ok(Config::default());
    };
    match fs::read_to_string(&path) {
        Ok(text) => parse(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound && !custom => Ok(Config::default()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(format!(
            "config file {} does not exist; run `gi config init` or `gi config reset-path`",
            path.display()
        )),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// A setting that `set` and `unset` can change.
pub enum Key {
    Offline,
    UpdateAuto,
    UpdateMaxAgeDays,
    Alias(String),
    Bundle(String),
}

impl Key {
    /// `offline`, `update.auto`, `update.max_age_days`, `aliases.<name>` or
    /// `bundles.<name>`. Names may contain dots.
    pub fn parse(key: &str) -> Result<Self, String> {
        match key.split_once('.') {
            None if key == "offline" => Ok(Self::Offline),
            Some(("update", "auto")) => Ok(Self::UpdateAuto),
            Some(("update", "max_age_days")) => Ok(Self::UpdateMaxAgeDays),
            Some(("aliases", name)) if !name.is_empty() => Ok(Self::Alias(name.into())),
            Some(("bundles", name)) if !name.is_empty() => Ok(Self::Bundle(name.into())),
            _ => Err(format!(
                "unknown key '{key}'; use offline, update.auto, update.max_age_days, \
                 aliases.<name> or bundles.<name>"
            )),
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline => f.write_str("offline"),
            Self::UpdateAuto => f.write_str("update.auto"),
            Self::UpdateMaxAgeDays => f.write_str("update.max_age_days"),
            Self::Alias(name) => write!(f, "aliases.{name}"),
            Self::Bundle(name) => write!(f, "bundles.{name}"),
        }
    }
}

/// Change one setting in the text of a config file, keeping comments and layout.
/// The result is validated, so a change never produces a broken config.
pub fn set(text: &str, key: &Key, values: &[String]) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let single = || match values {
        [value] => Ok(value.as_str()),
        _ => Err(format!("{key} takes exactly one value")),
    };
    let boolean = || {
        single()?
            .parse::<bool>()
            .map_err(|_| format!("{key} must be true or false"))
    };
    match key {
        Key::Offline => {
            let value = boolean()?.into();
            put(doc.as_table_mut(), "offline", value);
        }
        Key::UpdateAuto => {
            let value = boolean()?.into();
            put(table(&mut doc, "update")?, "auto", value);
        }
        Key::UpdateMaxAgeDays => {
            let days: u32 = single()?
                .parse()
                .map_err(|_| format!("{key} must be a whole number of days"))?;
            let value = i64::from(days).into();
            put(table(&mut doc, "update")?, "max_age_days", value);
        }
        Key::Alias(name) => {
            let value = single()?.into();
            put(table(&mut doc, "aliases")?, name, value);
        }
        Key::Bundle(name) => {
            let value = Value::Array(values.iter().map(String::as_str).collect());
            put(table(&mut doc, "bundles")?, name, value);
        }
    }
    finish(text, &doc)
}

/// Like `set`, but removes the setting. `None` when it was not set.
pub fn unset(text: &str, key: &Key) -> Result<Option<String>, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let removed = match key {
        Key::Offline => doc.remove("offline").is_some(),
        Key::UpdateAuto => remove(table(&mut doc, "update")?, "auto"),
        Key::UpdateMaxAgeDays => remove(table(&mut doc, "update")?, "max_age_days"),
        Key::Alias(name) => remove(table(&mut doc, "aliases")?, name),
        Key::Bundle(name) => remove(table(&mut doc, "bundles")?, name),
    };
    if !removed {
        return Ok(None);
    }
    finish(text, &doc).map(Some)
}

fn finish(before: &str, doc: &DocumentMut) -> Result<String, String> {
    let mut after = doc.to_string();
    if before.contains("\r\n") {
        after = after.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    parse(&after)?;
    Ok(after)
}

fn table<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn TableLike, String> {
    doc.as_table_mut()
        .entry(name)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(|| format!("`{name}` is not a table"))
}

/// The keys equal to `name`, ignoring case.
fn matching(table: &dyn TableLike, name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    table
        .iter()
        .filter(|(k, _)| k.to_lowercase() == lower)
        .map(|(k, _)| k.to_string())
        .collect()
}

fn put(table: &mut dyn TableLike, name: &str, mut value: Value) {
    let existing = matching(table, name);
    match existing.first().and_then(|k| table.get_mut(k)) {
        Some(item) => {
            // Keeps a trailing comment.
            if let Some(old) = item.as_value() {
                *value.decor_mut() = old.decor().clone();
            }
            *item = Item::Value(value);
        }
        None => {
            table.insert(name, Item::Value(value));
        }
    }
}

fn remove(table: &mut dyn TableLike, name: &str) -> bool {
    let existing = matching(table, name);
    for key in &existing {
        table.remove(key);
    }
    !existing.is_empty()
}
