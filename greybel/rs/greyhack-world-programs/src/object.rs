use std::any::Any;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::protocol::{ObjectId, ScriptFailure};
use crate::{RouteError, RouteResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectClass {
    Shell,
    Computer,
    File,
    Router,
    Metaxploit,
    Crypto,
    AptClient,
    Blockchain,
    SmartAppliance,
    TrafficNet,
    Service,
    MetaLib,
    NetSession,
    DebugLibrary,
    MetaMail,
    Wallet,
    Coin,
    SubWallet,
    Ctf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectIdentity {
    class: ObjectClass,
    hash: u64,
}

impl ObjectIdentity {
    pub fn from_value<T: Hash + ?Sized>(class: ObjectClass, value: &T) -> Self {
        let mut hasher = DefaultHasher::new();

        value.hash(&mut hasher);

        Self {
            class,
            hash: hasher.finish(),
        }
    }

    #[must_use]
    pub const fn with_class(self, class: ObjectClass) -> Self {
        Self { class, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectReach<C> {
    Computer(C),
    Router(C),
}

pub trait Handle<C>: Any {
    const CLASS: ObjectClass;

    fn identity(&self) -> ObjectIdentity;

    fn has_same_identity(&self, other: &dyn Any) -> bool;

    fn reach(&self) -> Option<ObjectReach<C>>;

    fn is_replacement(&self) -> bool {
        false
    }
}

struct Entry<C> {
    handle: Box<dyn Any>,
    identity: ObjectIdentity,
    reach: Option<ObjectReach<C>>,
}

pub struct ObjectTable<C> {
    objects: HashMap<u32, Entry<C>>,
    identities: HashMap<ObjectIdentity, Vec<u32>>,
    interruptions: HashSet<u32>,
    next_id: u32,
    computer: PhantomData<fn() -> C>,
}

impl<C> Default for ObjectTable<C> {
    fn default() -> Self {
        Self {
            objects: HashMap::new(),
            identities: HashMap::new(),
            interruptions: HashSet::new(),
            next_id: 0,
            computer: PhantomData,
        }
    }
}

#[derive(Clone)]
pub struct ObjectTableHandle<C>(pub(crate) Rc<RefCell<ObjectTable<C>>>);

impl<C: Copy + PartialEq> ObjectTableHandle<C> {
    pub fn insert<H: Handle<C>>(&self, handle: H) -> ObjectId {
        self.0.borrow_mut().insert(handle)
    }

    pub fn read<R>(&self, reader: impl FnOnce(&ObjectTable<C>) -> R) -> R {
        reader(&self.0.borrow())
    }

    pub fn write<R>(&self, writer: impl FnOnce(&mut ObjectTable<C>) -> R) -> R {
        writer(&mut self.0.borrow_mut())
    }

    pub fn release(&self, ids: &[ObjectId]) {
        self.0.borrow_mut().release(ids);
    }

    pub fn interrupt(&self, computer: C) {
        self.0.borrow_mut().interrupt(computer);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
}

impl<C: Copy + PartialEq> ObjectTable<C> {
    pub fn insert<H: Handle<C>>(&mut self, handle: H) -> ObjectId {
        let identity = handle.identity();
        let reach = handle.reach();
        let identity_id = self
            .identities
            .get(&identity)
            .into_iter()
            .flatten()
            .copied()
            .filter(|id| !self.interruptions.contains(id))
            .find(|id| {
                self.objects
                    .get(id)
                    .is_some_and(|entry| handle.has_same_identity(entry.handle.as_ref()))
            });

        if let Some(id) = identity_id {
            if handle.is_replacement() {
                self.objects.insert(
                    id,
                    Entry {
                        handle: Box::new(handle),
                        identity,
                        reach,
                    },
                );
            }

            return ObjectId { id };
        }

        let id = self.next_id;

        self.next_id = self.next_id.wrapping_add(1);
        self.objects.insert(
            id,
            Entry {
                handle: Box::new(handle),
                identity,
                reach,
            },
        );
        self.identities.entry(identity).or_default().push(id);

        ObjectId { id }
    }

    pub fn get<H: Handle<C>, E>(&self, id: ObjectId) -> RouteResult<&H, E> {
        self.check_connection(id)?;

        self.objects
            .get(&id.id)
            .and_then(|entry| entry.handle.downcast_ref::<H>())
            .ok_or(RouteError::UnknownObject)
    }

    pub fn get_mut<H: Handle<C>, E>(&mut self, id: ObjectId) -> RouteResult<&mut H, E> {
        self.check_connection(id)?;

        self.objects
            .get_mut(&id.id)
            .and_then(|entry| entry.handle.downcast_mut::<H>())
            .ok_or(RouteError::UnknownObject)
    }

    pub fn release(&mut self, ids: &[ObjectId]) {
        for id in ids {
            if let Some(entry) = self.objects.remove(&id.id)
                && let Some(candidates) = self.identities.get_mut(&entry.identity)
            {
                candidates.retain(|candidate| *candidate != id.id);
                if candidates.is_empty() {
                    self.identities.remove(&entry.identity);
                }
            }

            self.interruptions.remove(&id.id);
        }
    }

    pub fn interrupt(&mut self, computer: C) {
        let objects = self
            .objects
            .iter()
            .filter(|(_, entry)| match entry.reach {
                Some(ObjectReach::Computer(id) | ObjectReach::Router(id)) => id == computer,
                None => false,
            })
            .map(|(id, _)| *id);

        self.interruptions.extend(objects);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    fn check_connection<E>(&self, id: ObjectId) -> RouteResult<(), E> {
        if self.interruptions.contains(&id.id) {
            return Err(RouteError::Script(ScriptFailure::ConnectionInterrupted));
        }

        Ok(())
    }
}
