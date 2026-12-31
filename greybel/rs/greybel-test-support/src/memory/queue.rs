use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use duplex_core::Role;
use duplex_transport::{Transport, TransportOptions, WeakTransport};

use super::{ManualScheduler, Memory};
use crate::future;

#[derive(Clone, Default)]
pub struct MemoryQueue(Rc<State>);

#[derive(Default)]
struct State {
    batches: RefCell<VecDeque<Batch>>,
    peers: RefCell<Vec<PeerEntry>>,
    scheduler: ManualScheduler,
}

struct Batch {
    destination: Role,
    bytes: Rc<[u8]>,
}

struct PeerEntry {
    role: Role,
    transport: WeakTransport<Memory>,
}

impl MemoryQueue {
    const MAX_ROUNDS: usize = 100_000;

    /// # Panics
    ///
    /// Panics when the role's transport was dropped.
    #[must_use]
    pub fn transport(&self, role: Role) -> Transport<Memory> {
        self.find_transport(role)
            .and_then(|transport| transport.upgrade())
            .expect("the role has a transport")
    }

    pub fn deliver(&self) -> usize {
        std::iter::from_fn(|| self.step().then_some(())).count()
    }

    pub fn step(&self) -> bool {
        self.run_tasks();

        let batch = self.0.batches.borrow_mut().pop_front();
        let Some(Batch { destination, bytes }) = batch else {
            return false;
        };

        if let Some(transport) = self.find_transport(destination) {
            transport.receive(bytes);
        }

        true
    }

    /// # Panics
    ///
    /// Panics when no batch remains and the future still waits.
    pub fn drive<F: Future>(&self, future: F) -> F::Output {
        let mut future = pin!(future);

        loop {
            if let Poll::Ready(output) = future::poll(&mut future) {
                return output;
            }

            assert!(self.deliver() > 0, "the future waits for no batch");
        }
    }

    /// # Panics
    ///
    /// Panics when the future still waits after 100,000 rounds.
    pub fn drive_with<F: Future>(&self, future: F, mut run_round: impl FnMut()) -> F::Output {
        let mut future = pin!(future);

        for _ in 0..Self::MAX_ROUNDS {
            if let Poll::Ready(output) = future::poll(&mut future) {
                return output;
            }

            run_round();
            self.deliver();
        }

        panic!("the future still waits after {} rounds", Self::MAX_ROUNDS);
    }

    pub fn run_task(&self) -> bool {
        self.0.scheduler.run_task()
    }

    pub fn advance(&self, duration: Duration) {
        self.0.scheduler.advance(duration);
    }

    #[must_use]
    pub fn batches(&self) -> Vec<Vec<u8>> {
        self.run_tasks();

        self.0
            .batches
            .borrow()
            .iter()
            .map(|batch| batch.bytes.to_vec())
            .collect()
    }

    #[must_use]
    pub fn scheduler(&self) -> &ManualScheduler {
        &self.0.scheduler
    }

    pub(super) fn create_transport(&self, role: Role) -> Transport<Memory> {
        let destination = match role {
            Role::Client => Role::Provider,
            Role::Provider => Role::Client,
        };
        let driver = Memory {
            queue: self.clone(),
            destination,
        };
        let transport = Transport::prepare(driver, TransportOptions::default())
            .start()
            .expect("the transport starts");

        self.0.peers.borrow_mut().push(PeerEntry {
            role,
            transport: transport.downgrade(),
        });

        transport
    }

    pub(super) fn push(&self, destination: Role, batch: &[u8]) {
        self.0.batches.borrow_mut().push_back(Batch {
            destination,
            bytes: Rc::from(batch),
        });
    }

    fn run_tasks(&self) {
        while self.run_task() {}
    }

    fn find_transport(&self, role: Role) -> Option<WeakTransport<Memory>> {
        self.0
            .peers
            .borrow()
            .iter()
            .find(|peer| peer.role == role)
            .map(|peer| peer.transport.clone())
    }
}
