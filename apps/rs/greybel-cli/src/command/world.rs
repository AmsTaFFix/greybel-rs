use clap::{Args, Subcommand};
use greybel_runtime_client::{WorldListEntry, WorldServiceFailure, WorldSize};

use super::CommandRuntime;
use super::options::WorldOptions;
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct WorldCommand {
    #[command(subcommand)]
    action: WorldAction,
}

#[derive(Debug, Subcommand)]
enum WorldAction {
    /// Lists the saved worlds of this machine's daemon and marks running world servers.
    List {
        /// Writes the saved worlds as a JSON array.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Deletes a seed's saved world.
    Delete {
        /// Seed of the saved world.
        #[arg(long)]
        seed: String,
        /// Stops the seed's running world server first, interrupting programs running in it.
        #[arg(long)]
        stop: bool,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Prints the address of a seed's world server of this machine's daemon, which starts it if absent.
    Locate {
        /// Seed of the world.
        #[arg(long, default_value = "test")]
        seed: String,
        #[command(flatten)]
        world: WorldOptions,
    },
    /// Regenerates a seed's world of this machine's daemon, interrupting programs running in it.
    Reset {
        /// Seed of the world.
        #[arg(long, default_value = "test")]
        seed: String,
        #[command(flatten)]
        world: WorldOptions,
    },
}

impl WorldCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        match self.action {
            WorldAction::List { json, world } => {
                let worlds = world.world_service()?;
                let descriptions = runtime
                    .block_on(worlds.list())
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;

                if json {
                    let worlds: Vec<WorldListEntry> = descriptions
                        .into_iter()
                        .map(|description| description.world)
                        .collect();

                    println!("{}", WorldListEntry::write_json(&worlds));
                } else {
                    println!("SEED\tSIZE\tLAST USED\tRUNNING\tFILE");
                    for description in descriptions {
                        let world = description.world;

                        println!(
                            "{}\t{}\t{}\t{}\t{}",
                            world.seed,
                            WorldSize::new(world.size),
                            world.last_used,
                            if description.is_active { "yes" } else { "no" },
                            world.file
                        );
                    }
                }

                Ok(())
            }
            WorldAction::Delete { seed, stop, world } => {
                let worlds = world.world_service()?;
                let world = runtime
                    .block_on(worlds.delete(&seed, stop))
                    .map_err(|failure| {
                        let hint =
                            if matches!(&failure, WorldServiceFailure::WorldServerActive { .. }) {
                                " Pass --stop to stop the world server first."
                            } else {
                                ""
                            };

                        Failure::new("World error", format!("{failure}.{hint}"))
                    })?;

                println!(
                    "The saved world of seed \"{}\" ({}) was deleted.",
                    world.seed,
                    WorldSize::new(world.size)
                );

                Ok(())
            }
            WorldAction::Locate { seed, world } => {
                let worlds = world.world_service()?;
                let endpoint = runtime
                    .block_on(worlds.resolve_endpoint(&seed))
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;

                println!("{endpoint}");

                Ok(())
            }
            WorldAction::Reset { seed, world } => {
                let worlds = world.world_service()?;

                runtime
                    .block_on(worlds.reset(&seed))
                    .map_err(|failure| Failure::new("World error", failure.to_string()))?;
                println!("The world of seed \"{seed}\" was generated again.");

                Ok(())
            }
        }
    }
}
