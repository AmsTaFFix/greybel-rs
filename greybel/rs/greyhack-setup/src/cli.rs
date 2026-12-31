use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Subcommand};

use crate::bepinex::BepInExMajor;
use crate::game::GameLocator;
use crate::hook::{HookRelease, MessageHook};
use crate::{
    BepInExSource, Downloader, Feature, GameStatus, HookSource, Platform, Setup, SetupError,
    SetupEvent, SetupResult,
};

#[derive(Debug, Args)]
pub struct SetupCli {
    /// Grey Hack's folder (default: GREY_HACK_PATH, then your Steam libraries)
    #[arg(long, global = true, value_name = "FOLDER")]
    pub game: Option<PathBuf>,
    /// Folder for downloaded files
    #[arg(long, global = true, value_name = "FOLDER")]
    pub cache: Option<PathBuf>,
    /// Download without confirmation
    #[arg(long, short, global = true)]
    pub yes: bool,
    /// Write JSON lines instead of text
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: SetupCommand,
}

#[derive(Debug, Subcommand)]
pub enum SetupCommand {
    /// Show where Grey Hack is installed and what is set up
    #[command(alias = "locate")]
    Status,
    /// Install or remove BepInEx, the mod loader
    #[command(subcommand)]
    Bepinex(BepInExCommand),
    /// Install or remove the message hook plugin
    #[command(subcommand)]
    Hook(HookCommand),
    /// Set message hook options
    Configure {
        /// The port (the hook's default is 7777)
        #[arg(long, required_unless_present = "features")]
        port: Option<u32>,
        /// Enabled features, separated by commas; `--features` with no value enables none
        #[arg(long, value_name = "LIST", required_unless_present = "port", num_args = 0.., value_delimiter = ',')]
        features: Option<Vec<Feature>>,
    },
    /// Remove the libsteam_api.dylib in the game's folder that crashes Grey Hack under BepInEx on macOS
    RemoveDuplicateSteamApi,
}

#[derive(Debug, Subcommand)]
pub enum BepInExCommand {
    /// Install BepInEx, replacing any installed version; plugins and settings stay
    #[group(required = true, multiple = false, args = ["bepinex", "zip"])]
    Install {
        /// BepInEx version to download: 5 (stable, recommended) or 6 (beta)
        #[arg(long, value_parser = BepInExMajor::parse_number)]
        bepinex: Option<BepInExMajor>,
        /// Install from this BepInEx zip file instead of downloading
        #[arg(long, value_name = "FILE")]
        zip: Option<PathBuf>,
    },
    /// Remove BepInEx; plugins and settings stay
    Remove,
}

#[derive(Debug, Subcommand)]
pub enum HookCommand {
    /// Install the message hook for the installed BepInEx
    Install {
        /// Install this plugin file (GreyHackMessageHook5.dll for BepInEx 5, GreyHackMessageHook.dll for BepInEx 6)
        #[arg(long, value_name = "FILE", conflicts_with = "release")]
        assembly: Option<PathBuf>,
        /// Download the hook of this release tag, or "latest" (default: the hook of this build's commit)
        #[arg(long, value_name = "TAG")]
        release: Option<String>,
        /// Install the build for this BepInEx version (default: the installed one)
        #[arg(long, value_parser = BepInExMajor::parse_number)]
        bepinex: Option<BepInExMajor>,
        /// GitHub repository to download releases from
        #[arg(long, value_name = "OWNER/REPO", default_value = MessageHook::DEFAULT_REPOSITORY)]
        repository: String,
    },
    /// Remove the message hook
    Remove,
}

