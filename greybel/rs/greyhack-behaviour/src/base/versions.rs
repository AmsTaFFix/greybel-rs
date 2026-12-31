use std::cmp::Ordering;

pub const FIRST_VERSION: &str = "1.0.0";

#[must_use]
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |version: &str| {
        version
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>()
    };

    parts(a).cmp(&parts(b))
}

/// `int.TryParse` accepts surrounding white space and a sign.
#[must_use]
pub fn is_valid_version(version: &str) -> bool {
    const WHITE: [char; 6] = ['\t', '\n', '\u{b}', '\u{c}', '\r', ' '];

    let parts: Vec<&str> = version.split('.').collect();

    parts.len() == 3
        && parts.iter().all(|part| {
            part.trim_start_matches(WHITE)
                .trim_end_matches(|c| WHITE.contains(&c) || c == '\0')
                .parse::<i32>()
                .is_ok()
        })
}
