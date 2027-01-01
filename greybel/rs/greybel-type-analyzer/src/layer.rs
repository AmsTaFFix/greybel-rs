use std::borrow::Borrow;
use std::hash::Hash;
use std::ops::{Index, IndexMut};
use std::sync::Arc;

use rustc_hash::FxHashMap;

/// A list whose copies share the items that `share` froze, and keep their own changes and additions.
#[derive(Debug, Clone)]
pub(crate) struct LayeredVec<T> {
    shared: Option<Arc<Vec<T>>>,
    /// Zero in a list that never shared, whose items are then a step away.
    shared_len: usize,
    changes: FxHashMap<usize, T>,
    additions: Vec<T>,
}

impl<T> Default for LayeredVec<T> {
    fn default() -> Self {
        Self {
            shared: None,
            shared_len: 0,
            changes: FxHashMap::default(),
            additions: Vec::new(),
        }
    }
}

impl<T> LayeredVec<T> {
    pub(crate) fn len(&self) -> usize {
        self.shared_len + self.additions.len()
    }

    pub(crate) fn push(&mut self, item: T) {
        self.additions.push(item);
    }

    pub(crate) fn clear(&mut self) {
        self.shared = None;
        self.shared_len = 0;
        self.changes.clear();
        self.additions.clear();
    }

    #[inline]
    pub(crate) fn get(&self, index: usize) -> Option<&T> {
        match index.checked_sub(self.shared_len) {
            Some(index) => self.additions.get(index),
            None => self.get_shared(index),
        }
    }

    // Not inlined, so that a list that never shared stays about as fast as a plain one.
    #[inline(never)]
    fn get_shared(&self, index: usize) -> Option<&T> {
        let item = self.shared.as_ref()?.get(index)?;

        if self.changes.is_empty() {
            return Some(item);
        }

        Some(self.changes.get(&index).unwrap_or(item))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        let shared = self.shared.iter().flat_map(|shared| shared.iter());

        shared
            .enumerate()
            .map(|(index, item)| self.changes.get(&index).unwrap_or(item))
            .chain(&self.additions)
    }
}

impl<T: Clone> LayeredVec<T> {
    #[inline(never)]
    fn change_shared(&mut self, index: usize) -> &mut T {
        let shared = self.shared.as_ref().expect("the list has shared items");

        self.changes
            .entry(index)
            .or_insert_with(|| shared[index].clone())
    }

    /// Makes later copies of the list cheap.
    pub(crate) fn share(&mut self) {
        if self.changes.is_empty() && self.additions.is_empty() {
            return;
        }

        let mut items = match self.shared.take().map(Arc::try_unwrap) {
            Some(Ok(items)) => items,
            Some(Err(items)) => (*items).clone(),
            None => Vec::new(),
        };

        for (index, item) in self.changes.drain() {
            items[index] = item;
        }

        items.append(&mut self.additions);
        items.shrink_to_fit();
        self.shared_len = items.len();
        self.shared = Some(Arc::new(items));
    }
}

impl<T> Index<usize> for LayeredVec<T> {
    type Output = T;

    #[inline]
    fn index(&self, index: usize) -> &T {
        self.get(index).expect("an index of the list")
    }
}

impl<T: Clone> IndexMut<usize> for LayeredVec<T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut T {
        match index.checked_sub(self.shared_len) {
            Some(index) => &mut self.additions[index],
            None => self.change_shared(index),
        }
    }
}

impl<T> FromIterator<T> for LayeredVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self {
            additions: items.into_iter().collect(),
            ..Self::default()
        }
    }
}

impl<T: PartialEq> PartialEq for LayeredVec<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for LayeredVec<T> {}

/// A map whose copies share the entries that `share` froze, and keep their own changes and additions.
#[derive(Debug, Clone)]
pub(crate) struct LayeredMap<K, V> {
    shared: Option<Arc<FxHashMap<K, V>>>,
    own: FxHashMap<K, V>,
}

impl<K, V> Default for LayeredMap<K, V> {
    fn default() -> Self {
        Self {
            shared: None,
            own: FxHashMap::default(),
        }
    }
}

impl<K: Eq + Hash, V> LayeredMap<K, V> {
    pub(crate) fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        match &self.shared {
            None => self.own.get(key),
            Some(shared) => self.own.get(key).or_else(|| shared.get(key)),
        }
    }

    pub(crate) fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.own.insert(key, value);
    }

    pub(crate) fn clear(&mut self) {
        self.shared = None;
        self.own.clear();
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        let shared = self.shared.iter().flat_map(|shared| shared.iter());

        shared
            .filter(|(key, _)| !self.own.contains_key(key))
            .chain(&self.own)
    }
}

impl<K: Clone + Eq + Hash, V: Clone> LayeredMap<K, V> {
    /// Makes later copies of the map cheap.
    pub(crate) fn share(&mut self) {
        if self.own.is_empty() {
            return;
        }

        let mut entries = match self.shared.take().map(Arc::try_unwrap) {
            Some(Ok(entries)) => entries,
            Some(Err(entries)) => (*entries).clone(),
            None => FxHashMap::default(),
        };

        entries.extend(self.own.drain());
        self.shared = Some(Arc::new(entries));
    }

    pub(crate) fn get_or_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        let shared = self.shared.as_ref();

        self.own.entry(key).or_insert_with_key(|key| {
            shared
                .and_then(|shared| shared.get(key))
                .cloned()
                .unwrap_or_default()
        })
    }
}

impl<K: Eq + Hash, V: PartialEq> PartialEq for LayeredMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().count() == other.iter().count()
            && self
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

impl<K: Eq + Hash, V: Eq> Eq for LayeredMap<K, V> {}

/// A set whose copies share the items that `share` froze.
#[derive(Debug, Clone)]
pub(crate) struct LayeredSet<T>(LayeredMap<T, ()>);

impl<T> Default for LayeredSet<T> {
    fn default() -> Self {
        Self(LayeredMap::default())
    }
}

impl<T: Eq + Hash> LayeredSet<T> {
    pub(crate) fn contains(&self, item: &T) -> bool {
        self.0.contains_key(item)
    }

    /// Whether the item is new.
    pub(crate) fn insert(&mut self, item: T) -> bool {
        if self.contains(&item) {
            return false;
        }

        self.0.insert(item, ());

        true
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter().map(|(item, ())| item)
    }
}

impl<T: Clone + Eq + Hash> LayeredSet<T> {
    /// Makes later copies of the set cheap.
    pub(crate) fn share(&mut self) {
        self.0.share();
    }
}

impl<T: Eq + Hash> PartialEq for LayeredSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: Eq + Hash> Eq for LayeredSet<T> {}

#[cfg(test)]
#[path = "tests/layer.rs"]
mod tests;
