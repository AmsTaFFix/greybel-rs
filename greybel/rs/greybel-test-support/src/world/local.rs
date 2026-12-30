use std::cell::RefCell;
use std::rc::Rc;

use duplex_scheduler::Scheduler;
use futures_util::future::LocalBoxFuture;
use greybel_interpreter::Clock;
use greybel_runtime::{LaunchWorld, WorldFactory};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::ServerConnection;

pub struct LocalWorld {
    server: WorldServer,
}

impl LocalWorld {
    pub async fn generate(seed: &str, clock: Rc<dyn Clock>) -> Self {
        let world = World::from_seed(seed, &PlayerOptions::default())
            .await
            .expect("the world generates");
        let server = WorldServer::new(world, clock)
            .await
            .expect("the server restores payments");

        Self { server }
    }

    #[must_use]
    pub fn connect<S: Scheduler>(&self, scheduler: S) -> ServerConnection {
        ServerConnection::open(&self.server.connect(scheduler)).expect("the program connects")
    }

    #[must_use]
    pub fn connect_on_tokio(&self) -> ServerConnection {
        ServerConnection::open(&self.server.connect_on_tokio()).expect("the program connects")
    }
}

pub struct LocalWorldFactory;

impl<S: Scheduler> WorldFactory<S> for LocalWorldFactory {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        scheduler: S,
    ) -> LocalBoxFuture<'static, LaunchWorld> {
        let seed = seed.to_owned();

        Box::pin(async move {
            let world = LocalWorld::generate(&seed, clock).await;

            LaunchWorld {
                connection: world.connect(scheduler),
                guard: Some(Box::new(world)),
            }
        })
    }
}

#[derive(Default)]
pub struct PersistentLocalWorldFactory {
    world: Rc<RefCell<Option<Rc<LocalWorld>>>>,
}

impl<S: Scheduler + 'static> WorldFactory<S> for PersistentLocalWorldFactory {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        scheduler: S,
    ) -> LocalBoxFuture<'static, LaunchWorld> {
        let seed = seed.to_owned();
        let cell = Rc::clone(&self.world);

        Box::pin(async move {
            let current = cell.borrow().clone();
            let world = match current {
                Some(world) => world,
                None => {
                    let world = Rc::new(LocalWorld::generate(&seed, clock).await);

                    cell.replace(Some(Rc::clone(&world)));

                    world
                }
            };

            LaunchWorld {
                connection: world.connect(scheduler),
                guard: Some(Box::new(world)),
            }
        })
    }
}
