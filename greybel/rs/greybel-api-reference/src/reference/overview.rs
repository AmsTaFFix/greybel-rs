use indexmap::IndexSet;

use crate::catalog::ApiCatalog;
use crate::protocol::{Entry, Overview};

impl Overview {
    pub(crate) fn from_catalog(catalog: &ApiCatalog) -> Self {
        Self {
            tags: catalog
                .reference_types()
                .iter()
                .flat_map(|signature| signature.public_definitions())
                .flat_map(|(_, definition)| definition.tags().iter().cloned())
                .collect::<IndexSet<String>>()
                .into_iter()
                .collect(),
            contents: catalog
                .reference_types()
                .iter()
                .map(|signature| {
                    let mut members: Vec<String> = signature
                        .public_definitions()
                        .map(|(name, _)| name.clone())
                        .collect();

                    members.sort();

                    Entry {
                        name: signature.type_name().to_owned(),
                        members,
                        module: None,
                    }
                })
                .collect(),
            libraries: Vec::new(),
        }
    }
}
