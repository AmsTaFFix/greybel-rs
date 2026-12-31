use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{NetworkSnapshot, NpcSnapshot};

use super::game::{create_mail_network, join_fixture};

pub const COOLDOWN: &str = "wait(2.1)";

pub fn find_mail_npcs(snapshot: &NetworkSnapshot) -> Vec<&NpcSnapshot> {
    snapshot
        .npcs
        .iter()
        .filter(|npc| npc.mail.is_some())
        .collect()
}

pub fn format_accounts(npcs: &[&NpcSnapshot]) -> String {
    npcs.iter()
        .filter_map(|npc| npc.mail.as_ref())
        .map(|mail| format!(r#"["{}", "{}"]"#, mail.address, mail.password))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn format_addresses(npcs: &[&NpcSnapshot]) -> String {
    npcs.iter()
        .filter_map(|npc| npc.mail.as_ref())
        .map(|mail| format!(r#""{}""#, mail.address))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn find_dismissal_npc(snapshot: &NetworkSnapshot) -> Option<&NpcSnapshot> {
    let npcs = find_mail_npcs(snapshot);
    let admin = snapshot.admin.as_ref().map(|admin| admin.user.clone());

    npcs[..npcs.len().saturating_sub(1)]
        .iter()
        .find(|npc| admin.as_deref() != Some(&*npc.user))
        .copied()
}

/// Use a fresh network because library updates on a reused fixture can lock SQLite during router restoration.
pub async fn join_mail_network(client: &TestClient) -> NetworkSnapshot {
    let network = create_mail_network(client, 1).await;
    let snapshot = join_fixture(client, &network).await;

    assert!(find_mail_npcs(&snapshot).len() >= 4);
    assert!(find_dismissal_npc(&snapshot).is_some());

    snapshot
}
