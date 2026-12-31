use std::future::Future;
use std::io;
use std::pin::Pin;
use std::time::Duration;

use crate::schema::{Echo, Key};

pub type InputFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>>>>;

#[derive(Debug, Default)]
pub struct KeyPoll {
    /// Grey Hack's `poll_input`: latest press since the previous poll, else the latest active key.
    pub key: Option<Key>,
    pub presses: Vec<Key>,
    pub active_keys: Vec<Key>,
    /// `None` when the terminal reports key releases.
    pub repeat_keys: Option<Vec<Key>>,
    /// Empty when `repeat_keys` is `None`; otherwise `KeyRepeat::release_delays` at the poll.
    pub release_delays: Vec<(Key, Duration)>,
}

pub trait Stdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String>;

    fn read_key(&self, prompt: &str) -> InputFuture<Key>;

    fn try_read_key(&self, prompt: &str) -> InputFuture<Option<Key>> {
        let _ = prompt;

        Box::pin(async { Ok(None) })
    }

    fn try_read_keys(&self, prompt: &str) -> InputFuture<KeyPoll> {
        let key = self.try_read_key(prompt);

        Box::pin(async move {
            let key = key.await?;

            Ok(KeyPoll {
                key,
                presses: key.into_iter().collect(),
                ..KeyPoll::default()
            })
        })
    }

    fn respond_to_prompt(&self, prompt: &str) -> Option<String> {
        let _ = prompt;

        None
    }

    fn read_snapshot(&self) -> Option<InputFuture<String>> {
        None
    }
}
