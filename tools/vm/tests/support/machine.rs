use vm::config::VmConfig;
use vm::machine::{Parallels, Privilege};

use super::MACHINE_CONFIG;

pub fn create_arguments(machine: &str, script: &str, privilege: Privilege) -> Vec<String> {
    let config = VmConfig::parse(MACHINE_CONFIG).expect("a valid config");
    let parallels = Parallels::new(config.machine(machine).expect("the machine"));
    let command = parallels.create_command(script, "share/request.json", privilege);

    command
        .get_args()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}
