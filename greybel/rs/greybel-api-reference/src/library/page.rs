use greybel_type_analyzer::{TypeDefinition, TypeDefinitionBody};
use meta_utils::Signature;

use super::{LibraryCatalog, LibraryClass, LibraryModule};
use crate::protocol::{Entry, TypePart};

pub(crate) enum LibraryPage<'a> {
    Module(&'a LibraryModule),
    Type {
        module: &'a LibraryModule,
        definition: &'a TypeDefinition,
    },
    ModuleClass {
        module: &'a LibraryModule,
        class: &'a LibraryClass,
    },
    Class {
        module: Option<&'a LibraryModule>,
        signature: &'static Signature,
    },
}

impl LibraryCatalog {
    /// The tab's sections. Greybel's classes, such as `admin`, follow the first module that exports one of them, so
    /// `greybel:admin` lists `admin`, `adminNetwork` and `adminComputer`; without such a module they come last.
    pub(crate) fn pages<'a>(&'a self, classes: &[&'static Signature]) -> Vec<LibraryPage<'a>> {
        let class_module = self.modules().iter().find(|module| {
            module.exports.iter().any(|text| {
                text.parts.iter().any(|part| {
                    matches!(part, TypePart::Name { name } if classes.iter().any(|class| class.type_name() == name))
                })
            })
        });
        let class_pages = || {
            classes.iter().map(move |&signature| LibraryPage::Class {
                module: class_module,
                signature,
            })
        };
        let mut pages = Vec::new();

        for module in self.modules() {
            pages.push(LibraryPage::Module(module));
            pages.extend(
                module
                    .classes
                    .iter()
                    .map(|class| LibraryPage::ModuleClass { module, class }),
            );
            pages.extend(
                module
                    .types
                    .iter()
                    .map(|definition| LibraryPage::Type { module, definition }),
            );

            if class_module.is_some_and(|class_module| std::ptr::eq(class_module, module)) {
                pages.extend(class_pages());
            }
        }

        if class_module.is_none() {
            pages.extend(class_pages());
        }

        pages
    }
}

impl LibraryPage<'_> {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Module(module) => &module.name,
            Self::Type { definition, .. } => &definition.name,
            Self::ModuleClass { class, .. } => &class.name,
            Self::Class { signature, .. } => signature.type_name(),
        }
    }

    pub(crate) fn module(&self) -> Option<&LibraryModule> {
        match self {
            Self::Module(_) => None,
            Self::Type { module, .. } | Self::ModuleClass { module, .. } => Some(module),
            Self::Class { module, .. } => *module,
        }
    }

    pub(crate) fn member_names(&self) -> Vec<String> {
        let mut names: Vec<String> = match self {
            Self::Module(module) => module
                .functions
                .iter()
                .map(|function| function.name.clone())
                .chain(module.values.iter().map(|value| value.name.clone()))
                .collect(),
            Self::ModuleClass { class, .. } => class
                .fields
                .iter()
                .map(|field| field.name.clone())
                .chain(class.methods.iter().map(|method| method.name.clone()))
                .collect(),
            Self::Type { definition, .. } => match &definition.body {
                TypeDefinitionBody::Alias(_) => Vec::new(),
                TypeDefinitionBody::Members(doc) => doc
                    .properties
                    .iter()
                    .map(|property| property.path.join("."))
                    .chain(doc.functions.iter().map(|function| function.name.clone()))
                    .collect(),
            },
            Self::Class { signature, .. } => signature.definitions().keys().cloned().collect(),
        };

        names.sort();

        names
    }

    pub(crate) fn to_entry(&self) -> Entry {
        Entry {
            name: self.name().to_owned(),
            members: self.member_names(),
            module: self.module().map(|module| module.name.clone()),
        }
    }
}
