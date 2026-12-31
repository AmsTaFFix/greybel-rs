use greybel_test_support::game::headless::Game;
use greyhack_behaviour::Requirement;

use crate::support::game::{connect_test_client, join_network, read_kernel_content, setup_player};

#[tokio::test]
async fn should_write_query_execute_and_create_a_network_through_the_bridge() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let test = connect_test_client(&game).await;
    let user = setup_player(&test).await;
    let home = format!("/home/{user}");
    let path = format!("{home}/bridge-{}.txt", std::process::id());

    let write_reply = test.write_file(&path, "bridge-state").await.unwrap();
    let query = test.file_state(&path).await.unwrap();
    let execution = test
        .execute(
            "print(\"bridge-execution\")",
            "/project/test.src",
            "/project",
            "test",
        )
        .await
        .unwrap();
    let network = test.create_network("45.45.45.45").await.unwrap();

    assert_eq!(write_reply.path, path);
    assert!(query.exists);
    assert_eq!(query.content, "bridge-state");
    assert!(!execution.is_failed);
    assert!(execution.output.contains("bridge-execution"));
    assert_eq!(network.public_ip, "45.45.45.45");
    assert!(!network.local_ip.is_empty());

    test.shutdown();
}

#[tokio::test]
async fn should_restore_a_replaced_router_kernel_at_the_next_setup() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let test = connect_test_client(&game).await;

    setup_player(&test).await;

    let requirement = u8::try_from(Requirement::ConnGateway.code()).unwrap();

    let network = test.network_state().await.unwrap();
    let main_router = network.nodes[0].local_ip.clone();
    let kernel_reply = test
        .set_router_kernel_requirement(&main_router, requirement)
        .await
        .unwrap();
    let replaced_kernel = read_kernel_content(&test).await;

    // The next setup joins a network of its own, so the kernel is read on the first network again.
    setup_player(&test).await;
    join_network(&test, &network.public_ip).await;

    let restored_kernel = read_kernel_content(&test).await;

    assert_ne!(replaced_kernel, kernel_reply.original);
    assert_eq!(restored_kernel, kernel_reply.original);
    test.shutdown();
}
