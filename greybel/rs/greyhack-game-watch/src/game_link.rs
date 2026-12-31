use std::time::Duration;

use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::greyhack::StatusRpc;
use greyhack_message_hook_client::{ClientOptions, HookConnection};

use crate::protocol::{GameSession, GameState};

/// The hook cannot announce a game start; each `WatchGame` retries an unreachable connection.
pub(crate) struct GameLink {
    port: u16,
    connection: Option<HookConnection>,
    state: GameState,
}

impl GameLink {
    const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

    pub(crate) async fn open(port: u16) -> Self {
        let mut link = Self {
            port,
            connection: None,
            state: GameState::Unreachable {
                message: String::new(),
            },
        };

        link.connect_once().await;

        link
    }

    pub(crate) const fn state(&self) -> &GameState {
        &self.state
    }

    pub(crate) const fn is_connected(&self) -> bool {
        self.connection.is_some()
    }

    /// Returns whether the attempt changed the state.
    pub(crate) async fn connect_once(&mut self) -> bool {
        let state = match HookConnection::open(ClientOptions {
            connect_attempts: 1,
            request_timeout: Self::REQUEST_TIMEOUT,
            ..ClientOptions::with_port(self.port)
        })
        .await
        {
            Ok(connection) => {
                let state = Self::create_state(connection.status());

                self.connection = Some(connection);

                state
            }
            Err(failure) => GameState::Unreachable {
                message: failure.to_string(),
            },
        };

        self.update(state)
    }

    /// Waits for the hook's next status and returns whether the state changed; never completes without a connection.
    pub(crate) async fn receive_change(&mut self) -> bool {
        let Some(connection) = self.connection.as_mut() else {
            return std::future::pending().await;
        };
        let state = match connection.receive_status().await {
            Ok(status) => Self::create_state(status),
            Err(_) => {
                self.connection = None;

                GameState::Unreachable {
                    message: format!(
                        "Grey Hack closed the message hook's connection on port {}.",
                        self.port
                    ),
                }
            }
        };

        self.update(state)
    }

    fn update(&mut self, state: GameState) -> bool {
        if self.state == state {
            return false;
        }

        self.state = state;

        true
    }

    fn create_state(status: &StatusRpc<'_>) -> GameState {
        GameState::Session(GameSession {
            hook_version: status.plugin_version.to_string(),
            target_hook_version: PLUGIN_VERSION.to_owned(),
            game_version: status.game_version.to_string(),
            has_player: status.has_player_client,
            is_single_player: status.is_single_player,
        })
    }
}
