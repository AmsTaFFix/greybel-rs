use greyhack_behaviour::{FirewallRule, NetworkKind};
use greyhack_world_storage::sql::{
    FromRow, RowView, execute, fetch_all, fetch_column, fetch_opt, fetch_value, insert,
};
use turso::params;

use super::Database;
use crate::{
    ComputerId, Contact, Network, NetworkDraft, NetworkId, Port, PortForward, Result, Router,
    RouterDraft, RouterId,
};

const ROUTER_COLUMNS: &str = "routers.computer_id, computers.network_id, computers.kind, \
     (SELECT mains.id FROM computers AS mains WHERE mains.network_id = computers.network_id \
     AND mains.parent_id IS NULL) AS main_id, networks.public_ip, computers.local_ip, networks.domain, \
     networks.contact_name, networks.contact_mail, networks.contact_phone, routers.essid, routers.bssid, \
     COALESCE(passwords.plain, '') AS wifi_password, routers.firewall_active, networks.map_x, networks.map_y \
     FROM routers JOIN computers ON computers.id = routers.computer_id \
     JOIN networks ON networks.id = computers.network_id \
     LEFT JOIN passwords ON passwords.hash = routers.wifi_password_hash";

/// Main routers have no parent device.
const MAIN: &str = "computers.parent_id IS NULL";

const FORWARD_COLUMNS: &str = "port_forwards.number AS forward, computers.id AS computer_id, \
     computers.local_ip AS lan_ip, computer_ports.number, computer_ports.service, libraries.version, \
     computer_ports.closed, computer_ports.visible FROM port_forwards \
     JOIN computer_ports ON computer_ports.id = port_forwards.port_id \
     JOIN computers ON computers.id = computer_ports.computer_id \
     JOIN libraries ON libraries.id = computer_ports.library_id";

impl FromRow for Router {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        let contact = match (
            row.get::<Option<String>>("contact_name")?,
            row.get::<Option<String>>("contact_mail")?,
            row.get::<Option<String>>("contact_phone")?,
        ) {
            (Some(name), Some(mail), Some(phone)) => Some(Contact { name, mail, phone }),
            _ => None,
        };

        Ok(Self {
            id: RouterId(row.get("computer_id")?),
            network: NetworkId(row.get("network_id")?),
            kind: row.get_code("kind")?,
            main: RouterId(row.get("main_id")?),
            public_ip: row.get("public_ip")?,
            local_ip: row.get("local_ip")?,
            domain: row.get("domain")?,
            contact,
            essid: row.get("essid")?,
            bssid: row.get("bssid")?,
            wifi_password: row.get("wifi_password")?,
            map: [row.get("map_x")?, row.get("map_y")?],
            firewall_active: row.get("firewall_active")?,
        })
    }
}

impl FromRow for Network {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self {
            id: NetworkId(row.get("id")?),
            kind: row.get_code("kind")?,
            has_plan: row.get("has_plan")?,
            inactive: row.get("disabled")?,
            home: row.get("home")?,
            net_speed: row.get("net_speed")?,
        })
    }
}

impl FromRow for PortForward {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self {
            number: row.get("forward")?,
            computer: ComputerId(row.get("computer_id")?),
            lan_ip: row.get("lan_ip")?,
            port: Port::from_row(row)?,
        })
    }
}

/// `FirewallRule` is a foreign type, so `FromRow` needs a wrapper.
struct RuleRow(FirewallRule);

impl FromRow for RuleRow {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self(FirewallRule {
            allow: row.get("allow")?,
            port: row.get("port")?,
            source: row.get("source")?,
            destination: row.get("destination")?,
        }))
    }
}

pub(crate) struct RouterRepository {
    db: Database,
}

impl RouterRepository {
    pub(crate) fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn clear_port_forwards(&self, router: RouterId) -> Result<()> {
        execute(
            &self.db.connection(),
            "DELETE FROM port_forwards WHERE router_id = ?1",
            params![router.0],
        )
        .await?;

        Ok(())
    }

    pub async fn find_network(&self, id: NetworkId) -> Result<Option<Network>> {
        Ok(fetch_opt(
            &self.db.connection(),
            "SELECT id, kind, has_plan, disabled, home, net_speed FROM networks WHERE id = ?1",
            params![id.0],
        )
        .await?)
    }

    pub async fn set_net_speed(&self, network: NetworkId, net_speed: u8) -> Result<()> {
        execute(
            &self.db.connection(),
            "UPDATE networks SET net_speed = ?2 WHERE id = ?1",
            params![network.0, net_speed],
        )
        .await?;

        Ok(())
    }

    /// Grey Hack `BankSubs.DisableNetwork`.
    pub async fn disable_network(&self, network: NetworkId, inactive: bool) -> Result<()> {
        execute(
            &self.db.connection(),
            "UPDATE networks SET disabled = ?2 WHERE id = ?1",
            params![network.0, inactive],
        )
        .await?;

        Ok(())
    }

