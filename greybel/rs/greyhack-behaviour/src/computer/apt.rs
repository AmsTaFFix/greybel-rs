use serde::Deserialize;

pub const DEFAULT_REPOSITORY: &str = "hackshop.org";
pub const DEFAULT_REPOSITORY_PORT: u16 = 1542;
pub const APT_SOURCES_PATH: &str = "/etc/apt/sources.txt";
pub const APT_FOLDER: &str = "/etc/apt";
pub const APT_CACHE_NAME: &str = "aptcache.bin";
pub const OFFICIAL_SERVER: &str = "official_server";
pub const OFFICIAL_OMISSIONS: &[&str] = &["metaxploit.so", "crypto.so", "librshell.so"];
pub const APT_CACHE_PATH: &str = "/etc/apt/aptcache.bin";
pub const APT_PACKAGE_SIZE: u64 = 360_448;
pub const APT_LIBRARY_FOLDER: &str = crate::LIBRARY_FOLDER;
pub const APT_BINARY_FOLDER: &str = "/usr/bin";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AptSource {
    pub address: String,
    pub port: u16,
}

/// Plain lines are the format of older sandbox worlds.
#[must_use]
pub fn parse_apt_sources(content: &str) -> Vec<AptSource> {
    if content.trim_start().starts_with('{') {
        return parse_source_list(content);
    }

    content
        .lines()
        .filter(|line| !line.is_empty())
        .map(|address| AptSource {
            address: address.to_owned(),
            port: DEFAULT_REPOSITORY_PORT,
        })
        .collect()
}

#[must_use]
pub fn format_apt_sources(repositories: &[AptSource], official: bool) -> String {
    let entries = repositories
        .iter()
        .map(|source| {
            format!(
                "    {}: {}",
                serde_json::to_string(&source.address).expect("a repository address"),
                source.port
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");

    // Must match `JsonConvert.SerializeObject` with `Formatting.Indented`: declaration-order fields, `{}` when empty.
    let sources = if entries.is_empty() {
        String::from("{}")
    } else {
        format!("{{\n{entries}\n  }}")
    };

    format!("{{\n  \"official_server\": {official},\n  \"sourceList\": {sources}\n}}")
}

#[must_use]
pub fn parse_apt_official(content: &str) -> bool {
    #[derive(Deserialize)]
    struct Config {
        official_server: bool,
    }

    serde_json::from_str::<Config>(content).is_ok_and(|config| config.official_server)
}

/// Preserves file order; `serde_json`'s default map sorts keys.
fn parse_source_list(content: &str) -> Vec<AptSource> {
    let mut sources = Vec::new();
    let Some(open) = content
        .find("\"sourceList\"")
        .and_then(|key| content[key..].find('{').map(|open| key + open))
    else {
        return sources;
    };
    let mut remainder = &content[open + 1..];

    loop {
        remainder = remainder.trim_start();

        if remainder.starts_with('}') {
            break;
        }

        let Some((address, length)) = parse_json_string_prefix(remainder) else {
            break;
        };

        remainder = remainder[length..].trim_start();

        let Some(after_colon) = remainder.strip_prefix(':') else {
            break;
        };

        remainder = after_colon.trim_start();

        let digits = remainder
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(remainder.len());
        let Ok(port) = remainder[..digits].parse::<u16>() else {
            break;
        };

        sources.push(AptSource { address, port });
        remainder = remainder[digits..].trim_start();
        if let Some(after_comma) = remainder.strip_prefix(',') {
            remainder = after_comma;
        }
    }

    sources
}

fn parse_json_string_prefix(input: &str) -> Option<(String, usize)> {
    if !input.starts_with('"') {
        return None;
    }

    let mut escape = false;

    for (offset, character) in input.char_indices().skip(1) {
        if escape {
            escape = false;
            continue;
        }

        match character {
            '\\' => escape = true,
            '"' => {
                let length = offset + 1;

                return serde_json::from_str(&input[..length])
                    .ok()
                    .map(|value| (value, length));
            }
            _ => {}
        }
    }

    None
}

#[must_use]
pub const fn default_apt_install_folder(is_library: bool) -> &'static str {
    if is_library {
        APT_LIBRARY_FOLDER
    } else {
        APT_BINARY_FOLDER
    }
}
