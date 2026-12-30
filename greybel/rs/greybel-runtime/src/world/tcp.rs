use std::io;

use duplex_client_driver_stream::{ClientStream, StreamOptions};
use greyscript_intrinsics::ServerConnection;
use tokio::net::TcpStream;

/// Blocks until the server accepts the connection, so a program can connect while it sets up its own channels.
pub fn connect_over_tcp(address: &str) -> io::Result<ServerConnection> {
    let stream = std::net::TcpStream::connect(address)?;

    stream.set_nonblocking(true)?;

    let transport =
        ClientStream::prepare_tcp(TcpStream::from_std(stream)?, StreamOptions::default())?;
    let connection = ServerConnection::open(transport.transport()).map_err(io::Error::other)?;

    transport.start().map_err(io::Error::other)?;

    Ok(connection)
}
