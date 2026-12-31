use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use greybel_io::{GuiEvent, GuiEventKind, GuiInbox};
use serde_json::Value;
use tokio::io::{AsyncWriteExt as _, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::page_file::PageFile;
use super::page_request::PageRequest;

#[derive(Default)]
pub struct PageFeed {
    messages: RefCell<Vec<String>>,
    is_complete: Cell<bool>,
    stream_count: Cell<usize>,
    notify: Notify,
}

impl PageFeed {
    pub fn push(&self, message: String) {
        self.messages.borrow_mut().push(message);
        self.notify.notify_waiters();
    }

    pub fn end(&self) {
        self.is_complete.set(true);
        self.notify.notify_waiters();
    }

    pub fn has_streams(&self) -> bool {
        self.stream_count.get() > 0
    }
}

/// Refuses requests without the token or with another host or origin.
pub struct WindowPageServer {
    url: String,
    task: JoinHandle<()>,
}

struct ServerState {
    token: String,
    port: u16,
    feed: Rc<PageFeed>,
    inbox: Rc<GuiInbox>,
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    is_gzip: bool,
    location: Option<String>,
    body: Vec<u8>,
}

impl WindowPageServer {
    const TOKEN_BYTES: usize = 16;

    /// Call on the command's local task set.
    pub fn start(feed: Rc<PageFeed>, inbox: Rc<GuiInbox>) -> io::Result<Self> {
        let listener = std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;

        listener.set_nonblocking(true)?;

        let port = listener.local_addr()?.port();
        let listener = TcpListener::from_std(listener)?;
        let token = Self::create_token()?;
        let url = format!("http://127.0.0.1:{port}/{token}/");
        let state = Rc::new(ServerState {
            token,
            port,
            feed,
            inbox,
        });
        let task = tokio::task::spawn_local(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::task::spawn_local(Rc::clone(&state).serve(stream));
            }
        });

        Ok(Self { url, task })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    fn create_token() -> io::Result<String> {
        let mut bytes = [0; Self::TOKEN_BYTES];

        getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;

        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl Drop for WindowPageServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl ServerState {
    async fn serve(self: Rc<Self>, stream: TcpStream) {
        let (read, mut write) = stream.into_split();
        let Some(request) = PageRequest::read(&mut BufReader::new(read)).await else {
            return;
        };

        if let Err(response) = self.check(&request) {
            let _ = response.send(&mut write).await;

            return;
        }

        let route = &request.path[self.token.len() + 2..];
        let response = match (request.method.as_str(), route) {
            ("GET", "ops") => {
                self.stream_ops(&mut write).await;

                return;
            }
            ("POST", "event") => self.receive_event(&request.body),
            ("GET", "") => Response::send_file("index.html"),
            ("GET", name @ ("page.js" | "window.wasm")) => Response::send_file(name),
            _ => Response::create_text("404 Not Found", "Not found."),
        };

        let _ = response.send(&mut write).await;
    }

    /// Host and origin checks block DNS rebinding to 127.0.0.1.
    fn check(&self, request: &PageRequest) -> Result<(), Response> {
        let prefix = format!("/{}", self.token);

        if request.path == prefix {
            return Err(Response {
                location: Some(format!("{prefix}/")),
                ..Response::create_text("308 Permanent Redirect", "")
            });
        }

        if !request.path.starts_with(&format!("{prefix}/")) {
            return Err(Response::create_text("404 Not Found", "Not found."));
        }

        let hosts = [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ];
        let is_known_host = request
            .host
            .as_ref()
            .is_some_and(|host| hosts.contains(host));
        let is_known_origin = request
            .origin
            .as_ref()
            .is_none_or(|origin| hosts.iter().any(|host| *origin == format!("http://{host}")));

        if !is_known_host || !is_known_origin {
            return Err(Response::create_text("403 Forbidden", "Forbidden."));
        }

        Ok(())
    }

    async fn stream_ops(&self, write: &mut OwnedWriteHalf) {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache, no-store\r\n\
                    Connection: close\r\n\r\n";

        if write.write_all(head.as_bytes()).await.is_err() {
            return;
        }

        let feed = &self.feed;

        feed.stream_count.set(feed.stream_count.get() + 1);

        let mut position = 0;
        let result: io::Result<()> = async {
            loop {
                let mut wake = pin!(feed.notify.notified());

                wake.as_mut().enable();

                let messages: Vec<String> = feed.messages.borrow()[position..].to_vec();

                position += messages.len();
                for message in messages {
                    write
                        .write_all(format!("event: ops\ndata: {message}\n\n").as_bytes())
                        .await?;
                }

                if feed.is_complete.get() {
                    write.write_all(b"event: end\ndata: \n\n").await?;

                    return write.flush().await;
                }

                write.flush().await?;
                wake.await;
            }
        }
        .await;

        drop(result);
        feed.stream_count.set(feed.stream_count.get() - 1);
    }

    fn receive_event(&self, body: &[u8]) -> Response {
        let Some(event) = Self::parse_event(body) else {
            return Response::create_text("400 Bad Request", "The body isn't a window event.");
        };

        if self.inbox.push(event) {
            Response::create_text("204 No Content", "")
        } else {
            Response::create_text(
                "422 Unprocessable Content",
                "The program refused the event: it exceeds Grey Hack's limits, 16 events wait, or the run ended.",
            )
        }
    }

    fn parse_event(body: &[u8]) -> Option<GuiEvent> {
        let value: Value = serde_json::from_slice(body).ok()?;
        let window = u32::try_from(value.get("window")?.as_u64()?).ok()?;
        let id = match value.get("id") {
            None | Some(Value::Null) => None,
            Some(id) => Some(id.as_str()?.to_owned()),
        };
        let kind = match value.get("kind")?.as_u64()? {
            0 => GuiEventKind::Click,
            1 => GuiEventKind::Close,
            2 => GuiEventKind::Submit,
            3 => GuiEventKind::Change,
            _ => return None,
        };
        let values = match value.get("values") {
            None => BTreeMap::new(),
            Some(values) => values
                .as_object()?
                .iter()
                .map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
                .collect::<Option<_>>()?,
        };

        Some(GuiEvent {
            window,
            id,
            kind,
            values,
        })
    }
}

impl Response {
    fn create_text(status: &'static str, text: &str) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            is_gzip: false,
            location: None,
            body: text.as_bytes().to_vec(),
        }
    }

    fn send_file(name: &str) -> Self {
        match PageFile::find(name) {
            Some(file) => Self {
                status: "200 OK",
                content_type: file.content_type,
                is_gzip: true,
                location: None,
                body: file.gzip.to_vec(),
            },
            None => Self::create_text(
                "503 Service Unavailable",
                "This greybel was built without the script window page.",
            ),
        }
    }

    async fn send(&self, write: &mut OwnedWriteHalf) -> io::Result<()> {
        let encoding = if self.is_gzip {
            "Content-Encoding: gzip\r\n"
        } else {
            ""
        };
        let location = self
            .location
            .as_ref()
            .map_or_else(String::new, |location| format!("Location: {location}\r\n"));
        let head = format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\n{encoding}{location}Content-Length: {}\r\nCache-Control: no-cache, \
             no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            self.status,
            self.content_type,
            self.body.len()
        );

        write.write_all(head.as_bytes()).await?;
        write.write_all(&self.body).await?;

        write.flush().await
    }
}

impl PageFeed {
    pub async fn wait_for_streams(&self, limit: Duration) {
        let _ = tokio::time::timeout(limit, async {
            while self.has_streams() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
    }
}