impl SetupCli {
    pub fn run(self) -> ExitCode {
        let output = Output { json: self.json };

        match self.execute(&output) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                output.write_error(&error.to_string());

                ExitCode::FAILURE
            }
        }
    }

    fn execute(&self, output: &Output) -> SetupResult<()> {
        let platform = Platform::detect()?;
        let game = GameLocator::new(platform).require(self.game.as_deref())?;
        let downloader = Downloader::new(
            self.cache
                .clone()
                .unwrap_or_else(|| Downloader::resolve_default_cache_folder(platform)),
        );
        let setup = Setup::new(game, platform, &downloader);
        let mut progress = |message: String| output.write_progress(&message);

        match &self.command {
            SetupCommand::Status => {
                output.write_status(&setup.status(), platform);

                return Ok(());
            }
            SetupCommand::Bepinex(BepInExCommand::Install { bepinex, zip }) => {
                let source = match (zip, bepinex) {
                    (Some(zip), _) => BepInExSource::Archive(zip.clone()),
                    (None, None) => unreachable!("clap requires --bepinex or --zip"),
                    (None, Some(bepinex)) => {
                        let release = setup.bepinex_release(*bepinex);

                        self.consent(
                            output,
                            &format!("Download BepInEx {} from {}?", release.version, release.url),
                            &format!(
                                "Nothing was downloaded. To install it yourself, download {} and pass it with --zip.",
                                release.url
                            ),
                        )?;

                        BepInExSource::Download(*bepinex)
                    }
                };

                setup.install_bepinex(&source, &mut progress)?;
            }
            SetupCommand::Bepinex(BepInExCommand::Remove) => setup.remove_bepinex(&mut progress)?,
            SetupCommand::Hook(HookCommand::Install {
                assembly,
                release,
                bepinex,
                repository,
            }) => {
                let source = match assembly {
                    Some(assembly) => HookSource::Assembly(assembly.clone()),
                    None => {
                        let major = match bepinex {
                            Some(major) => *major,
                            None => setup.current_bepinex_major()?,
                        };
                        let tag = match release.as_deref() {
                            Some("latest") => None,
                            Some(tag) => Some(tag.to_owned()),
                            None => Some(MessageHook::release_tag()),
                        };
                        let release = HookRelease::find(&downloader, repository, tag.as_deref())?;
                        let asset = release.asset(major)?;

                        self.consent(
                            output,
                            &format!("Download {} ({}) from {}?", asset.name, release.tag, asset.url),
                            &format!(
                                "Nothing was downloaded. To install it yourself, download {} and pass it with --assembly.",
                                asset.url
                            ),
                        )?;

                        HookSource::Release(release)
                    }
                };

                setup.install_hook(*bepinex, &source, &mut progress)?;
            }
            SetupCommand::Hook(HookCommand::Remove) => setup.remove_hook(&mut progress)?,
            SetupCommand::Configure { port, features } => {
                if let Some(port) = port {
                    setup.configure_port(*port, &mut progress)?;
                }

                if let Some(features) = features {
                    setup.configure_features(features, &mut progress)?;
                }
            }
            SetupCommand::RemoveDuplicateSteamApi => {
                setup.remove_duplicate_steam_api(&mut progress)?
            }
        }

        output.finish(&setup.status(), platform);

        Ok(())
    }

    fn consent(&self, output: &Output, question: &str, refusal_text: &str) -> SetupResult<()> {
        if self.yes {
            return Ok(());
        }

        let stdin = std::io::stdin();

        if !output.json && stdin.is_terminal() {
            print!("{question} [y/N] ");

            let _ = std::io::stdout().flush();

            let mut response = String::new();
            let _ = stdin.lock().read_line(&mut response);

            if response.trim().eq_ignore_ascii_case("y") {
                return Ok(());
            }
        }

        Err(SetupError::Refusal(format!(
            "{refusal_text} Pass --yes to download without confirmation."
        )))
    }
}

struct Output {
    json: bool,
}

impl Output {
    fn write_progress(&self, message: &str) {
        let event = SetupEvent::Progress {
            message: message.to_owned(),
        };

        self.write(&event, message);
    }

    fn write_error(&self, message: &str) {
        if self.json {
            let event = SetupEvent::Error {
                message: message.to_owned(),
            };

            println!("{}", event.to_line());
        } else {
            eprintln!("Error: {message}");
        }
    }

    fn write_status(&self, status: &GameStatus, platform: Platform) {
        self.write(
            &SetupEvent::Status(status.create_report(platform)),
            &Self::format_status(status),
        );
    }

    fn finish(&self, status: &GameStatus, platform: Platform) {
        self.write(
            &SetupEvent::Done(status.create_report(platform)),
            &status.readiness_text(),
        );
    }

    fn write(&self, event: &SetupEvent, text: &str) {
        if self.json {
            println!("{}", event.to_line());
        } else {
            println!("{text}");
        }
    }

    fn format_status(status: &GameStatus) -> String {
        let format_absence = || "not installed".to_owned();
        let mut lines = vec![
            format!("Game:    {}", status.folder),
            format!(
                "BepInEx: {}",
                status
                    .bepinex
                    .as_ref()
                    .map_or_else(format_absence, |installation| installation.description())
            ),
            format!(
                "Hook:    {}",
                status.hook.clone().unwrap_or_else(format_absence)
            ),
            format!(
                "Port:    {}",
                status.port.map_or_else(
                    || format!("{} (default)", MessageHook::DEFAULT_PORT),
                    |port| port.to_string()
                )
            ),
            format!("Features: {}", Feature::describe(&status.features)),
            format!(
                "Plugins: {}",
                if status.plugins.is_empty() {
                    "none".to_owned()
                } else {
                    status.plugins.join(", ")
                }
            ),
        ];

        if let Some(option) = &status.launch_option {
            lines.push(format!(
                "Start the game from Steam with the launch option: {option}"
            ));
        }

        if let Some(path) = &status.duplicate_steam_api {
            lines.push(format!(
                "{path} crashes Grey Hack under BepInEx; remove it with remove-duplicate-steam-api."
            ));
        }

        lines.push(status.readiness_text());

        lines.join("\n")
    }
}
