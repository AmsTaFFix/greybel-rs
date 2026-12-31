use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client_driver_worker::{ClientWorker, MemoryPair};
use duplex_provider::Provider;
use duplex_provider_driver_worker::ProviderWorker;
use duplex_scheduler::{ManualClock, TokioScheduler};
use duplex_transport::TransportOptions;
use greyhack_world_programs::protocol::{
    EndProgram, GameServer, ObjectId, ProgramId, ProgramSession, ProgramThrottle, StartProgram,
};
use greyscript_intrinsics::ServerConnection;

const PROGRAM: ProgramId = ProgramId { id: 7 };

pub async fn settle() {
    for _ in 0..256 {
        tokio::task::yield_now().await;
    }
}

pub async fn pass(clock: &ManualClock, milliseconds: u64) {
    for _ in 0..milliseconds / 50 {
        clock.advance(Duration::from_millis(50));
        settle().await;
    }
}

pub fn create_throttling_server(milliseconds: u32) -> ServerConnection {
    let (runtime, server_transport) =
        MemoryPair::new(TokioScheduler::new(), ClientWorker, ProviderWorker)
            .prepare(TransportOptions::default(), TransportOptions::default());
    let server =
        Provider::<GameServer, _>::new(server_transport.transport(), ChannelOptions::default())
            .listen()
            .expect("the game server listens");
    let notifier = server.clone();

    server.handle(move |_: StartProgram, responder, _next| {
        responder.respond(ProgramSession {
            program: PROGRAM,
            shell: ObjectId { id: 0 },
            user: "player".into(),
            home: "/home/player".into(),
            path: "/home/player/script".into(),
        });

        let _ = notifier.send(&ProgramThrottle {
            program: PROGRAM,
            milliseconds,
        });
    });
    server.handle(|_: EndProgram, responder, _next| responder.respond(true));

    let connection = ServerConnection::open(runtime.transport()).expect("the runtime connects");

    std::mem::forget((
        server,
        server_transport.start().expect("the server's end starts"),
        runtime.start().expect("the runtime's end starts"),
    ));

    connection
}
