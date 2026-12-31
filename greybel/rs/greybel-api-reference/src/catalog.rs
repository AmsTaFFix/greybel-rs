use greybel_core::Dialect;
use meta_utils::{BaseType, Container, DEFAULT_LANGUAGE, Signature};

pub(crate) struct ApiCatalog {
    container: &'static Container,
    reference_types: Vec<&'static Signature>,
    library_classes: Vec<&'static Signature>,
}

impl ApiCatalog {
    pub(crate) const DIALECT: Dialect = Dialect::GreyScript;
    /// Tags the members of the classes that Greybel's interpreter adds to the game's, such as `admin`.
    const GREYBEL_TAG: &str = "greybel";

    pub(crate) fn new() -> Self {
        let container = greyscript_meta::container();
        let mut types: Vec<&Signature> = container
            .signatures()
            .filter(|signature| {
                signature.type_name() != BaseType::Any.as_str()
                    && !signature.is_hidden()
                    && (!signature.definitions().is_empty()
                        || signature
                            .descriptions(DEFAULT_LANGUAGE)
                            .and_then(|table| table.type_description())
                            .is_some())
            })
            .collect();

        types.sort_by_key(|signature| signature.type_name().to_lowercase());

        let (library_classes, reference_types) = types
            .into_iter()
            .partition(|signature| Self::is_library_class(signature));

        Self {
            container,
            reference_types,
            library_classes,
        }
    }

    pub(crate) const fn container(&self) -> &'static Container {
        self.container
    }

    pub(crate) fn reference_types(&self) -> &[&'static Signature] {
        &self.reference_types
    }

    pub(crate) fn library_classes(&self) -> &[&'static Signature] {
        &self.library_classes
    }

    fn is_library_class(signature: &Signature) -> bool {
        !signature.definitions().is_empty()
            && signature
                .definitions()
                .values()
                .all(|definition| definition.has_tag(Self::GREYBEL_TAG))
    }
}
