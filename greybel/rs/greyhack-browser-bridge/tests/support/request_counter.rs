use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A local server that records every connection and the first line of each request, and responds with 404.
pub struct RequestCounter {
    pub address: String,
    connections: Arc<AtomicUsize>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl RequestCounter {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the listener binds");
        let address = listener
            .local_addr()
            .expect("the listener has an address")
            .to_string();
        let connections = Arc::new(AtomicUsize::new(0));
        let lines = Arc::new(Mutex::new(Vec::new()));
        let counted_connections = Arc::clone(&connections);
        let counted_lines = Arc::clone(&lines);

        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };

                counted_connections.fetch_add(1, Ordering::SeqCst);

                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buffer = [0_u8; 512];
                let length = stream.read(&mut buffer).unwrap_or(0);
                let line = String::from_utf8_lossy(&buffer[..length])
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();

                counted_lines
                    .lock()
                    .expect("the lines are readable")
                    .push(line);

                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });

        Self {
            address,
            connections,
            lines,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.address)
    }

    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().expect("the lines are readable").clone()
    }
}
