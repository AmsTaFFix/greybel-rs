use greybel_core::{Ast, ColumnSettings, NodeId, NodeKind};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Location;
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::model::{DocumentIndex, MapId, Site, SlotId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GroupMember {
    pub name: String,
    pub location: Location,
    pub link: MemberLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemberLink {
    Override,
    TypeDeclaration { name: String },
    Use { text: String, location: Location },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuiltinUse {
    pub text: String,
    pub location: Location,
    pub name: String,
    pub type_names: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotLink {
    Start,
    Override,
    /// The `type` member's slot.
    TypeDeclaration(SlotId),
    Use(Site),
}

struct CommonUse {
    site: Site,
    slots: Vec<SlotId>,
}

impl<'w> Analyzer<'w> {
    pub(crate) fn group_slots(
        self,
        analysis: &Analysis,
        members: &FxHashMap<SlotId, (MapId, &str)>,
        slots: &[SlotId],
        start: Option<Site>,
    ) -> Vec<(SlotId, SlotLink)> {
        let mut group: Vec<(SlotId, SlotLink)> =
            slots.iter().map(|&slot| (slot, SlotLink::Start)).collect();
        let model = analysis.model();
        let names: FxHashSet<&str> = slots
            .iter()
            .filter_map(|slot| members.get(slot))
            .map(|&(_, name)| name)
            .collect();

        if names.is_empty() {
            return group;
        }

        let uses = self.find_common_uses(analysis, members, &names);

        if let Some(common) = uses.iter().find(|common| Some(common.site) == start) {
            for (slot, link) in &mut group {
                if common.slots.contains(slot) {
                    *link = SlotLink::Use(common.site);
                }
            }
        }

        loop {
            let count = group.len();
            let current: Vec<SlotId> = group.iter().map(|&(slot, _)| slot).collect();

            for slot in model.override_slots(analysis.types(), &current) {
                Self::add_link(&mut group, slot, SlotLink::Override);
            }

            for link in current.iter().flat_map(|&slot| model.member_links(slot)) {
                Self::add_link(
                    &mut group,
                    link.member,
                    SlotLink::TypeDeclaration(link.declaration),
                );
            }

            for common in &uses {
                let has_group_slot = common
                    .slots
                    .iter()
                    .any(|slot| group.iter().any(|(member, _)| member == slot));

                if has_group_slot {
                    for &slot in &common.slots {
                        Self::add_link(&mut group, slot, SlotLink::Use(common.site));
                    }
                }
            }

            if group.len() == count {
                return group;
            }
        }
    }

    pub(crate) fn collect_group_members(
        self,
        analysis: &Analysis,
        members: &FxHashMap<SlotId, (MapId, &str)>,
        group: &[(SlotId, SlotLink)],
    ) -> Vec<GroupMember> {
        let model = analysis.model();
        let references = analysis.references();
        let mut definitions = Vec::new();

        for &(slot, link) in group {
            let link = match link {
                SlotLink::Start => continue,
                SlotLink::Override => MemberLink::Override,
                SlotLink::TypeDeclaration(declaration) => {
                    let name = members
                        .get(&declaration)
                        .and_then(|&(map, _)| model.custom_type_name(map));

                    MemberLink::TypeDeclaration {
                        name: name.unwrap_or_default().to_owned(),
                    }
                }
                SlotLink::Use(site) => {
                    let Some((ast, location)) = self.site_ast_location(analysis, site) else {
                        continue;
                    };

                    MemberLink::Use {
                        text: Self::member_text(ast, site.node)
                            .unwrap_or_default()
                            .to_owned(),
                        location,
                    }
                }
            };
            let Some(&(map, key)) = members.get(&slot) else {
                continue;
            };

            for &site in references.definition_sites(slot) {
                let Some((ast, location)) = self.site_ast_location(analysis, site) else {
                    continue;
                };

                if ast.span(site.node).is_empty() {
                    continue;
                }

                let name = match model.owner_name(map) {
                    Some(owner) => format!("{owner}.{key}"),
                    None => Self::member_text(ast, site.node).unwrap_or(key).to_owned(),
                };

                definitions.push(GroupMember {
                    name,
                    location,
                    link: link.clone(),
                });
            }
        }

        definitions
    }

    pub(crate) fn find_builtin_uses(
        self,
        analysis: &Analysis,
        members: &FxHashMap<SlotId, (MapId, &str)>,
        group: &[(SlotId, SlotLink)],
    ) -> Vec<BuiltinUse> {
        let db = self.workspace().db();
        let references = analysis.references();
        let names: FxHashSet<&str> = group
            .iter()
            .filter_map(|(slot, _)| members.get(slot))
            .map(|&(_, name)| name)
            .collect();
        let mut uses = Vec::new();

        if names.is_empty() {
            return uses;
        }

        for (index, file) in analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };

            for (id, node) in ast.nodes().iter() {
                let NodeKind::Member(member) = &node.kind else {
                    continue;
                };
                let Some(name) = ast
                    .text(member.identifier)
                    .filter(|name| names.contains(name))
                else {
                    continue;
                };
                let site = Site {
                    document,
                    node: member.identifier,
                };
                let type_names: Vec<String> =
                    references.builtin_types(site).map(str::to_owned).collect();

                if type_names.is_empty() {
                    continue;
                }

                let is_group_use = Self::dispatch_slots(
                    analysis,
                    document,
                    ast,
                    member.identifier,
                    references.slots(site),
                )
                .iter()
                .any(|slot| group.iter().any(|(member, _)| member == slot));

                if !is_group_use {
                    continue;
                }

                let Some((_, location)) = self.site_ast_location(analysis, site) else {
                    continue;
                };

                uses.push(BuiltinUse {
                    text: ast.slice(ast.span(id)).to_owned(),
                    location,
                    name: name.to_owned(),
                    type_names,
                });
            }
        }

        uses
    }

    fn find_common_uses(
        self,
        analysis: &Analysis,
        members: &FxHashMap<SlotId, (MapId, &str)>,
        names: &FxHashSet<&str>,
    ) -> Vec<CommonUse> {
        let db = self.workspace().db();
        let references = analysis.references();
        let mut uses = Vec::new();

        for (index, file) in analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };

            for (_, node) in ast.nodes().iter() {
                let NodeKind::Member(member) = &node.kind else {
                    continue;
                };
                let has_group_name = !ast.span(member.identifier).is_empty()
                    && ast
                        .text(member.identifier)
                        .is_some_and(|name| names.contains(name));

                if !has_group_name {
                    continue;
                }

                let site = Site {
                    document,
                    node: member.identifier,
                };
                let slots: Vec<SlotId> = Self::dispatch_slots(
                    analysis,
                    document,
                    ast,
                    member.identifier,
                    references.slots(site),
                )
                .into_iter()
                .filter(|slot| members.contains_key(slot))
                .collect();

                if slots.len() > 1 {
                    uses.push(CommonUse { site, slots });
                }
            }
        }

        uses
    }

    pub(super) fn site_ast_location(
        self,
        analysis: &Analysis,
        site: Site,
    ) -> Option<(&'w Ast, Location)> {
        let file = *analysis.documents().get(site.document as usize)?;
        let db = self.workspace().db();
        let ast: &'w Ast = file.parse(db).ast()?;
        let location = Location {
            uri: file.uri(db).clone(),
            range: ast
                .lines()
                .range(ast.span(site.node), ColumnSettings::default()),
        };

        Some((ast, location))
    }

    fn member_text(ast: &Ast, node: NodeId) -> Option<&str> {
        ast.path_at(ast.span(node).start)
            .into_iter()
            .find_map(|candidate| match ast.kind(candidate) {
                NodeKind::Member(member) if member.identifier == node => {
                    Some(ast.slice(ast.span(candidate)))
                }
                _ => None,
            })
    }

    fn add_link(group: &mut Vec<(SlotId, SlotLink)>, slot: SlotId, link: SlotLink) {
        if !group.iter().any(|&(member, _)| member == slot) {
            group.push((slot, link));
        }
    }
}
