use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use duplex_provider_driver_stream::{ProviderStream, StreamOptions};
use duplex_scheduler::TokioScheduler;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use tokio::net::TcpListener;
use tokio::task::LocalSet;

pub fn serve() -> String {
    let (sender, address) = mpsc::channel();

    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        LocalSet::new().block_on(&runtime, async move {
            let world = World::from_seed("test", &PlayerOptions::default())
                .await
                .expect("the world generates");
            let server = WorldServer::new(world, Rc::new(TokioScheduler::new()))
                .await
                .expect("the server restores payments");
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("binds");
            let port = listener.local_addr().expect("an address").port();

            sender.send(format!("127.0.0.1:{port}")).expect("sends");

            loop {
                let (stream, _) = listener.accept().await.expect("accepts");

                let transport = ProviderStream::prepare_tcp(stream, StreamOptions::default())
                    .expect("the connection is set up");

                server
                    .attach(transport.transport())
                    .expect("the server listens");
                transport.start().expect("the transport starts");
            }
        });
    });

    address.recv().expect("the game server listens")
}
