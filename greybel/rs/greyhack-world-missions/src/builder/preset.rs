use crate::config::{Modality, TemplateOption};

pub(super) struct Preset<'c> {
    pub(super) modality: Modality,
    pub(super) option: &'c TemplateOption,
}
