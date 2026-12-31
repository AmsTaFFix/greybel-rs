use crate::library::LibraryPage;
use crate::protocol::{MemberPath, Search, SearchResult};

impl SearchResult {
    /// Also match module and class members through their bindings.
    pub(crate) fn add_library(&mut self, pages: &[LibraryPage<'_>], search: &Search<'_>) {
        let query = search.query.to_lowercase();

        for page in pages {
            let owner = page.name();
            let names: Vec<String> = match page {
                LibraryPage::Class { signature, .. } => {
                    let names: Vec<String> = page
                        .member_names()
                        .into_iter()
                        .filter(|name| {
                            signature.definitions().get(name).is_none_or(|definition| {
                                !definition.tags().iter().any(|tag| {
                                    search
                                        .excluded_tags
                                        .iter()
                                        .any(|excluded_tag| excluded_tag == tag)
                                })
                            })
                        })
                        .collect();

                    if names.is_empty() {
                        continue;
                    }

                    names
                }
                LibraryPage::Module(_)
                | LibraryPage::Type { .. }
                | LibraryPage::ModuleClass { .. } => page.member_names(),
            };
            let binding = match page {
                LibraryPage::Module(module) => module.binding.clone(),
                LibraryPage::ModuleClass { module, class } => module
                    .binding
                    .as_ref()
                    .map(|binding| format!("{binding}.{}", class.name)),
                LibraryPage::Type { .. } | LibraryPage::Class { .. } => None,
            };

            if owner.to_lowercase().contains(&query) {
                self.types.push(owner.to_owned());
            }

            for name in names {
                let matches =
                    |owner: &str| format!("{owner}.{name}").to_lowercase().contains(&query);

                if matches(owner) || binding.as_deref().is_some_and(matches) {
                    self.members.push(MemberPath {
                        owner: owner.to_owned(),
                        name,
                    });
                }
            }
        }
    }
}