    pub async fn set_home_network(&self, network: NetworkId, home: bool) -> Result<()> {
        execute(
            &self.db.connection(),
            "UPDATE networks SET home = ?2 WHERE id = ?1",
            params![network.0, home],
        )
        .await?;

        Ok(())
    }

    /// The address named in NPC starter mission mail (`Persona.GenerateMailStarterMission`).
    pub async fn set_mission_contact(&self, network: NetworkId, contact: &str) -> Result<()> {
        execute(
            &self.db.connection(),
            "UPDATE networks SET mission_contact = ?2 WHERE id = ?1",
            params![network.0, contact],
        )
        .await?;

        Ok(())
    }

    pub async fn find_mission_contact(&self, network: NetworkId) -> Result<Option<String>> {
        Ok(fetch_value::<Option<String>>(
            &self.db.connection(),
            "SELECT mission_contact FROM networks WHERE id = ?1",
            params![network.0],
        )
        .await?
        .flatten())
    }

    pub async fn insert_network(&self, draft: &NetworkDraft) -> Result<NetworkId> {
        let contact = draft.contact.as_ref();
        let id = insert(
            &self.db.connection(),
            "INSERT INTO networks (kind, public_ip, domain, contact_name, contact_mail, contact_phone, map_x, map_y, \
             has_plan) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                draft.kind.code(),
                draft.public_ip.as_str(),
                draft.domain.as_str(),
                contact.map(|contact| contact.name.as_str()),
                contact.map(|contact| contact.mail.as_str()),
                contact.map(|contact| contact.phone.as_str()),
                draft.position[0],
                draft.position[1],
                draft.has_plan,
            ],
        )
        .await?;

