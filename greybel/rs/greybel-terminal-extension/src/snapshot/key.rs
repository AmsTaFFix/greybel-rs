use crate::Key;

/// Snapshot keys use the [`Key`] value for named keys such as `LeftArrow`, otherwise the UTF-16 code unit of a
/// single character. Grey Hack excludes control characters; named-key values are below the first printable character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalKey(pub u16);

impl TerminalKey {
    const FIRST_CHARACTER: u16 = 32;

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if let Ok(key) = text.parse::<Key>() {
            return u16::try_from(u32::from(key)).ok().map(Self);
        }

        let mut units = text.encode_utf16();
        let unit = units.next()?;

        (units.next().is_none() && !Self::is_control(unit)).then_some(Self(unit))
    }

    #[must_use]
    pub fn to_text(self) -> Option<String> {
        if self.0 < Self::FIRST_CHARACTER {
            return Key::try_from(u32::from(self.0))
                .ok()
                .map(|key| typedef_core::RecordKey::as_key(&key).to_owned());
        }

        if Self::is_control(self.0) {
            return None;
        }

        String::from_utf16(&[self.0]).ok()
    }

    fn is_control(unit: u16) -> bool {
        unit < Self::FIRST_CHARACTER || (0x7f..=0x9f).contains(&unit)
    }
}
