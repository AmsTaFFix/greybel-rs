mod failure;
mod game;
mod router;
mod work;

use std::io;
use std::path::PathBuf;

use duplex_channel::{ChannelOptions, HandlerThread};
use duplex_provider::{Provider, ProviderChannel};
use duplex_tokio::LocalCaller;
use duplex_transport::{Driver, Transport};
use router::CheckerHandler;
use work::DoctorWork;

use crate::protocol::{Checker, CheckerRouter as _};

#[derive(Debug, Clone)]
pub struct ServerOptions {
    pub version: String,
    pub program_folder: PathBuf,
}

pub struct DoctorServer<D: Driver> {
    channel: ProviderChannel<Checker, D>,
}

impl<D: Driver> DoctorServer<D> {
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    pub fn new(transport: &Transport<D>, options: ServerOptions) -> io::Result<Self> {
        let mut provider = Provider::new(transport, ChannelOptions::default());
        let progress = LocalCaller::serve(provider.weak_channel());
        let thread =
            HandlerThread::start("greybel-doctor", move || DoctorWork::new(options, progress))?;

        CheckerHandler { thread }.attach(&mut provider);

        Ok(Self {
            channel: provider.listen().map_err(io::Error::other)?,
        })
    }

    pub async fn serve(self) {
        self.channel.close_event().await;
    }
}
