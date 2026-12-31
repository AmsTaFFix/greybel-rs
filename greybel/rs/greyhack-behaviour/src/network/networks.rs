use crate::{ServiceId, WorldSeed};

pub const KERNEL_ROUTER: &str = "kernel_router.so";
pub const MAX_NETWORK_COMPUTERS: u32 = 253;
pub const NET_SPEEDS: [u8; 5] = [3, 6, 12, 20, 25];
pub const DEFAULT_NET_SPEED: u8 = 6;

#[must_use]
pub fn calculate_flood_reboot_threshold(net_speed: u8, super_admin: bool) -> u32 {
    let threshold = u32::from(net_speed) * 3;

    if super_admin {
        threshold
    } else {
        (threshold * 3).div_ceil(4)
    }
}

const IP_KIND_LABEL: &str = "ip-type-v1";

const IP_NETWORK_KINDS: [NetworkKind; 16] = [
    NetworkKind::Police,
    NetworkKind::University,
    NetworkKind::Supermarket,
    NetworkKind::FastFood,
    NetworkKind::Garage,
    NetworkKind::MobileShop,
    NetworkKind::Hospital,
    NetworkKind::Bank,
    NetworkKind::Residential,
    NetworkKind::MailService,
    NetworkKind::HackShop,
    NetworkKind::ComputerShop,
    NetworkKind::NetServices,
    NetworkKind::HardwareManufacturer,
    NetworkKind::Neurobox,
    NetworkKind::CurrencyCreation,
];

#[must_use]
pub fn derive_kind_for_ip(seed: &WorldSeed, address: &str) -> NetworkKind {
    let ip = address.parse::<std::net::Ipv4Addr>().map_or(0, u32::from);
    let index = seed.depermute_u32(IP_KIND_LABEL, ip)
        % u32::try_from(IP_NETWORK_KINDS.len()).expect("value fits the target integer type");

    IP_NETWORK_KINDS[index as usize]
}

#[must_use]
pub fn calculate_position_for_ip(address: &str) -> [f32; 2] {
    let parts: Vec<f32> = address
        .split('.')
        .map(|part| part.parse::<f32>().unwrap_or(0.0) / 255.0)
        .collect();

    [
        parts.get(2).copied().unwrap_or(0.0),
        parts.get(3).copied().unwrap_or(0.0),
    ]
}

#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "CustomVector.Vector2.Distance casts Math.Sqrt's double result back to float"
)]
pub fn calculate_map_distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let x = a[0] - b[0];
    let y = a[1] - b[1];

    (f64::from(x).powi(2) + f64::from(y).powi(2)).sqrt() as f32
}

define_enum! {
    pub enum NetworkKind {
        Unknown = 0,
        Police = 1,
        University = 2,
        Supermarket = 3,
        FastFood = 4,
        Garage = 5,
        MobileShop = 6,
        Hospital = 7,
        Bank = 8,
        Residential = 9,
        MailService = 10,
        HackShop = 11,
        ComputerShop = 12,
        RentServer = 13,
        NetServices = 14,
        HardwareManufacturer = 15,
        Neurobox = 16,
        CurrencyCreation = 17,
        Ctf = 18,
    }
}

impl NetworkKind {
    pub const COMMON: [Self; 11] = [
        Self::Police,
        Self::University,
        Self::Supermarket,
        Self::FastFood,
        Self::Garage,
        Self::MobileShop,
        Self::Hospital,
        Self::Residential,
        Self::NetServices,
        Self::HardwareManufacturer,
        Self::CurrencyCreation,
    ];

    #[must_use]
    pub const fn is_player_network(self) -> bool {
        matches!(self, Self::RentServer | Self::Ctf | Self::Unknown)
    }

    #[must_use]
    pub const fn game_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Police => "Comisaria",
            Self::University => "Universidades",
            Self::Supermarket => "Supermercados",
            Self::FastFood => "FastFood",
            Self::Garage => "Taller",
            Self::MobileShop => "MobileShop",
            Self::Hospital => "Hospitales",
            Self::Bank => "Bancos",
            Self::Residential => "Particulares",
            Self::MailService => "MailServices",
            Self::HackShop => "HackShop",
            Self::ComputerShop => "TiendaInformatica",
            Self::RentServer => "RentServer",
            Self::NetServices => "NetServices",
            Self::HardwareManufacturer => "HardwareManufacturer",
            Self::Neurobox => "Neurobox",
            Self::CurrencyCreation => "CurrencyCreation",
            Self::Ctf => "CTF",
        }
    }

    #[must_use]
    pub fn from_game_name(name: &str) -> Option<Self> {
        Some(match name {
            "Unknown" => Self::Unknown,
            "Comisaria" => Self::Police,
            "Universidades" => Self::University,
            "Supermercados" => Self::Supermarket,
            "FastFood" => Self::FastFood,
            "Taller" => Self::Garage,
            "MobileShop" => Self::MobileShop,
            "Hospitales" => Self::Hospital,
            "Bancos" => Self::Bank,
            "Particulares" => Self::Residential,
            "MailServices" => Self::MailService,
            "HackShop" => Self::HackShop,
            "TiendaInformatica" => Self::ComputerShop,
            "RentServer" => Self::RentServer,
            "NetServices" => Self::NetServices,
            "HardwareManufacturer" => Self::HardwareManufacturer,
            "Neurobox" => Self::Neurobox,
            "CurrencyCreation" => Self::CurrencyCreation,
            "CTF" => Self::Ctf,
            _ => return None,
        })
    }

    /// Tuple: service, percentage chance (100 = always), port starts closed.
    #[must_use]
    pub fn public_services(self) -> Vec<(ServiceId, u8, bool)> {
        greyhack_world_assets::public_services(self.game_name())
            .iter()
            .filter_map(|entry| {
                ServiceId::from_code(i64::from(entry.service))
                    .map(|service| (service, entry.chance, entry.is_closed))
            })
            .collect()
    }
}

#[must_use]
pub const fn primary_services(kind: NetworkKind) -> &'static [&'static str] {
    match kind {
        NetworkKind::Police => &["ssh", "ftp", "http", "criminals", "employees"],
        NetworkKind::University => &["http", "employees", "students", "ftp", "ssh"],
        NetworkKind::Bank => &["bank_account", "http"],
        NetworkKind::MailService => &["ssh", "ftp", "smtp", "http", "employees"],
        NetworkKind::HackShop => &["http", "repository"],
        NetworkKind::ComputerShop | NetworkKind::NetServices | NetworkKind::CurrencyCreation => {
            &["http", "employees"]
        }
        NetworkKind::Supermarket => &["employees", "ssh"],
        NetworkKind::FastFood => &["http", "ssh", "employees"],
        NetworkKind::Garage | NetworkKind::MobileShop => &["ftp", "ssh", "employees"],
        NetworkKind::Hospital => &["employees", "ssh", "ftp"],
        NetworkKind::HardwareManufacturer => &["http", "employees", "ssh", "ftp"],
        NetworkKind::Neurobox => &["employees"],
        NetworkKind::Residential => &["ssh", "ftp"],
        NetworkKind::RentServer => &["ssh"],
        NetworkKind::Unknown | NetworkKind::Ctf => &[],
    }
}
