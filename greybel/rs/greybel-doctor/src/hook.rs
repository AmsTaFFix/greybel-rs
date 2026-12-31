use greyhack_message_hook_client::HookConnection;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;

use crate::options::HookPort;
use crate::report::{Check, CheckId, CheckState};
use crate::runtime::LocalRuntime;

pub struct InspectedGame<'a> {
    pub folder: &'a str,
    pub port: Option<u16>,
    pub is_active: bool,
}

pub struct HookCheck {
    port: u16,
    origin: String,
    has_port_option: bool,
}

impl HookCheck {
    const TITLE: &'static str = "Connection";

    pub fn new(
        port_option: Option<&HookPort>,
        game: &InspectedGame<'_>,
        default_port: u16,
    ) -> Self {
        match (port_option, game.port) {
            (Some(option), _) => Self {
                port: option.port,
                origin: option.origin.clone(),
                has_port_option: true,
            },
            (None, Some(port)) => Self {
                port,
                origin: "the port of the game folder's hook settings".to_owned(),
                has_port_option: false,
            },
            (None, None) => Self {
                port: default_port,
                origin: "the hook's default port".to_owned(),
                has_port_option: false,
            },
        }
    }

    pub fn check(&self, game: &InspectedGame<'_>) -> Check {
        let port = self.port;
        let connection = LocalRuntime::block_on(async {
            let connection = HookConnection::probe(port).await;

            if let Ok(connection) = &connection {
                connection.shutdown().await;
            }

            connection
        });

        match connection {
            Ok(connection) => match connection.version_mismatch() {
                Some(version) => Check::new(
                    CheckId::HookConnection,
                    CheckState::Warning,
                    Self::TITLE,
                    format!(
                        "The message hook on port {port} ({}) is version {version}, and this Greybel uses \
                         {PLUGIN_VERSION}.",
                        self.origin
                    ),
                )
                .with_manual("Restart Grey Hack after installing the message hook of this Greybel."),
                None => self.check_game(game, &connection.status().game_version),
            },
            Err(failure) if failure.is_version_refusal() => Check::new(
                CheckId::HookConnection,
                CheckState::Problem,
                Self::TITLE,
                failure.to_string(),
            )
            .with_manual("Restart Grey Hack after installing the message hook of this Greybel."),
            Err(_) if game.is_active => Check::new(
                CheckId::HookConnection,
                CheckState::Problem,
                Self::TITLE,
                format!(
                    "Grey Hack runs, but the message hook doesn't respond on port {port} ({}).",
                    self.origin
                ),
            )
            .with_manual(
                "Start Grey Hack with BepInEx, and restart it after installing BepInEx or the message hook.",
            ),
            Err(_) => Check::new(
                CheckId::HookConnection,
                CheckState::Unknown,
                Self::TITLE,
                format!(
                    "Grey Hack isn't running, so nothing responds on port {port} ({}).",
                    self.origin
                ),
            )
            .with_manual("Start Grey Hack with BepInEx to run programs in the game."),
        }
    }

    fn check_game(&self, game: &InspectedGame<'_>, game_version: &str) -> Check {
        let port = self.port;
        let response = format!(
            "The message hook responds on port {port} ({}) in Grey Hack {game_version}",
            self.origin
        );
        let difference = if !self.has_port_option {
            None
        } else if !game.is_active {
            Some(format!(
                "Grey Hack in {} isn't running, so the game that responds is another installation than the one the \
                 checks above describe.",
                game.folder
            ))
        } else {
            game.port.filter(|folder_port| *folder_port != port).map(|folder_port| {
                format!(
                    "The hook of {} listens on port {folder_port}, so the game that responds is probably another \
                     installation than the one the checks above describe.",
                    game.folder
                )
            })
        };

        match difference {
            Some(difference) => Check::new(
                CheckId::HookConnection,
                CheckState::Warning,
                Self::TITLE,
                format!("{response}. {difference}"),
            )
            .with_manual(format!(
                "To check the game that responds on port {port}, pass its folder as the game folder (`--game`, or \
                 `game` of the MCP doctor tool)."
            )),
            None => Check::new(
                CheckId::HookConnection,
                CheckState::Ok,
                Self::TITLE,
                format!("{response}."),
            ),
        }
    }
}
