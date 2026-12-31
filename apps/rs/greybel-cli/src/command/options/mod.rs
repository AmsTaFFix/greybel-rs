mod daemon;
mod gui;
mod screenshot;
mod stream;
mod transpilation;
mod variables;
mod world;

use std::num::NonZeroU32;

use clap::Args;
pub use daemon::DaemonOptions;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{LineLimits, Manifest, OpenOptions, Project, RunUser};
use greyhack_message_hook_client::protocol::DEFAULT_PORT;
pub use gui::{GuiModeOptions, GuiOptions};
pub use screenshot::ScreenshotOptions;
pub use stream::StreamOptions;
pub use transpilation::Transpilation;
pub use variables::VariableOptions;
pub use world::WorldOptions;

use crate::report::Failure;

#[derive(Debug, Clone, Args)]
pub struct SourceOptions {
    /// File extensions an import may omit, tried in this order [default: src gs ms].
    #[arg(long = "file-extensions", value_name = "EXTENSION", num_args = 1..)]
    pub extensions: Option<Vec<String>>,
    /// Reject syntax sugar that Grey Hack does not support.
    #[arg(long = "strict-mode")]
    pub strict_mode: bool,
}

impl SourceOptions {
    pub fn apply(&self, manifest: &mut Manifest) {
        if let Some(extensions) = &self.extensions {
            manifest.source.extensions.clone_from(extensions);
        }

        manifest.source.strict_mode |= self.strict_mode;
    }
}

#[derive(Debug, Clone, Copy, Args)]
pub struct MessageHook {
    /// Port of Grey Hack's message hook.
    #[arg(long, default_value_t = DEFAULT_PORT, global = true)]
    pub port: u16,
}

#[derive(Debug, Clone, Args)]
pub struct Simulation {
    /// Text the simulated world is generated from: the same seed makes the same world [default: test].
    #[arg(short = 's', long)]
    pub seed: Option<String>,
    /// Cuts printed lines whose visible text is longer than this many characters into pieces of this length, as
    /// the greyhack-customizable-output mod does, instead of the game's rule.
    #[arg(long, value_name = "CHARACTERS")]
    pub text_per_line: Option<NonZeroU32>,
    /// With `--text-per-line`: also cuts lines whose tags take more than this many characters.
    #[arg(long, value_name = "CHARACTERS", requires = "text_per_line")]
    pub tags_per_line: Option<u32>,
    /// Milliseconds a key without a repeat counts as down after its last character; the terminal sends no key-up events
    /// [default: greybel.json's value, otherwise 300].
    #[arg(long, value_name = "MILLISECONDS")]
    pub key_release_delay: Option<u32>,
    /// Account the program runs as on the player's computer [default: user].
    #[arg(long, value_enum, ignore_case = true)]
    pub user: Option<User>,
    /// Greybel features the run enables [default: greybel.json's, all features]. `--features` with no value enables
    /// none, so the terminal is vanilla Grey Hack and a program's fallback runs.
    #[arg(long, value_enum, ignore_case = true, num_args = 0.., value_delimiter = ',')]
    pub features: Option<Vec<Feature>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum User {
    /// The player's user, with its home folder in `/home`.
    User,
    /// `root`, as after `sudo -s` in the game.
    Root,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Feature {
    /// The terminal extension: `greybel:terminal` command responses and execution.
    TerminalExtension,
}

impl Simulation {
    pub fn apply(&self, manifest: &mut Manifest) {
        if let Some(seed) = &self.seed {
            manifest.run.seed.clone_from(seed);
        }

        if let Some(user) = self.user {
            manifest.run.user = match user {
                User::User => RunUser::User,
                User::Root => RunUser::Root,
            };
        }

        if let Some(text_per_line) = self.text_per_line {
            manifest.run.line_limits = Some(LineLimits {
                text_per_line: text_per_line.get(),
                tags_per_line: self.tags_per_line,
            });
        }

        if let Some(key_release_delay) = self.key_release_delay {
            manifest.run.key_release_delay = key_release_delay;
        }

        if let Some(features) = &self.features {
            manifest.run.features = features
                .iter()
                .map(|feature| match feature {
                    Feature::TerminalExtension => greybel_project::Feature::TerminalExtension,
                })
                .collect();
        }
    }
}

#[derive(Debug, Clone, Default, Args)]
pub struct ProjectOptions {
    /// Profile of greybel.json whose build and run settings to use.
    #[arg(long, env = "GREYBEL_PROFILE")]
    pub profile: Option<String>,
}

impl ProjectOptions {
    pub fn open_project(&self, uri: &Uri) -> Result<Project, Failure> {
        let options = OpenOptions {
            folder: &FsProvider::read_current_folder(),
            profile: self.profile.as_deref(),
            read: FsProvider::text,
        };

        Project::open(uri, options).map_err(|error| Failure::new("Project error", error))
    }

    pub fn current_project(&self) -> Result<Project, Failure> {
        let location = FsProvider::read_current_folder()
            .join_path(&[Project::FILE_NAME])
            .map_err(Failure::from_input)?;

        self.open_project(&location)
    }
}
