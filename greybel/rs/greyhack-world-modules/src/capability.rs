use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::registry::ServiceEntry;

#[derive(Default)]
pub struct CapabilityRegistry {
    values: RefCell<HashMap<TypeId, Vec<Rc<dyn Any>>>>,
}

impl CapabilityRegistry {
    pub(crate) fn add<T: ?Sized + 'static>(&self, value: Rc<T>) {
        self.values
            .borrow_mut()
            .entry(TypeId::of::<T>())
            .or_default()
            .push(Rc::new(ServiceEntry(value)));
    }

    #[must_use]
    pub fn resolve_all<T: ?Sized + 'static>(&self) -> Vec<Rc<T>> {
        self.values
            .borrow()
            .get(&TypeId::of::<T>())
            .into_iter()
            .flatten()
            .map(|value| {
                value
                    .clone()
                    .downcast::<ServiceEntry<T>>()
                    .expect("capabilities are indexed by their registered type")
                    .0
                    .clone()
            })
            .collect()
    }
}
