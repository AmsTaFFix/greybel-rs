use std::borrow::Cow;

pub const SEPARATOR: char = '/';
pub const ROOT: &str = "/";
pub const MAX_PATH: usize = 1024;
pub const MAX_BASE_PATH: usize = 64;
const MAX_FOLDERS: usize = 16;

#[must_use]
pub fn normalize(path: &str) -> Cow<'_, str> {
    if path == ROOT || (path.starts_with('/') && !path.ends_with('/') && !path[1..].contains("//"))
    {
        return Cow::Borrowed(path);
    }

    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();

    if segments.is_empty() {
        Cow::Borrowed(ROOT)
    } else {
        Cow::Owned(format!("/{}", segments.join("/")))
    }
}

#[must_use]
pub fn split(path: &str) -> Option<Vec<&str>> {
    if path.is_empty() {
        return None;
    }

    if !path.contains(SEPARATOR) {
        return Some(vec![path]);
    }

    if path == ROOT {
        return Some(vec![ROOT]);
    }

    let path = path.strip_prefix(SEPARATOR).unwrap_or(path);
    let path = path.strip_suffix(SEPARATOR).unwrap_or(path);

    Some(path.split(SEPARATOR).collect())
}

#[must_use]
pub fn collect_steps(path: &str) -> Vec<(&str, String)> {
    let mut full = String::new();

    split(path)
        .into_iter()
        .flatten()
        .map(|segment| {
            full.push(SEPARATOR);
            full.push_str(segment);

            (segment, full.clone())
        })
        .collect()
}

#[must_use]
pub fn file_name(path: &str) -> &str {
    split(path)
        .and_then(|segments| segments.last().copied())
        .unwrap_or("")
}

#[must_use]
pub fn parent(path: &str) -> &str {
    let name = file_name(path);

    if name == path {
        return path;
    }

    let end = path.len().saturating_sub(name.len() + 1);

    match &path[..end] {
        "" => ROOT,
        parent => parent,
    }
}

#[must_use]
pub fn has_too_many_folders(path: &str) -> bool {
    path.matches(SEPARATOR).count() > MAX_FOLDERS
}

#[must_use]
pub fn join(parent: &str, name: &str) -> String {
    format!("{parent}/{name}").replace("//", "/")
}

#[must_use]
pub fn resolve(path: &str, current: &str) -> String {
    if path.starts_with(SEPARATOR) {
        path.to_owned()
    } else {
        join(current, path)
    }
}

#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

#[must_use]
pub fn is_valid(path: &str) -> bool {
    !path.is_empty()
        && !path.contains("//")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '/'))
}

#[must_use]
pub fn is_alphanumeric(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric())
}

#[must_use]
pub fn binary_name(name: &str) -> Option<&str> {
    match name.rfind('.') {
        Some(dot) if dot > 0 => Some(&name[..dot]),
        _ => None,
    }
}

#[must_use]
pub fn home(user: &str) -> String {
    if user == crate::ROOT_USER {
        "/root".to_owned()
    } else {
        format!("/home/{user}")
    }
}

#[must_use]
pub fn resolve_absolute(path: &str, current: &str, user: &str) -> String {
    let home = home(user);
    let mut text = if path == "~" {
        home
    } else if let Some(remainder) = path.strip_prefix("~/") {
        format!("{home}/{remainder}")
    } else {
        path.to_owned()
    };

    if text == "." || text == "./" {
        return current.to_owned();
    }

    if let Some(remainder) = text.strip_prefix("./") {
        text = format!("{current}/{remainder}");
    }

    if !text.starts_with(SEPARATOR) {
        text = format!("{current}/{text}");
    }

    text = format!("{text}/").replace("//", "/");
    if text.contains("../") {
        text = resolve_parents(&text);
    }

    if text == ROOT {
        text
    } else {
        text.trim_end_matches(SEPARATOR).to_owned()
    }
}

fn resolve_parents(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();

    for segment in path.split(SEPARATOR).filter(|segment| !segment.is_empty()) {
        match segment {
            ".." => {
                segments.pop();
            }
            "." => {}
            segment => segments.push(segment),
        }
    }

    format!("/{}", segments.join("/"))
}
