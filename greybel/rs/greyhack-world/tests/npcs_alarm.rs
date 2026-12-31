use greyhack_behaviour::NetworkKind;
use greyhack_world_npcs::AlarmFailure;

use crate::support::npcs_jobs::{create_world_with_network, public_ip};

#[tokio::test]
async fn should_validate_phone_alarm_times() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;

    assert_eq!(
        world
            .modules
            .npcs
            .schedules
            .set_phone_alarm(&address, "nobody", 24, 0, false)
            .await
            .unwrap(),
        Some(Err(AlarmFailure::IncorrectTime))
    );
    assert_eq!(
        world
            .modules
            .npcs
            .schedules
            .set_phone_alarm(&address, "nobody", 12, 0, false)
            .await
            .unwrap(),
        Some(Err(AlarmFailure::IncompatibleDevice))
    );
}
