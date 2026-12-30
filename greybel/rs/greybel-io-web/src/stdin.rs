use std::borrow::Cow;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::time::Duration;

use duplex_channel::Channel;
use duplex_scheduler::Clock as _;
use duplex_transport::{Driver, Error};
use greybel_io::{Echo, InputFuture, Key, KeyPoll, KeyRepeat, ReadFailure, Stdin, Stdout};

use crate::protocol::client::{PollKey, Program, ReadKey, ReadLine};

pub struct PageStdin<D: Driver> {
    channel: Channel<Program, D>,
    clock: D::Scheduler,
    stdout: Rc<dyn Stdout>,
    key_repeat: Rc<RefCell<KeyRepeat>>,
}

impl<D: Driver> PageStdin<D> {
    #[must_use]
    pub fn new(channel: &Channel<Program, D>, clock: D::Scheduler, stdout: Rc<dyn Stdout>) -> Self {
        Self {
            channel: channel.clone(),
            clock,
            stdout,
            key_repeat: Rc::default(),
        }
    }

    #[must_use]
    pub fn with_key_release_delay(self, release_delay: Duration) -> Self {
        Self {
            key_repeat: Rc::new(RefCell::new(KeyRepeat::new(release_delay))),
            ..self
        }
    }
}

impl<D: Driver> Stdin for PageStdin<D> {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.stdout.flush();

        let response = self.channel.send(&ReadLine {
            prompt: Cow::Borrowed(prompt),
            echo,
        });

        Box::pin(async move {
            let response =
                response.map_err(|error| io::Error::from(InputError(error.cast_failure())))?;

            response
                .await
                .map_err(|error| io::Error::from(InputError(error)))
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.stdout.flush();

        let response = self.channel.send(&ReadKey {
            prompt: Cow::Borrowed(prompt),
        });

        Box::pin(async move {
            let response =
                response.map_err(|error| io::Error::from(InputError(error.cast_failure())))?;

            response
                .await
                .map_err(|error| io::Error::from(InputError(error)))
        })
    }

    /// io 1.0 pages return no key; newer pages return the latest press or down key.
    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let response = self.channel.send(&PollKey {
            has_key_capture: false,
        });

        Box::pin(async move {
            let Ok(response) = response else {
                return Ok(None);
            };

            Ok(response.await.ok().and_then(|result| result.key))
        })
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let response = self.channel.send(&PollKey {
            has_key_capture: true,
        });
        let key_repeat = Rc::clone(&self.key_repeat);
        let clock = self.clock.clone();

        Box::pin(async move {
            let Ok(response) = response else {
                return Ok(KeyPoll::default());
            };
            let Ok(result) = response.await else {
                return Ok(KeyPoll::default());
            };
            let presses = result
                .presses
                .unwrap_or_else(|| result.key.into_iter().collect());
            let (active_keys, repeat_keys, release_delays) = match result.active_keys {
                Some(active_keys) => (active_keys, None, Vec::new()),
                None => {
                    let mut key_repeat = key_repeat.borrow_mut();
                    let time = clock.now();

                    key_repeat.record_presses(&presses, time);

                    (
                        key_repeat.active_keys(time),
                        Some(key_repeat.repeat_keys(time)),
                        key_repeat.release_delays(time),
                    )
                }
            };

            Ok(KeyPoll {
                key: result.key,
                presses,
                active_keys,
                repeat_keys,
                release_delays,
            })
        })
    }
}

const CANCEL_MESSAGE: &str = "the input was cancelled";

struct InputError(Error<ReadFailure>);

impl From<InputError> for io::Error {
    fn from(InputError(error): InputError) -> Self {
        match error {
            Error::Failure(ReadFailure::Cancellation) => {
                Self::new(io::ErrorKind::Interrupted, CANCEL_MESSAGE)
            }
            Error::Rejection(code) => Self::new(io::ErrorKind::Interrupted, code.message()),
            Error::ChannelEnd(code) => Self::new(io::ErrorKind::BrokenPipe, code.message()),
            Error::Encode(_) | Error::Decode(_) | Error::Invalid(_) => {
                Self::new(io::ErrorKind::InvalidData, error)
            }
            Error::Unavailable => Self::new(io::ErrorKind::Unsupported, error),
        }
    }
}
