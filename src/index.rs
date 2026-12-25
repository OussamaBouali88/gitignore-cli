//! Parses a github/gitignore tarball in memory and resolves template names.
//! Nothing is ever extracted to disk, so archive paths cannot escape anywhere.

use std::collections::BTreeMap;
use std::io::{self, Read};

const MAX_UNPACKED: u64 = 32 * 1024 * 1024;
const SUFFIX: &str = ".gitignore";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Root,
    Global,
    Community,
}

impl Scope {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "root" => Some(Self::Root),
            "global" => Some(Self::Global),
            "community" => Some(Self::Community),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Global => "global",
            Self::Community => "community",
        }
    }
}

#[derive(Debug)]
pub struct Template {
    pub scope: Scope,
    /// Path without scope directory or suffix, e.g. `Python/JupyterNotebooks`.
    pub key: String,
    pub content: String,
}

impl Template {
    pub fn id(&self) -> String {
        format!("{}:{}", self.scope.name(), self.key)
    }

    fn base(&self) -> &str {
        self.key.rsplit('/').next().unwrap_or(&self.key)
    }
}

pub struct Store {
    /// Sorted by scope, then key.
    pub templates: Vec<Template>,
    pub commit: String,
    pub committed_at: u64,
}

pub struct Match<'a> {
    pub template: &'a Template,
    /// Other templates sharing the name, when the query named no scope.
    pub others: Vec<&'a Template>,
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Resolve a symlink target against the directory of `from`, within the archive.
fn join(from: &str, target: &str) -> Option<String> {
    if target.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

fn classify(path: &str) -> Option<(Scope, &str)> {
    let stem = path.strip_suffix(SUFFIX)?;
    if stem.is_empty() {
        return None;
    }
    if let Some(rest) = stem.strip_prefix("community/") {
        Some((Scope::Community, rest))
    } else if let Some(rest) = stem.strip_prefix("Global/") {
        (!rest.contains('/')).then_some((Scope::Global, rest))
    } else {
        (!stem.contains('/')).then_some((Scope::Root, stem))
    }
}

impl Store {
    pub fn from_tar_gz(bytes: &[u8]) -> io::Result<Self> {
        let gz = flate2::read::GzDecoder::new(bytes).take(MAX_UNPACKED);
        let mut archive = tar::Archive::new(gz);
        let mut files = BTreeMap::new();
        let mut links = BTreeMap::new();
        let (mut commit, mut committed_at) = (String::new(), 0);

        for entry in archive.entries()? {
            let mut entry = entry?;
            let kind = entry.header().entry_type();
            if kind.is_pax_global_extensions() {
                let mut text = String::new();
                entry.read_to_string(&mut text)?;
                if let Some((_, sha)) = text.split_once("comment=") {
                    commit = sha.trim().to_string();
                }
                continue;
            }
            let full = entry.path()?.to_string_lossy().into_owned();
            // Strip the `gitignore-<ref>/` top-level directory.
            let Some((_, path)) = full.split_once('/') else {
                continue;
            };
            if !path.ends_with(SUFFIX) {
                continue;
            }
            committed_at = committed_at.max(entry.header().mtime()?);
            if kind.is_symlink() {
                if let Some(target) = entry.link_name()? {
                    links.insert(path.to_string(), target.to_string_lossy().into_owned());
                }
            } else if kind.is_file() {
                let mut raw = Vec::new();
                entry.read_to_end(&mut raw)?;
                let text = String::from_utf8_lossy(&raw);
                let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
                files.insert(path.to_string(), text);
            }
        }

        for path in links.keys() {
            let mut current = path.clone();
            // Bounded, so a symlink cycle ends.
            for _ in 0..8 {
                let Some(next) = links.get(&current).and_then(|t| join(&current, t)) else {
                    break;
                };
                current = next;
            }
            if let Some(content) = files.get(&current).cloned() {
                files.insert(path.clone(), content);
            }
        }

        let mut templates: Vec<Template> = files
            .into_iter()
            .filter_map(|(path, content)| {
                let (scope, key) = classify(&path)?;
                Some(Template {
                    scope,
                    key: key.to_string(),
                    content,
                })
            })
            .collect();
        if templates.is_empty() {
            return Err(invalid("archive contains no templates"));
        }
        templates.sort_by(|a, b| (a.scope, &a.key).cmp(&(b.scope, &b.key)));
        Ok(Self {
            templates,
            commit,
            committed_at,
        })
    }

    /// `[scope:]name`. Exact case beats case-insensitive, then root, global, community.
    pub fn resolve(&self, query: &str) -> Option<Match<'_>> {
        let (scope, name) = match query.split_once(':') {
            Some((s, n)) => (Some(Scope::parse(s)?), n),
            None => (None, query),
        };
        self.lookup(scope, name)
            .or_else(|| self.lookup(scope, alias(name)?))
    }

    /// Like `resolve`, but the user's aliases come first and may shadow template
    /// names. A scoped query (`root:python`) still reaches the template when the
    /// alias names a different scope. Aliases do not chain.
    pub fn resolve_with(
        &self,
        query: &str,
        aliases: &BTreeMap<String, String>,
    ) -> Option<Match<'_>> {
        let (scope, name) = match query.split_once(':') {
            Some((s, n)) => (Some(s), n),
            None => (None, query),
        };
        match (scope, aliases.get(&name.to_lowercase())) {
            (None, Some(target)) => self.resolve(target),
            (Some(s), Some(target)) if !target.contains(':') => {
                self.resolve(&format!("{s}:{target}"))
            }
            _ => self.resolve(query),
        }
    }

    fn lookup(&self, scope: Option<Scope>, name: &str) -> Option<Match<'_>> {
        let lower = name.to_lowercase();
        let mut hits: Vec<&Template> = self
            .templates
            .iter()
            .filter(|t| scope.is_none_or(|s| s == t.scope))
            .filter(|t| t.key.to_lowercase() == lower || t.base().to_lowercase() == lower)
            .collect();
        // Stable sort keeps the scope and key order inside each group.
        hits.sort_by_key(|t| !(t.key == name || t.base() == name));
        if hits.is_empty() {
            return None;
        }
        let template = hits.remove(0);
        let others = if scope.is_none() { hits } else { Vec::new() };
        Some(Match { template, others })
    }

    /// Case-insensitive substring search over keys.
    pub fn search(&self, query: &str) -> Vec<&Template> {
        let needle = query.rsplit(':').next().unwrap_or(query).to_lowercase();
        self.templates
            .iter()
            .filter(|t| t.key.to_lowercase().contains(&needle))
            .collect()
    }
}

/// Built-in `(alias, template name)` pairs. Alias names are lower case.
pub fn builtin_aliases() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("aliases.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
}

fn alias(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    builtin_aliases()
        .find(|(a, _)| *a == lower)
        .map(|(_, target)| target)
}
