use greybel_daemon_server::protocol::client::{ServiceKey, ServiceParameter};
use greybel_runtime_client::WorldSize;

use crate::support::create_world_service;

#[test]
fn should_format_world_sizes_with_binary_units() {
    let cases = [
        (1023, "1023 B"),
        (1024, "1 KB"),
        (1536, "1.5 KB"),
        (1_572_864, "1.5 MB"),
        (86_220, "84.2 KB"),
        (6_608_701, "6.3 MB"),
        (1_288_490_189, "1.2 GB"),
    ];

    for (bytes, reference) in cases {
        assert_eq!(WorldSize::new(bytes).to_string(), reference);
    }
}

#[test]
fn should_use_a_distinct_service_key_for_each_seed_and_worlds_folder() {
    let keys = [
        create_world_service(None)
            .create_service_use("a@/tmp/w")
            .key,
        create_world_service(Some("/tmp/w"))
            .create_service_use("a")
            .key,
        create_world_service(None).create_service_use("a").key,
    ];

    let create_key = |parameters: Vec<ServiceParameter>| ServiceKey {
        name: "world".to_owned(),
        parameters,
    };
    let create_seed = |seed: &str| ServiceParameter::Text {
        value: seed.to_owned(),
    };

    assert_eq!(
        keys,
        [
            create_key(vec![create_seed("a@/tmp/w")]),
            create_key(vec![
                create_seed("a"),
                ServiceParameter::Folder {
                    path: "/tmp/w".to_owned()
                }
            ]),
            create_key(vec![create_seed("a")]),
        ]
    );
}
