use std::collections::HashMap;

use meta_utils::Container;

use crate::library::LibraryCatalog;
use crate::protocol::{Entry, Link};

/// Type anchors use uppercase names (`#SHELL`); member anchors use `#SHELL_HOST_COMPUTER`.
pub(crate) struct LinkTable {
    links: HashMap<String, Link>,
    /// Links by `Type` and `Type.member` names.
    names: HashMap<String, Link>,
    /// Parent types by child type.
    parents: HashMap<String, String>,
    /// Module names by code binding.
    bindings: HashMap<String, String>,
}

impl LinkTable {
    pub(crate) fn from_container(container: &Container) -> Self {
        let mut table = Self {
            links: HashMap::new(),
            names: HashMap::new(),
            parents: HashMap::new(),
            bindings: HashMap::new(),
        };

        for signature in container.signatures() {
            let owner = signature.type_name();

            table.add_type(owner);
            for name in signature.definitions().keys() {
                table.add_member(owner, name);
            }

            if let Some(parent) = signature.extends() {
                table.parents.insert(owner.to_owned(), parent.to_owned());
            }
        }

        table
    }

    pub(crate) fn with_entries(mut self, entries: &[Entry]) -> Self {
        for entry in entries {
            self.add_type(&entry.name);
            for name in &entry.members {
                self.add_member(&entry.name, name);
            }
        }

        self
    }

    pub(crate) fn add_library(mut self, library: &LibraryCatalog) -> Self {
        for module in library.modules() {
            if let Some(binding) = &module.binding {
                self.bindings.insert(binding.clone(), module.name.clone());
            }

            for class in &module.classes {
                if let Some(parent) = &class.extends {
                    self.parents.insert(class.name.clone(), parent.clone());
                }
            }
        }

        self
    }

    pub(crate) fn resolve(&self, url: &str) -> Option<Link> {
        if let Some(anchor) = url.strip_prefix('#') {
            return Some(
                self.links
                    .get(anchor)
                    .cloned()
                    .unwrap_or_else(|| Link::Page {
                        anchor: anchor.to_owned(),
                    }),
            );
        }

        (url.starts_with("https://") || url.starts_with("http://")).then(|| Link::Web {
            url: url.to_owned(),
        })
    }

    /// Resolves type, inherited member, and module export names written in text.
    pub(crate) fn resolve_name(&self, name: &str) -> Option<Link> {
        let Some((owner, member)) = name.split_once('.') else {
            return self.names.get(name).cloned();
        };

        if let Some(module) = self.bindings.get(owner) {
            return self
                .find_type(member)
                .or_else(|| self.names.get(&format!("{module}.{member}")).cloned());
        }

        let mut owner = owner;

        loop {
            if let Some(link) = self.names.get(&format!("{owner}.{member}")) {
                return Some(link.clone());
            }

            owner = self.parents.get(owner)?.as_str();
        }
    }

    fn find_type(&self, name: &str) -> Option<Link> {
        self.names
            .get(name)
            .filter(|link| matches!(link, Link::Type { .. }))
            .cloned()
    }

    fn add_type(&mut self, name: &str) {
        let link = Link::Type {
            name: name.to_owned(),
        };

        self.links.insert(name.to_uppercase(), link.clone());
        self.names.insert(name.to_owned(), link);
    }

    fn add_member(&mut self, owner: &str, name: &str) {
        let link = Link::Member {
            owner: owner.to_owned(),
            name: name.to_owned(),
        };

        self.links.insert(
            format!("{}_{}", owner.to_uppercase(), name.to_uppercase()),
            link.clone(),
        );
        self.names.insert(format!("{owner}.{name}"), link);
    }
}
