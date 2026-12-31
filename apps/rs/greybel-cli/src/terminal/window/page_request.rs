use tokio::io::{AsyncReadExt as _, BufReader};
use tokio::net::tcp::OwnedReadHalf;

#[derive(Debug, Default)]
pub struct PageRequest {
    pub method: String,
    pub path: String,
    pub host: Option<String>,
    pub origin: Option<String>,
    pub body: Vec<u8>,
}

impl PageRequest {
    const BODY_LIMIT: usize = 65_536;
    const HEAD_LIMIT: usize = 8192;

    /// Returns `None` for a closed connection or an oversized or malformed request.
    pub async fn read(stream: &mut BufReader<OwnedReadHalf>) -> Option<Self> {
        let mut head = Vec::new();
        let mut byte = [0; 1];

        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).await.ok()? == 0 || head.len() > Self::HEAD_LIMIT {
                return None;
            }

            head.push(byte[0]);
        }

        let head = String::from_utf8(head).ok()?;
        let mut lines = head.split("\r\n");
        let mut parts = lines.next()?.split(' ');
        let method = parts.next()?.to_owned();
        let target = parts.next()?;
        let mut request = Self {
            method,
            path: target.split('?').next().unwrap_or(target).to_owned(),
            ..Self::default()
        };
        let mut length = 0;

        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();

            match name.trim().to_ascii_lowercase().as_str() {
                "host" => request.host = Some(value.to_owned()),
                "origin" => request.origin = Some(value.to_owned()),
                "content-length" => length = value.parse().ok()?,
                _ => {}
            }
        }

        if length > Self::BODY_LIMIT {
            return None;
        }

        request.body = vec![0; length];
        stream.read_exact(&mut request.body).await.ok()?;

        Some(request)
    }
}
