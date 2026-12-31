use std::collections::BTreeMap;

use super::VariableSettings;

impl VariableSettings {
    #[must_use]
    pub fn resolve<'t>(
        &self,
        contents: impl IntoIterator<Item = Option<&'t str>>,
    ) -> BTreeMap<String, String> {
        let mut values = BTreeMap::new();

        for content in contents.into_iter().flatten() {
            VariableFile::new(content).insert_into(&mut values);
        }

        values.extend(self.values.clone());

        values
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VariableFile<'t> {
    text: &'t str,
}

impl<'t> VariableFile<'t> {
    #[must_use]
    pub fn new(text: &'t str) -> Self {
        Self { text }
    }

    pub fn assignments(self) -> impl Iterator<Item = (&'t str, &'t str)> {
        self.text.lines().filter_map(|line| {
            let line = line.trim();

            if line.is_empty() || line.starts_with('#') {
                return None;
            }

            let (name, value) = line.split_once('=')?;
            let name = name.trim();

            (!name.is_empty() && !value.is_empty()).then_some((name, value))
        })
    }

    pub fn insert_into(self, values: &mut BTreeMap<String, String>) {
        for (name, value) in self.assignments() {
            values.insert(name.to_owned(), value.to_owned());
        }
    }
}
