//! Managed sections in an ignore file, written atomically.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct Section {
    pub id: String,
    pub body: String,
}

fn start(id: &str) -> String {
    format!("# >>> gi: {id} >>>")
}

fn end(id: &str) -> String {
    format!("# <<< gi: {id} <<<")
}

pub fn render(section: &Section) -> String {
    let body = section.body.trim_end_matches('\n');
    format!("{}\n{body}\n{}\n", start(&section.id), end(&section.id))
}

/// Replace sections that already exist in place and append the rest, in order.
/// Everything outside the markers is left byte for byte.
pub fn merge(existing: &str, sections: &[Section]) -> Result<String, String> {
    let eol = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = existing.to_string();
    for section in sections {
        let block = render(section).replace('\n', eol);
        match find(&out, &section.id)? {
            Some((from, to)) => out.replace_range(from..to, &block),
            None => {
                if !out.is_empty() {
                    if !out.ends_with('\n') {
                        out.push_str(eol);
                    }
                    if !out.ends_with(&format!("{eol}{eol}")) {
                        out.push_str(eol);
                    }
                }
                out.push_str(&block);
            }
        }
    }
    Ok(out)
}

/// Byte range of a section, including both marker lines.
fn find(text: &str, id: &str) -> Result<Option<(usize, usize)>, String> {
    let (start, end) = (start(id), end(id));
    let mut offset = 0;
    let mut from = None;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\r', '\n']);
        if bare == start {
            if from.is_some() {
                return Err(format!("section {id} is opened twice"));
            }
            from = Some(offset);
        } else if bare == end {
            if let Some(from) = from {
                return Ok(Some((from, offset + line.len())));
            }
            return Err(format!("section {id} has an end marker but no start"));
        }
        offset += line.len();
    }
    match from {
        Some(_) => Err(format!(
            "section {id} has no end marker; fix the file first"
        )),
        None => Ok(None),
    }
}

/// Follow symlinks, including dangling ones, so the link itself survives.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..16 {
        match fs::read_link(&current) {
            Ok(target) => {
                current = current.parent().unwrap_or(Path::new("")).join(target);
            }
            Err(_) => return Ok(current),
        }
    }
    Err(io::Error::other("too many levels of symbolic links"))
}

/// Write to a sibling file, then rename over the target.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let target = real_path(path)?;
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".gi-tmp-{}", std::process::id()));
    let tmp = target.with_file_name(name);
    let result = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(contents)?;
        if let Ok(meta) = fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
