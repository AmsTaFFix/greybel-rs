mod library_search;
mod library_writer;
mod overview;
mod search;
mod section_writer;

use std::sync::OnceLock;

use library_writer::LibraryWriter;
use section_writer::SectionWriter;

use crate::catalog::ApiCatalog;
use crate::code_highlighter::CodeHighlighter;
use crate::library::LibraryCatalog;
use crate::markdown::{LinkTable, MarkdownReader};
use crate::protocol::{Block, Overview, Render, Search, SearchResult, Section};

pub struct ApiReference {
    catalog: ApiCatalog,
    library: LibraryCatalog,
    links: LinkTable,
    highlighter: CodeHighlighter,
    overview: Overview,
    sections: OnceLock<Vec<Section>>,
}

impl ApiReference {
    /// The process-wide reference; the bundled API data and library modules never change.
    #[must_use]
    pub fn instance() -> &'static Self {
        static INSTANCE: OnceLock<ApiReference> = OnceLock::new();

        INSTANCE.get_or_init(Self::new)
    }

    fn new() -> Self {
        let catalog = ApiCatalog::new();
        let library = LibraryCatalog::new();
        let mut overview = Overview::from_catalog(&catalog);

        overview.libraries = library
            .pages(catalog.library_classes())
            .iter()
            .map(|page| page.to_entry())
            .collect();

        Self {
            links: LinkTable::from_container(catalog.container())
                .with_entries(&overview.libraries)
                .add_library(&library),
            highlighter: CodeHighlighter::new(&catalog),
            overview,
            sections: OnceLock::new(),
            library,
            catalog,
        }
    }

    #[must_use]
    pub const fn overview(&self) -> &Overview {
        &self.overview
    }

    #[must_use]
    pub fn sections(&self) -> &[Section] {
        self.sections.get_or_init(|| {
            let writer = SectionWriter::new(&self.catalog, &self.links, &self.highlighter);
            let mut sections = writer.sections();

            sections.extend(
                LibraryWriter::new(&writer, &self.highlighter)
                    .write(&self.library.pages(self.catalog.library_classes())),
            );

            sections
        })
    }

    pub fn module_sections<'a>(
        &'a self,
        module: &'a str,
    ) -> impl Iterator<Item = &'a Section> + 'a {
        self.overview
            .libraries
            .iter()
            .filter(move |entry| entry.module.as_deref() == Some(module))
            .filter_map(|entry| {
                self.sections()
                    .iter()
                    .rev()
                    .find(|section| section.name == entry.name)
            })
    }

    #[must_use]
    pub fn search(&self, search: &Search<'_>) -> SearchResult {
        let mut result = SearchResult::find(&self.catalog, search);

        result.add_library(&self.library.pages(self.catalog.library_classes()), search);

        result
    }

    #[must_use]
    pub fn render(&self, render: &Render<'_>) -> Vec<Block> {
        MarkdownReader::new(&self.links, &self.highlighter).read(&render.markdown)
    }
}
