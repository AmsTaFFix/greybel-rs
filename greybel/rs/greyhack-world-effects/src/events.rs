use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

pub type EventFuture<'a> = Pin<Box<dyn Future<Output = Result<(), EventError>> + 'a>>;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct EventError(Box<dyn std::error::Error>);

impl EventError {
    pub fn new(error: impl std::error::Error + 'static) -> Self {
        Self(Box::new(error))
    }
}

pub trait Event: Any + 'static {}

type Subscriber = Rc<dyn Fn(&dyn Any)>;
type AsyncSubscriber = Rc<dyn Fn(&dyn Any) -> EventFuture<'_>>;
type SubscriberMap = RefCell<HashMap<TypeId, Vec<Subscriber>>>;
type AsyncSubscriberMap = RefCell<HashMap<TypeId, Vec<AsyncSubscriber>>>;

pub struct EventQueue {
    queue: RefCell<Vec<Box<dyn Any>>>,
    subscribers: SubscriberMap,
    async_subscribers: AsyncSubscriberMap,
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "EventQueue debug output omits type-erased events and subscriber callbacks"
)]
impl std::fmt::Debug for EventQueue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EventQueue")
            .field("queued", &self.queue.borrow().len())
            .finish()
    }
}

impl Default for EventQueue {
    fn default() -> Self {
        Self {
            queue: RefCell::new(Vec::new()),
            subscribers: RefCell::new(HashMap::new()),
            async_subscribers: RefCell::new(HashMap::new()),
        }
    }
}

impl EventQueue {
    pub fn publish<E: Event>(&self, event: E) {
        self.queue.borrow_mut().push(Box::new(event));
    }

    /// Runs subscribers immediately so their effects are visible before world work continues.
    pub async fn publish_now<E: Event>(&self, event: E) -> Result<(), EventError> {
        let event: Box<dyn Any> = Box::new(event);
        let subscribers = self
            .subscribers
            .borrow()
            .get(&event.as_ref().type_id())
            .cloned()
            .unwrap_or_default();

        for subscriber in subscribers {
            subscriber(event.as_ref());
        }

        let subscribers = self
            .async_subscribers
            .borrow()
            .get(&event.as_ref().type_id())
            .cloned()
            .unwrap_or_default();

        for subscriber in subscribers {
            subscriber(event.as_ref()).await?;
        }

        Ok(())
    }

    pub fn subscribe<E: Event>(&self, subscriber: impl Fn(&E) + 'static) {
        self.subscribers
            .borrow_mut()
            .entry(TypeId::of::<E>())
            .or_default()
            .push(Rc::new(move |event| {
                subscriber(
                    event
                        .downcast_ref::<E>()
                        .expect("event subscribers are indexed by type"),
                );
            }));
    }

    /// Events published by subscribers wait for the next dispatch.
    pub fn dispatch(&self) {
        let queue = std::mem::take(&mut *self.queue.borrow_mut());

        for event in queue {
            let subscribers = self
                .subscribers
                .borrow()
                .get(&event.as_ref().type_id())
                .cloned()
                .unwrap_or_default();

            for subscriber in subscribers {
                subscriber(event.as_ref());
            }
        }
    }

    pub fn subscribe_async<E: Event>(
        &self,
        subscriber: impl for<'a> Fn(&'a E) -> EventFuture<'a> + 'static,
    ) {
        self.async_subscribers
            .borrow_mut()
            .entry(TypeId::of::<E>())
            .or_default()
            .push(Rc::new(move |event| {
                subscriber(
                    event
                        .downcast_ref::<E>()
                        .expect("event subscribers are indexed by type"),
                )
            }));
    }

    pub async fn dispatch_async(&self) -> Result<(), EventError> {
        let queue = std::mem::take(&mut *self.queue.borrow_mut());

        for event in queue {
            let subscribers = self
                .subscribers
                .borrow()
                .get(&event.as_ref().type_id())
                .cloned()
                .unwrap_or_default();

            for subscriber in subscribers {
                subscriber(event.as_ref());
            }

            let subscribers = self
                .async_subscribers
                .borrow()
                .get(&event.as_ref().type_id())
                .cloned()
                .unwrap_or_default();

            for subscriber in subscribers {
                subscriber(event.as_ref()).await?;
            }
        }

        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.borrow().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.borrow().is_empty()
    }
}
