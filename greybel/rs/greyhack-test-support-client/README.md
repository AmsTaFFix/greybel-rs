# greyhack-test-support-client

Rust client for the test-only Grey Hack fixture, setup, query and script
bridge. It speaks `protocols/greyhack-test-support`, not the message-hook
protocol, on the test-support plugin's second listener, which
`greyhack-test-support game run|start` reports as `testPort`. The bridge exists
only in isolated test games.

See [Game testing](../../../docs/game-testing.md) for prerequisites and shared
sessions, and the [.NET harness](../../dotnet/greyhack-test-support/README.md)
for the runner and the bridge.

## Use

Connect to `testPort` (select a fixed one with the runner's `--test-port`):

```rust
use greyhack_test_support_client::{TestClient, TestClientOptions};

# async fn example(test_port: u16) -> Result<(), Box<dyn std::error::Error>> {
let client = TestClient::connect(TestClientOptions::with_port(test_port)).await?;
let player = client.setup_player().await?;
let path = format!("/home/{}/example.txt", player.user);

client.write_file(&path, "hello").await?;
let state = client.file_state(&path).await?;
assert!(state.exists);
assert_eq!(state.content, "hello");

let execution = client
    .execute("print(\"hello\")", "/project/test.src", "/project", "test")
    .await?;
assert!(!execution.is_failed);

let network = client.create_network("45.45.45.45").await?;
assert_eq!(network.public_ip, "45.45.45.45");
client.shutdown();
# Ok(())
# }
```

`file_state` returns `FileStateReply`. `Reply.TestFailure` becomes
`TestClientError::Bridge`, with the plugin's error and stack in its message.
Requests are correlated by ID, unmatched late replies are dropped, and
operations run on Unity's main thread. Player setups are serialized.

`setup_player()` recreates the computer with username and password
`test`/`test`, machine name `fixture`, `tuto_ok = false`, `enable_gift = true`
and 4096 MB RAM; later scripts run as that user. `connect_network` joins through
the game's Wi-Fi RPCs.

## Test and regenerate

From `greybel/rs`:

```sh
cargo test -p greyhack-test-support-client --features game
cargo test -p greyhack-test-support-client --features game --test main parity_
```

The plugin's `TestSupportProtocol.g.cs` comes from `typeport generate cs` at
the repository root.
