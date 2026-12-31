use std::collections::BTreeMap;

use greybel_core::SyntaxFeatures;
use typedef_core::RecordKey;

use super::SyntaxFeature;

#[derive(Debug, Clone, Copy)]
pub struct SyntaxSettings<'s> {
    switches: &'s BTreeMap<SyntaxFeature, bool>,
}

impl<'s> SyntaxSettings<'s> {
    #[must_use]
    pub fn new(switches: &'s BTreeMap<SyntaxFeature, bool>) -> Self {
        Self { switches }
    }

    pub fn inactive_features(&self) -> impl Iterator<Item = &'s str> {
        self.switches
            .iter()
            .filter(|&(_, &on)| !on)
            .map(|(feature, _)| feature.as_key())
    }

    #[must_use]
    pub fn inactive_feature_names(&self) -> Option<Vec<String>> {
        let names: Vec<String> = self.inactive_features().map(str::to_owned).collect();

        (!names.is_empty()).then_some(names)
    }

    #[must_use]
    pub fn features(&self) -> SyntaxFeatures {
        SyntaxFeatures::without_names(self.inactive_features())
    }
}
