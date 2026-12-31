use crate::{Location, Mapping};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceMap {
    pub(crate) sources: Vec<String>,
    pub(crate) mappings: Vec<Mapping>,
}

impl SourceMap {
    #[must_use]
    pub fn new(sources: Vec<String>, mut mappings: Vec<Mapping>) -> Self {
        let count = u32::try_from(sources.len()).unwrap_or(u32::MAX);

        mappings.retain(|mapping| mapping.source < count && mapping.first <= mapping.last);
        mappings.sort_by_key(|mapping| mapping.first);
        mappings.dedup_by(|next, previous| next.first <= previous.last);

        Self { sources, mappings }
    }

    #[must_use]
    pub fn from_lines<'a>(locations: impl IntoIterator<Item = Option<Location<'a>>>) -> Self {
        let mut map = Self::default();

        for (output_line, location) in (1..).zip(locations) {
            let Some(Location { source, line }) = location else {
                continue;
            };
            let source = map.insert_source(source);

            match map.mappings.last_mut() {
                Some(last) if last.continues_at(output_line, source, line) => {
                    last.last = output_line
                }
                _ => map
                    .mappings
                    .push(Mapping::from_output_line(output_line, source, line)),
            }
        }

        map
    }

    #[must_use]
    pub fn from_source(source: &str, lines: u32) -> Self {
        Self::from_lines((1..=lines).map(|line| Some(Location::new(source, line))))
    }

    #[must_use]
    pub fn map_sources(mut self, mut name: impl FnMut(&str) -> String) -> Self {
        for source in &mut self.sources {
            *source = name(source);
        }

        self
    }

    #[must_use]
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    #[must_use]
    pub fn mappings(&self) -> &[Mapping] {
        &self.mappings
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    /// Slices the inclusive output-line range and rebases it to line 1.
    ///
    /// # Panics
    ///
    /// Panics unless `1 <= first <= last`.
    #[must_use]
    pub fn slice(&self, first: u32, last: u32) -> Self {
        assert!(first >= 1 && first <= last);

        let mappings = self
            .mappings
            .iter()
            .filter_map(|mapping| {
                let mapping_first = mapping.first.max(first);
                let mapping_last = mapping.last.min(last);

                (mapping_first <= mapping_last).then(|| {
                    Mapping::new(
                        mapping_first - first + 1,
                        mapping_last - first + 1,
                        mapping.source,
                        mapping.line + mapping_first - mapping.first,
                    )
                })
            })
            .collect();

        Self::new(self.sources.clone(), mappings)
    }

    #[must_use]
    pub fn locate(&self, output_line: u32) -> Option<Location<'_>> {
        let index = self
            .mappings
            .partition_point(|mapping| mapping.last < output_line);
        let mapping = self
            .mappings
            .get(index)
            .filter(|mapping| mapping.contains(output_line))?;

        Some(Location::new(
            &self.sources[mapping.source as usize],
            mapping.translate_line(output_line),
        ))
    }

    pub(crate) fn insert_source(&mut self, source: &str) -> u32 {
        let index = self
            .sources
            .iter()
            .position(|name| name == source)
            .unwrap_or_else(|| {
                self.sources.push(source.to_owned());

                self.sources.len() - 1
            });

        u32::try_from(index).expect("fewer than 2^32 sources")
    }
}
