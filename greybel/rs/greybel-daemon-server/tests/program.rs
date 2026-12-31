use std::collections::BTreeSet;

use greybel_daemon_server::protocol::server::Program;

#[test]
fn should_name_a_distinct_executable_for_every_program() {
    let programs: Vec<Program> = (0..)
        .map_while(|index| Program::try_from(index).ok())
        .collect();
    let executable_names: BTreeSet<&str> = programs.iter().map(Program::executable_name).collect();

    assert!(!programs.is_empty());
    assert_eq!(
        executable_names.len(),
        programs.len(),
        "{executable_names:?}"
    );
}
