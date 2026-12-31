use greybel_core::Dialect;
use greybel_documents::ImportKind;

use super::super::ImportTarget;

pub fn parse_target(source: &str, dialect: Dialect) -> Option<(ImportKind, &str)> {
    ImportTarget::parse(source, source.len(), dialect).map(|target| (target.kind, target.prefix))
}
