use rustc_hash::FxHashSet;

use crate::layer::{LayeredMap, LayeredVec};
use crate::model::{Site, SlotId, SlotList};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReferenceTable {
    node_entries: LayeredVec<Vec<u32>>,
    site_slots: LayeredVec<(Site, SlotList)>,
    definition_sites: LayeredVec<Vec<Site>>,
    defined_slots: Vec<SlotId>,
    builtin_sites: LayeredMap<Site, Vec<&'static str>>,
}

impl ReferenceTable {
    /// Makes later copies of the table cheap. Only a table without these copies can be cleared.
    pub(crate) fn share(&mut self) {
        self.node_entries.share();
        self.site_slots.share();
        self.definition_sites.share();
        self.builtin_sites.share();
        self.defined_slots.clear();
    }

    pub(crate) fn new(node_counts: impl IntoIterator<Item = usize>) -> Self {
        Self {
            node_entries: node_counts
                .into_iter()
                .map(|node_entries| vec![0; node_entries])
                .collect(),
            site_slots: LayeredVec::default(),
            definition_sites: LayeredVec::default(),
            defined_slots: Vec::new(),
            builtin_sites: LayeredMap::default(),
        }
    }

    pub(crate) fn add_document(&mut self, node_count: usize) {
        self.node_entries.push(vec![0; node_count]);
    }

    pub(crate) fn clear(&mut self) {
        for (site, _) in self.site_slots.iter() {
            self.node_entries[site.document as usize][site.node.index()] = 0;
        }

        for slot in self.defined_slots.drain(..) {
            self.definition_sites[slot.index()].clear();
        }

        self.site_slots.clear();

        self.builtin_sites.clear();
    }

    pub(crate) fn add_reference(&mut self, site: Site, slots: &[SlotId]) {
        if slots.is_empty() {
            return;
        }

        let (document, node) = (site.document as usize, site.node.index());
        let entry = self.node_entries[document]
            .get(node)
            .copied()
            .unwrap_or_default();

        if entry != 0 {
            let entry = entry as usize - 1;

            // Copies the list only if it changes.
            if !slots
                .iter()
                .all(|slot| self.site_slots[entry].1.contains(slot))
            {
                self.site_slots[entry].1.extend(slots);
            }

            return;
        }

        let mut list = SlotList::Empty;

        list.extend(slots);
        self.site_slots.push((site, list));

        let node_entries = &mut self.node_entries[document];

        if node_entries.len() <= node {
            node_entries.resize(node + 1, 0);
        }

        node_entries[node] =
            u32::try_from(self.site_slots.len()).expect("fewer than 2^32 references");
    }

    pub(crate) fn add_builtin(&mut self, site: Site, type_name: &'static str) {
        let type_names = self.builtin_sites.get_or_default(site);

        if !type_names.contains(&type_name) {
            type_names.push(type_name);
        }
    }

    pub(crate) fn add_definition(&mut self, site: Site, slots: &[SlotId]) {
        self.add_reference(site, slots);
        for &slot in slots {
            while self.definition_sites.len() <= slot.index() {
                self.definition_sites.push(Vec::new());
            }

            let definition_sites = &self.definition_sites[slot.index()];

            if definition_sites.is_empty() {
                self.defined_slots.push(slot);
            }

            if !definition_sites.contains(&site) {
                self.definition_sites[slot.index()].push(site);
            }
        }
    }

    pub(crate) fn append(&mut self, other: &Self) {
        for (site, slots) in other.entries() {
            self.add_reference(site, slots);
        }

        for &slot in &other.defined_slots {
            for &site in other.definition_sites(slot) {
                self.add_definition(site, &[slot]);
            }
        }

        for (&site, type_names) in other.builtin_sites.iter() {
            for &type_name in type_names {
                self.add_builtin(site, type_name);
            }
        }
    }

    pub fn builtin_types(&self, site: Site) -> impl Iterator<Item = &'static str> + '_ {
        self.builtin_sites.get(&site).into_iter().flatten().copied()
    }

    #[must_use]
    pub fn slots(&self, site: Site) -> &[SlotId] {
        self.node_entries
            .get(site.document as usize)
            .and_then(|node_entries| node_entries.get(site.node.index()))
            .filter(|&&entry| entry != 0)
            .map_or(&[], |&entry| &self.site_slots[entry as usize - 1].1)
    }

    #[must_use]
    pub fn definition_sites(&self, slot: SlotId) -> &[Site] {
        self.definition_sites
            .get(slot.index())
            .map_or(&[], Vec::as_slice)
    }

    pub fn find_reference_sites<'s>(
        &'s self,
        slots: &[SlotId],
    ) -> impl Iterator<Item = Site> + use<'s> {
        let slots: FxHashSet<SlotId> = slots.iter().copied().collect();

        self.entries()
            .filter(move |(_, site_slots)| site_slots.iter().any(|slot| slots.contains(slot)))
            .map(|(site, _)| site)
    }

    pub(crate) fn read_slots(&self) -> FxHashSet<SlotId> {
        let mut read_slots = FxHashSet::default();

        for (site, slots) in self.entries() {
            for &slot in slots {
                if !self.definition_sites(slot).contains(&site) {
                    read_slots.insert(slot);
                }
            }
        }

        read_slots
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = (Site, &[SlotId])> {
        self.site_slots
            .iter()
            .map(|(site, slots)| (*site, &**slots))
    }
}
