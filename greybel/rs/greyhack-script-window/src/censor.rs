use mono_number::NumberStyles;
use mono_regex::{NativeRegexEngine, RegexEngine, RegexOptions};
use serde::{Deserialize, Serialize};

/// The streaming modes (`OS.StreamingMode`) whose `StringExtensions.CensorAddress` the window applies to label, button
/// and checkbox texts and to list and dropdown items; never to values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Censor {
    pub ip: bool,
    pub url: bool,
    pub email: bool,
    pub bank: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CensorMode {
    Ip,
    Url,
    Email,
    Bank,
}

impl Censor {
    const ADDRESS: &str = r"(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})";
    const ADDRESS_MARK: (&str, &str) = (
        r"(\d)(\d{0,2}\.\d{1,3}\.\d{1,3}\.\d{0,2})(\d)",
        "$1<mark=#534D4aFf>$2</mark>$3",
    );
    const BANK_MARK: (&str, &str) = (
        r"(?<=\W|^)([a-zA-Z0-9]{7,8}-)([a-zA-Z]+)(\.(?:co|inf|ne|or))",
        "$1<mark=#33683AFf>$2</mark>$3",
    );
    const EMAIL_MARK: (&str, &str) = (
        r"([a-zA-Z0-9])([a-zA-Z0-9]*)(@)([a-zA-Z]+)(\.(?:co|inf|ne|or))",
        "$1<mark=#2310AaFf>$2</mark>$3<mark=#2310AaFf>$4</mark>$5",
    );
    const URL_MARK: (&str, &str) = (
        r"(ww\.)([a-zA-Z]+)(\.(?:co|inf|ne|or))",
        "$1<mark=#431D4aFf>$2</mark>$3",
    );

    #[must_use]
    pub fn from_modes(modes: impl IntoIterator<Item = CensorMode>) -> Self {
        modes
            .into_iter()
            .fold(Self::default(), |censor, mode| match mode {
                CensorMode::Ip => Self { ip: true, ..censor },
                CensorMode::Url => Self {
                    url: true,
                    ..censor
                },
                CensorMode::Email => Self {
                    email: true,
                    ..censor
                },
                CensorMode::Bank => Self {
                    bank: true,
                    ..censor
                },
            })
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        !(self.ip || self.url || self.email || self.bank)
    }

    /// `CensorAddress`: every public address match is replaced with `string.Replace`, so every occurrence of it in the
    /// text as it is by then, then the URL, email and bank patterns with `Regex.Replace`.
    #[must_use]
    pub fn apply(&self, text: &str) -> String {
        let engine = NativeRegexEngine::default();
        let replace = |text: &str, (pattern, replacement): (&str, &str)| {
            engine
                .replace(text, pattern, replacement, RegexOptions::empty())
                .unwrap_or_else(|_| text.to_owned())
        };
        let mut text = text.to_owned();

        if self.ip {
            let matches = engine
                .matches(&text, Self::ADDRESS, RegexOptions::empty())
                .unwrap_or_default();

            for address in matches {
                if !Self::is_lan_address(&address.value) {
                    text =
                        text.replace(&address.value, &replace(&address.value, Self::ADDRESS_MARK));
                }
            }
        }

        if self.url {
            text = replace(&text, Self::URL_MARK);
        }

        if self.email {
            text = replace(&text, Self::EMAIL_MARK);
        }

        if self.bank {
            text = replace(&text, Self::BANK_MARK);
        }

        text
    }

    /// `IP.IsLanIp`, with `IP.IsValidIP`'s check of four canonical numbers from 0 to 255.
    fn is_lan_address(address: &str) -> bool {
        let parts: Vec<&str> = address.split('.').collect();
        let numbers: Vec<i32> = parts
            .iter()
            .filter_map(|part| {
                mono_number::parse_i32(part, NumberStyles::INTEGER)
                    .filter(|number| (0..=255).contains(number))
                    .filter(|number| number.to_string().len() == part.encode_utf16().count())
            })
            .collect();

        if address == "0.0.0.0" || parts.len() != 4 || numbers.len() != 4 {
            return false;
        }

        matches!(numbers[..], [10, ..] | [172, 16..=31, ..] | [192, 168, ..])
    }
}
