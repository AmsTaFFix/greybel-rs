use std::io;

use duplex_client_driver_stream::ClientStream;
use duplex_provider_driver_stream::{ProviderStream, StreamDriver, StreamOptions};
use duplex_transport::{ClientProviderPair, PreparedTransport};
use tokio::net::TcpStream;

pub type NativeRolePair = ClientProviderPair<ClientStream, ProviderStream>;

/// A daemon connection carries channels opened or provided by either endpoint.
pub type NativeDriver = StreamDriver<NativeRolePair>;

pub struct NativeTransport;

impl NativeTransport {
    #[must_use]
    pub fn create_roles() -> NativeRolePair {
        ClientProviderPair::new(ClientStream, ProviderStream)
    }

    pub fn prepare_tcp(stream: TcpStream) -> io::Result<PreparedTransport<NativeDriver>> {
        StreamDriver::prepare_tcp(Self::create_roles(), stream, StreamOptions::default())
    }

    pub fn prepare_stdio() -> PreparedTransport<NativeDriver> {
        StreamDriver::prepare_stdio(Self::create_roles(), StreamOptions::default())
    }
}
