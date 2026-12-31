use crate::{Mapping, SourceMap};

impl SourceMap {
    /// Requires `lines >= 1`.
    pub fn splice(&mut self, output_line: u32, other: &Self, lines: u32) {
        let offset = lines.saturating_sub(1);
        let mut mappings = Vec::with_capacity(self.mappings.len() + other.mappings.len() + 1);

        for mapping in &self.mappings {
            mappings.extend(mapping.slice_before(output_line));
            mappings.extend(
                mapping
                    .slice_after(output_line)
                    .map(|after| after.shift_down(offset)),
            );
        }

        for mapping in other
            .mappings
            .iter()
            .filter_map(|mapping| mapping.slice_before(lines + 1))
        {
            let source = self.insert_source(&other.sources[mapping.source as usize]);

            mappings.push(Mapping {
                source,
                ..mapping.shift_down(output_line - 1)
            });
        }

        mappings.sort_by_key(|mapping| mapping.first);
        self.mappings = mappings;
    }
}
