use duplex_client_driver_worker::ClientWorker;
use duplex_provider_driver_worker::{PostMessageDriver, ProviderWorker, TransportSetup};
use duplex_transport::{ClientProviderPair, PreparedTransport};
use wasm_bindgen::JsCast;
use web_sys::MessagePort;

pub type WebRolePair = ClientProviderPair<ClientWorker, ProviderWorker>;

/// A daemon connection carries channels opened or provided by either endpoint.
pub type WebDriver = PostMessageDriver<WebRolePair>;

pub struct WebTransport;

impl WebTransport {
    #[must_use]
    pub fn create_roles() -> WebRolePair {
        ClientProviderPair::new(ClientWorker, ProviderWorker)
    }

    pub(super) fn prepare_port(port: MessagePort) -> PreparedTransport<WebDriver> {
        TransportSetup::default().prepare(PostMessageDriver::new(
            port.unchecked_into(),
            Self::create_roles(),
        ))
    }
}
