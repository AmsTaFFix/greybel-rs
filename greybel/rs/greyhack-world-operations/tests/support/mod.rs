use std::cell::RefCell;
use std::rc::Rc;

use duplex_channel::{ChannelOptions, NextNotification};
use duplex_client::{Client, ClientChannel};
use duplex_client_driver_worker::{ClientWorker, MemoryDriver};
use duplex_scheduler::{Clock, ManualClock, TokioScheduler};
use duplex_transport::Transport;
use greyhack_behaviour::hash_password;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::Process;
use greyhack_world_operations::WorldServer;

pub mod admin_computer;
pub mod clock;
pub mod server;

pub mod program {
    pub use crate::bindings::world_client::*;
}

use greybel_test_support::future::block_on;
use program::{
    Program, ProgramEnd, ProgramPrint, ProgramPrintRef, ProgramRouter, ProgramSession,
    ProgramThrottle, StartProgram,
};

pub type RuntimeDriver = MemoryDriver<TokioScheduler, ClientWorker>;

pub struct Runtime {
    pub channel: ClientChannel<Program, RuntimeDriver>,
    pub notices: Rc<RefCell<Vec<Notice>>>,
    _transport: Transport<RuntimeDriver>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    ProgramEnd(ProgramEnd),
    Throttle(ProgramThrottle),
    Print(ProgramPrint),
}

struct Notices(Rc<RefCell<Vec<Notice>>>);

impl ProgramRouter for Notices {
    fn handle_program_end(&self, message: ProgramEnd, _next: NextNotification<ProgramEnd>) {
        self.0.borrow_mut().push(Notice::ProgramEnd(message));
    }

    fn handle_program_print(
        &self,
        message: ProgramPrintRef<'_>,
        _next: NextNotification<ProgramPrint>,
    ) {
        self.0
            .borrow_mut()
            .push(Notice::Print(message.into_owned()));
    }

    fn handle_program_throttle(
        &self,
        message: ProgramThrottle,
        _next: NextNotification<ProgramThrottle>,
    ) {
        self.0.borrow_mut().push(Notice::Throttle(message));
    }
}

#[must_use]
pub fn create_server() -> WorldServer {
    create_server_with_clock(Rc::new(ManualClock::new_constant()))
}

#[must_use]
pub fn create_server_with_clock(clock: Rc<dyn Clock>) -> WorldServer {
    let world = block_on(World::new(&PlayerOptions::default())).expect("the world generates");

    block_on(WorldServer::new(world, clock)).expect("the server restores payments")
}

#[must_use]
pub fn create_server_with_ether() -> WorldServer {
    let world = block_on(World::new(&PlayerOptions::default())).expect("the world generates");

    block_on(async {
        let now = world.handle.time_seconds();
        let mut coin = world
            .modules
            .economy
            .coins
            .coin_by_name("Ether")
            .await
            .unwrap()
            .expect("Ether");

        "test".clone_into(&mut coin.creator_user);
        coin.creator_password_hash = hash_password("test");
        coin.cycle_hours = 1.0;
        coin.last_cycle_at = Some(now);
        world.modules.economy.coins.save_coin(&coin).await.unwrap();
    });

    block_on(WorldServer::new(
        world,
        Rc::new(ManualClock::new_constant()),
    ))
    .expect("the server restores payments")
}

#[must_use]
pub fn connect(server: &WorldServer) -> Runtime {
    Runtime::connect(server.connect_on_tokio())
}

#[must_use]
pub fn player_name() -> String {
    PlayerOptions::default().user
}

impl Runtime {
    pub fn connect(transport: Transport<RuntimeDriver>) -> Self {
        let mut client = Client::new(&transport, ChannelOptions::default());
        let notices = Rc::new(RefCell::new(Vec::new()));

        Notices(Rc::clone(&notices)).attach(&mut client);

        Self {
            channel: client.connect().expect("the runtime connects"),
            notices,
            _transport: transport,
        }
    }

    pub async fn start(&self, path: &str) -> ProgramSession {
        self.channel
            .send(&StartProgram {
                user: player_name().into(),
                path: Some(path.to_owned().into()),
                safe_terminal: false,
            })
            .expect("the program starts")
            .await
            .expect("the game server responds")
    }

    pub fn program_ends(&self) -> Vec<ProgramEnd> {
        self.notices
            .borrow()
            .iter()
            .filter_map(|notice| match notice {
                Notice::ProgramEnd(end) => Some(*end),
                Notice::Throttle(_) | Notice::Print(_) => None,
            })
            .collect()
    }
}

#[must_use]
pub fn find_process(server: &WorldServer, name: &str) -> Option<Process> {
    block_on(async {
        let world = server.world().await;
        let player = world.handle.player();

        world
            .modules
            .core
            .computers
            .processes
            .list_processes(player)
            .await
            .expect("the world reads")
            .into_iter()
            .find(|process| process.name == name)
    })
}

pub async fn end_process(server: &WorldServer, name: &str) {
    let pid = find_process(server, name).expect("the process").pid;

    server
        .change_world(async |world| {
            let player = world.handle.player();

            world
                .modules
                .core
                .computers
                .processes
                .end_process(player, pid)
                .await
                .expect("the world writes");
        })
        .await;
}

pub async fn settle() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}
