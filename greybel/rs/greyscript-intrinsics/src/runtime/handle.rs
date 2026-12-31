use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::protocol::ObjectId;

#[derive(Default)]
struct ReleaseQueue(RefCell<Vec<ObjectId>>);

#[derive(Clone)]
pub(crate) struct Handle(Rc<HandleState>);

struct HandleState {
    id: ObjectId,
    releases: Rc<ReleaseQueue>,
}

impl Handle {
    #[must_use]
    pub(crate) fn id(&self) -> ObjectId {
        self.0.id
    }
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("Handle")
            .field(&self.0.id.id)
            .finish()
    }
}

impl Drop for HandleState {
    fn drop(&mut self) {
        self.releases.0.borrow_mut().push(self.id);
    }
}

#[derive(Default)]
pub(super) struct HandleTable {
    live: RefCell<HashMap<u32, Weak<HandleState>>>,
    releases: Rc<ReleaseQueue>,
}

impl HandleTable {
    pub(super) fn take_releases(&self) -> Vec<ObjectId> {
        std::mem::take(&mut *self.releases.0.borrow_mut())
    }

    pub(super) fn object(&self, id: ObjectId) -> Handle {
        let mut live = self.live.borrow_mut();

        if let Some(state) = live.get(&id.id).and_then(Weak::upgrade) {
            return Handle(state);
        }

        self.releases
            .0
            .borrow_mut()
            .retain(|release| release.id != id.id);
        live.retain(|_, state| state.strong_count() > 0);

        let state = Rc::new(HandleState {
            id,
            releases: Rc::clone(&self.releases),
        });

        live.insert(id.id, Rc::downgrade(&state));

        Handle(state)
    }
}