        Ok(NetworkId(u32::try_from(id).expect("network ids fit u32")))
    }

    pub async fn set_network_kind(&self, id: NetworkId, kind: NetworkKind) -> Result<()> {
        execute(
            &self.db.connection(),
            "UPDATE networks SET kind = ?2 WHERE id = ?1",
            params![id.0, kind.code()],
        )
        .await?;
        execute(
            &self.db.connection(),
            "UPDATE computers SET network_kind = ?2 WHERE network_id = ?1",
            params![id.0, kind.code()],
        )
        .await?;

        Ok(())
    }

    pub async fn remove_network(&self, id: NetworkId) -> Result<()> {
        execute(
            &self.db.connection(),
            "DELETE FROM networks WHERE id = ?1",
            params![id.0],
        )
        .await?;

        Ok(())
    }

    pub async fn find_router(&self, id: RouterId) -> Result<Option<Router>> {
        Ok(fetch_opt(
            &self.db.connection(),
            &format!("SELECT {ROUTER_COLUMNS} WHERE routers.computer_id = ?1"),
            params![id.0],
        )
        .await?)
    }

    pub async fn find_router_at(&self, public_ip: &str) -> Result<Option<Router>> {
        Ok(fetch_opt(
            &self.db.connection(),
            &format!("SELECT {ROUTER_COLUMNS} WHERE networks.public_ip = ?1 AND {MAIN}"),
            params![public_ip],
        )
        .await?)
    }

    pub async fn find_router_of_domain(&self, domain: &str) -> Result<Option<Router>> {
        Ok(fetch_opt(
            &self.db.connection(),
            &format!(
                "SELECT {ROUTER_COLUMNS} WHERE networks.domain = ?1 COLLATE NOCASE AND networks.domain <> '' \
                 AND {MAIN} ORDER BY routers.computer_id"
            ),
            params![domain],
        )
        .await?)
    }

    /// Grey Hack `ServerMap.GetRouter`.
    pub async fn find_router_of_wifi(&self, bssid: &str, essid: &str) -> Result<Option<Router>> {
        Ok(fetch_opt(
            &self.db.connection(),
            &format!(
                "SELECT {ROUTER_COLUMNS} WHERE routers.bssid = ?1 COLLATE NOCASE AND routers.essid = ?2 AND {MAIN} \
                 ORDER BY routers.computer_id"
            ),
            params![bssid, essid],
        )
        .await?)
    }

    pub async fn list_routers_of(&self, network: NetworkId) -> Result<Vec<Router>> {
        Ok(fetch_all(
            &self.db.connection(),
            &format!(
                "SELECT {ROUTER_COLUMNS} WHERE computers.network_id = ?1 \
                 ORDER BY computers.parent_id IS NOT NULL, routers.computer_id"
            ),
            params![network.0],
        )
        .await?)
    }

    pub async fn list_routers_near(&self, map: [f32; 2], radius: f32) -> Result<Vec<Router>> {
        Ok(fetch_all(
            &self.db.connection(),
            &format!(
                "SELECT {ROUTER_COLUMNS} WHERE networks.map_x BETWEEN ?1 AND ?2 AND networks.map_y BETWEEN ?3 AND ?4 \
                 AND {MAIN} ORDER BY routers.computer_id"
            ),
            params![map[0] - radius, map[0] + radius, map[1] - radius, map[1] + radius],
        )
        .await?)
    }

    pub async fn list_public_addresses(&self) -> Result<Vec<String>> {
        Ok(fetch_column(
            &self.db.connection(),
            "SELECT public_ip FROM networks ORDER BY id",
            (),
        )
        .await?)
    }

    pub async fn save_router(&self, router: &Router, password_hash: &str) -> Result<()> {
        let contact = router.contact.as_ref();

        execute(
            &self.db.connection(),
            "UPDATE networks SET public_ip = ?2, domain = ?3, contact_name = ?4, contact_mail = ?5, \
             contact_phone = ?6, map_x = ?7, map_y = ?8 WHERE id = ?1",
            params![
                router.network.0,
                router.public_ip.as_str(),
                router.domain.as_str(),
                contact.map(|contact| contact.name.as_str()),
                contact.map(|contact| contact.mail.as_str()),
                contact.map(|contact| contact.phone.as_str()),
                router.map[0],
                router.map[1],
            ],
        )
        .await?;
        execute(
            &self.db.connection(),
            "UPDATE routers SET essid = ?2, bssid = ?3, wifi_password_hash = ?4, firewall_active = ?5 \
             WHERE computer_id = ?1",
            params![
                router.id.0,
                router.essid.as_deref(),
                router.bssid.as_deref(),
                password_hash,
                router.firewall_active,
            ],
        )
        .await?;
        execute(
            &self.db.connection(),
            "UPDATE computers SET local_ip = ?2 WHERE id = ?1",
            params![router.id.0, router.local_ip.as_str()],
        )
        .await?;

        Ok(())
    }

    /// The computer row and password must be stored first.
    pub async fn insert_router_row<L, S>(
        &self,
        draft: &RouterDraft<L, S>,
        id: RouterId,
        password_hash: &str,
    ) -> Result<RouterId> {
        execute(
            &self.db.connection(),
            "INSERT INTO routers (computer_id, essid, bssid, wifi_password_hash, firewall_active) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id.0,
                draft.essid.as_deref(),
                draft.bssid.as_deref(),
                password_hash,
                draft.firewall_active,
            ],
        )
        .await?;

        for rule in &draft.firewall_rules {
            self.insert_firewall_rule(id, rule).await?;
        }

        Ok(id)
    }

    pub async fn list_port_forwards(&self, router: RouterId) -> Result<Vec<PortForward>> {
        Ok(fetch_all(
            &self.db.connection(),
            &format!("SELECT {FORWARD_COLUMNS} WHERE port_forwards.router_id = ?1 ORDER BY port_forwards.rowid"),
            params![router.0],
        )
        .await?)
    }

    pub async fn find_port_forward(
        &self,
        router: RouterId,
        number: u16,
    ) -> Result<Option<PortForward>> {
        Ok(fetch_opt(
            &self.db.connection(),
            &format!("SELECT {FORWARD_COLUMNS} WHERE port_forwards.router_id = ?1 AND port_forwards.number = ?2"),
            params![router.0, number],
        )
        .await?)
    }

    pub async fn insert_port_forward(
        &self,
        router: RouterId,
        number: u16,
        computer: ComputerId,
        port: u16,
    ) -> Result<bool> {
        Ok(execute(
            &self.db.connection(),
            "INSERT OR IGNORE INTO port_forwards (router_id, number, port_id) \
             SELECT ?1, ?2, id FROM computer_ports WHERE computer_id = ?3 AND number = ?4",
            params![router.0, number, computer.0, port],
        )
        .await?
            > 0)
    }

    pub async fn remove_port_forwards_to(
        &self,
        router: RouterId,
        computer: ComputerId,
    ) -> Result<()> {
        execute(
            &self.db.connection(),
            "DELETE FROM port_forwards WHERE router_id = ?1 AND port_id IN \
             (SELECT id FROM computer_ports WHERE computer_id = ?2)",
            params![router.0, computer.0],
        )
        .await?;

        Ok(())
    }

    pub async fn list_firewall_rules(&self, router: RouterId) -> Result<Vec<FirewallRule>> {
        Ok(fetch_all::<RuleRow>(
            &self.db.connection(),
            "SELECT allow, port, source, destination FROM router_firewall_rules WHERE router_id = ?1 ORDER BY id",
            params![router.0],
        )
        .await?
        .into_iter()
        .map(|row| row.0)
        .collect())
    }

    pub async fn insert_firewall_rule(&self, router: RouterId, rule: &FirewallRule) -> Result<()> {
        execute(
            &self.db.connection(),
            "INSERT INTO router_firewall_rules (router_id, allow, port, source, destination) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                router.0,
                rule.allow,
                rule.port,
                rule.source.as_deref(),
                rule.destination.as_deref(),
            ],
        )
        .await?;

        Ok(())
    }

    pub async fn clear_firewall(&self, router: RouterId) -> Result<()> {
        execute(
            &self.db.connection(),
            "DELETE FROM router_firewall_rules WHERE router_id = ?1",
            params![router.0],
        )
        .await?;

        Ok(())
    }
}
