use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillFrontmatter {
    pub name: String,
    pub description: String,
    pub metadata: BTreeMap<String, String>,
}

impl SkillFrontmatter {
    pub const GENERATOR: (&str, &str) = ("generator", "greybel");

    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut frontmatter = Self::default();
        let mut lines = text.lines();

        if lines.next().map(str::trim_end) != Some("---") {
            return frontmatter;
        }

        let mut is_in_metadata = false;

        for line in lines.take_while(|line| line.trim_end() != "---") {
            if let Some(entry) = line.strip_prefix("  ") {
                if is_in_metadata && let Some((key, value)) = entry.split_once(": ") {
                    frontmatter
                        .metadata
                        .insert(key.to_owned(), Self::unquote(value).to_owned());
                }

                continue;
            }

            is_in_metadata = line.trim_end() == "metadata:";

            match line.split_once(": ") {
                Some(("name", value)) => Self::unquote(value).clone_into(&mut frontmatter.name),
                Some(("description", value)) => {
                    Self::unquote(value).clone_into(&mut frontmatter.description);
                }
                _ => {}
            }
        }

        frontmatter
    }

    #[must_use]
    pub fn is_generated(&self) -> bool {
        let (key, value) = Self::GENERATOR;

        self.metadata
            .get(key)
            .is_some_and(|generator| generator == value)
    }

    fn unquote(value: &str) -> &str {
        let value = value.trim();

        value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or(value)
    }
}
