use greybel_test_support::future::block_on;
use greyhack_behaviour::ServiceId;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{LoginFailure, ServiceFailure};

use crate::support::network::{
    SERVICE_SEED, connect_to, create_rebooted_service, find_first_remote_service, format_literal,
};
use crate::support::scripts::{run_code_in, run_on_host};
use crate::support::{create_world_options, read_computer};

#[test]
fn should_install_a_service_through_its_native_object() {
    let code = r#"
__get_internal_greybel().sudo
service = include_lib("/lib/libssh.so")
print service.install_service
print get_shell.host_computer.File("/server/conf/sshd.conf") != null
print get_shell.host_computer.get_ports[0].port_number
"#;

    let (output, error) = run_code_in(code, true);

    assert_eq!(error, None);
    assert_eq!(output, "1\n1\n22");
}

#[test]
fn should_refuse_to_launch_a_binary_service_daemon() {
    let world = block_on(World::new(&PlayerOptions::default())).unwrap();
    let player = world.handle.player();

    block_on(
        world
            .modules
            .services
            .installer
            .install_service(player, ServiceId::Smtp, "1.0.0"),
    )
    .unwrap();

    let code = r#"
__get_internal_greybel().sudo
print get_shell.launch("/server/smtpd")
"#;
    let (output, error, _) = run_on_host(code, world, true);

    assert_eq!(error, None);
    assert_eq!(
        output,
        "smtpd: this service cannot be started or stopped manually.\n0"
    );
}

#[test]
fn should_refuse_connections_while_the_computer_reboots() {
    let (mut world, target) = create_rebooted_service();

    let connection = connect_to(&mut world, &target);

    assert_eq!(
        connection,
        Err(LoginFailure::Service(ServiceFailure::HostDown))
    );
}

#[test]
fn should_accept_connections_once_the_computer_rebooted() {
    let (mut world, target) = create_rebooted_service();

    block_on(world.tick(180)).unwrap();

    let connection = connect_to(&mut world, &target);

    assert!(connection.is_ok());
}

#[test]
fn should_interrupt_the_objects_of_a_computer_that_rebooted() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_first_remote_service(&world);
    let device = block_on(
        world
            .modules
            .core
            .networks
            .topology
            .list_devices(target.router),
    )
    .unwrap()[0];
    let computer = read_computer(&world, device);
    let code = format!(
        "admin = __get_internal_greybel()\nadmin.sudo\ncomputer = admin.network({}).computer({}).shell.host_computer\nprint computer.reboot\nprint computer.get_name",
        format_literal(&target.address),
        format_literal(&computer.local_ip)
    );

    let (output, error, _) = run_on_host(&code, world, true);

    assert_eq!(
        output,
        "1\n<color=red>Runtime Error: remote connection interrupted [/unknown line 5]</color>\n<color=red>  /unknown:5</color>",
        "{error:?}"
    );
    assert!(
        error
            .as_deref()
            .is_some_and(|error| error.contains("remote connection interrupted")),
        "{error:?}"
    );
}
