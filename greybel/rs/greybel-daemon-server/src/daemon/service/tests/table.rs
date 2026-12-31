use super::{ServiceClaim, ServiceIdentity, ServiceTable};
use crate::protocol::server::{ServiceInfo, ServiceKey};

fn create_identity(name: &str) -> ServiceIdentity {
    ServiceIdentity::from_key(&ServiceKey {
        name: name.to_owned(),
        parameters: Vec::new(),
    })
    .expect("a key without folders")
}

fn create_active_table(identity: &ServiceIdentity, task: u64) -> ServiceTable {
    let table = ServiceTable::default();

    assert!(matches!(table.claim(identity), ServiceClaim::Start));
    table.settle(
        identity,
        &Ok(ServiceInfo {
            task,
            endpoint: None,
        }),
    );

    table
}

#[test]
fn should_make_a_service_in_shutdown_inactive_and_return_its_task_to_claimants() {
    let identity = create_identity("world");
    let table = create_active_table(&identity, 7);

    table.begin_shutdown(7);

    assert_eq!(table.find_active_service(&identity), None);
    assert!(matches!(table.claim(&identity), ServiceClaim::Shutdown(7)));
}

#[test]
fn should_start_a_service_again_after_its_task_in_shutdown_exits() {
    let identity = create_identity("world");
    let table = create_active_table(&identity, 7);

    table.begin_shutdown(7);
    table.remove_task_service(7);

    assert!(matches!(table.claim(&identity), ServiceClaim::Start));
}

#[test]
fn should_shut_down_only_the_service_of_the_task() {
    let world = create_identity("world");
    let other = create_identity("other");
    let table = create_active_table(&world, 7);

    assert!(matches!(table.claim(&other), ServiceClaim::Start));
    table.settle(
        &other,
        &Ok(ServiceInfo {
            task: 8,
            endpoint: None,
        }),
    );
    table.begin_shutdown(7);

    assert_eq!(
        table.find_active_service(&other).map(|info| info.task),
        Some(8)
    );
}
