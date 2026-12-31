use std::any::{Any, TypeId, type_name};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use greyhack_world_effects::{Event, EventFuture, EventQueue, Routine, Scheduler, WorkQueue};
use greyhack_world_router::RouteTable;
use greyhack_world_storage::DomainSchema;

use crate::{CapabilityRegistry, Dep};

pub struct Assembly {
    pub schemas: Vec<DomainSchema>,
    pub scheduler: Rc<Scheduler>,
    pub routes: Rc<RouteTable>,
    pub events: Rc<EventQueue>,
    pub work_queue: Rc<WorkQueue>,
}

pub(crate) struct ServiceEntry<T: ?Sized + 'static>(pub(crate) Rc<T>);

pub struct Registry {
    world: Box<dyn Any>,
    services: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
    requests: RefCell<BTreeMap<TypeId, &'static str>>,
    schemas: RefCell<Vec<DomainSchema>>,
    scheduler: Rc<Scheduler>,
    routes: Rc<RouteTable>,
    events: Rc<EventQueue>,
    work_queue: Rc<WorkQueue>,
    capabilities: Rc<CapabilityRegistry>,
}

impl Registry {
    pub fn new<W: 'static>(world: W) -> Self {
        let events = Rc::new(EventQueue::default());
        let work_queue = Rc::new(WorkQueue::new(events.clone()));

        Self {
            world: Box::new(world),
            services: RefCell::new(HashMap::new()),
            requests: RefCell::new(BTreeMap::new()),
            schemas: RefCell::new(Vec::new()),
            scheduler: Rc::new(Scheduler::new()),
            routes: Rc::new(RouteTable::new()),
            events,
            work_queue,
            capabilities: Rc::new(CapabilityRegistry::default()),
        }
    }

    pub fn world<W: 'static>(&self) -> &W {
        self.world
            .downcast_ref::<W>()
            .expect("registry world has its assembly type")
    }

    #[must_use]
    pub fn request<T: ?Sized + 'static>(self: &Rc<Self>) -> Dep<T> {
        self.requests
            .borrow_mut()
            .insert(TypeId::of::<T>(), type_name::<T>());

        Dep {
            registry: Rc::downgrade(self),
            service: OnceCell::default(),
        }
    }

    #[must_use]
    pub fn resolve<T: ?Sized + 'static>(&self) -> Option<Rc<T>> {
        self.services
            .borrow()
            .get(&TypeId::of::<T>())
            .cloned()
            .map(|service| {
                service
                    .downcast::<ServiceEntry<T>>()
                    .expect("services are indexed by their registered type")
                    .0
                    .clone()
            })
    }

    #[must_use]
    pub fn missing_services(&self) -> Vec<&'static str> {
        let services = self.services.borrow();

        self.requests
            .borrow()
            .iter()
            .filter(|(id, _)| !services.contains_key(id))
            .map(|(_, name)| *name)
            .collect()
    }

    pub fn register_service<T: ?Sized + 'static>(&self, service: Rc<T>) {
        let previous = self
            .services
            .borrow_mut()
            .insert(TypeId::of::<T>(), Rc::new(ServiceEntry(service)));

        assert!(
            previous.is_none(),
            "service {} is registered twice",
            type_name::<T>()
        );
    }

    pub fn register_schema(&self, schema: DomainSchema) {
        self.schemas.borrow_mut().push(schema);
    }

    pub fn register_routine<R: Routine>(&self, kind: Rc<R>) {
        self.scheduler.register(kind);
    }

    #[must_use]
    pub fn scheduler(&self) -> Rc<Scheduler> {
        self.scheduler.clone()
    }

    pub fn register_routes(&self, routes: impl FnOnce(&RouteTable)) {
        routes(&self.routes);
    }

    pub fn register_subscriber<E: Event>(&self, subscriber: impl Fn(&E) + 'static) {
        self.events.subscribe(subscriber);
    }

    pub fn register_async_subscriber<E: Event>(
        &self,
        subscriber: impl for<'a> Fn(&'a E) -> EventFuture<'a> + 'static,
    ) {
        self.events.subscribe_async(subscriber);
    }

    pub fn register_capability<T: ?Sized + 'static>(&self, capability: Rc<T>) {
        self.capabilities.add(capability);
    }

    #[must_use]
    pub fn capabilities(&self) -> Rc<CapabilityRegistry> {
        self.capabilities.clone()
    }

    #[must_use]
    pub fn events(&self) -> Rc<EventQueue> {
        self.events.clone()
    }

    #[must_use]
    pub fn work_queue(&self) -> Rc<WorkQueue> {
        self.work_queue.clone()
    }

    #[must_use]
    pub fn assembly(&self) -> Assembly {
        Assembly {
            schemas: self.schemas.borrow().clone(),
            scheduler: self.scheduler.clone(),
            routes: self.routes.clone(),
            events: self.events.clone(),
            work_queue: self.work_queue.clone(),
        }
    }
}
