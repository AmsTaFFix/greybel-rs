mod construction;

use std::cell::{Ref, RefMut};
use std::rc::Rc;

use greyhack_world_core::{ComputerId, CoreModule, Database, Result, WorldRef};
use greyhack_world_modules::Assembly;
use greyhack_world_router::WorldContext;

use crate::modules::ModuleSet;

#[derive(Clone)]
pub struct World {
    pub handle: WorldRef,
    pub modules: Rc<ModuleSet>,
    pub assembly: Rc<Assembly>,
    pub registry: Rc<greyhack_world_modules::Registry>,
}

impl World {
    #[must_use]
    pub fn from_database(db: Database, seed: u64, player: ComputerId, time_seconds: u64) -> Self {
        let handle = WorldRef::new(db, seed, player, time_seconds);
        let parts = crate::modules::assemble(&handle.clone());

        handle.attach_queues(
            parts.assembly.events.clone(),
            parts.assembly.work_queue.clone(),
        );

        Self {
            handle,
            modules: parts.modules,
            assembly: Rc::new(parts.assembly),
            registry: parts.registry,
        }
    }

    pub(crate) fn from_core(handle: WorldRef, _core: Rc<CoreModule>) -> Self {
        let parts = crate::modules::assemble(&handle.clone());

        handle.attach_queues(
            parts.assembly.events.clone(),
            parts.assembly.work_queue.clone(),
        );

        Self {
            handle,
            modules: parts.modules,
            assembly: Rc::new(parts.assembly),
            registry: parts.registry,
        }
    }

    pub async fn begin(&self) -> Result<()> {
        self.handle.begin().await
    }

    pub async fn commit(&self) -> Result<()> {
        self.modules.core.commit().await
    }

    pub async fn rollback(&self) -> Result<()> {
        self.handle.rollback().await
    }

    pub async fn save_into(&self, db: &Database) -> Result<()> {
        self.modules.core.save_into(db).await
    }

    #[must_use]
    pub fn database(&self) -> &Database {
        self.handle.db()
    }

    pub fn world_state(&self) -> Ref<'_, greyhack_world_core::World> {
        self.handle.world()
    }

    pub fn world_state_mut(&self) -> RefMut<'_, greyhack_world_core::World> {
        self.handle.world_mut()
    }

    pub fn state<T: Default + Send + 'static>(&self) -> Ref<'_, T> {
        self.handle.world_mut().state_mut::<T>();

        Ref::map(self.handle.world(), |world| {
            world.state_ref::<T>().expect("state was initialized")
        })
    }

    pub fn state_mut<T: Default + Send + 'static>(&self) -> RefMut<'_, T> {
        RefMut::map(self.handle.world_mut(), |world| world.state_mut::<T>())
    }

    pub fn state_ref<T: Send + 'static>(&self) -> Option<Ref<'_, T>> {
        let world = self.handle.world();

        if world.state_ref::<T>().is_some() {
            Some(Ref::map(world, |world| {
                world.state_ref::<T>().expect("state was checked")
            }))
        } else {
            None
        }
    }

    pub fn dispatch_events(&self) {
        self.assembly.events.dispatch();
    }

    pub fn take_changed_computers(&self) -> Vec<ComputerId> {
        self.handle.world_mut().take_changed_computers()
    }
}

impl WorldContext for World {
    type Computer = ComputerId;
    type Error = greyhack_world_core::WorldError;

    fn module<M: 'static>(&self) -> Rc<M> {
        self.registry
            .resolve::<M>()
            .unwrap_or_else(|| panic!("`{}` is not registered", std::any::type_name::<M>()))
    }
}

impl std::ops::Deref for World {
    type Target = WorldRef;

    fn deref(&self) -> &Self::Target {
        &self.handle
    }
}
