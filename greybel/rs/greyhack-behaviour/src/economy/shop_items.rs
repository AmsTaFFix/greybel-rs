use crate::{LibraryKind, NetworkKind};

const HACK_SHOP_PROGRAMS: &[(&str, u32)] = &[
    ("AdminMonitor.exe", 15),
    ("decipher", 0),
    ("scanlib", 45),
    ("scanrouter", 0),
    ("sniffer", 25),
    ("rshell-server", 50),
    ("rshell-interface", 85),
];
const COMPUTER_SHOP_PROGRAMS: &[(&str, u32)] = &[
    ("nmap", 0),
    ("smtp-user-list", 0),
    ("ssh-server", 0),
    ("http-server", 0),
    ("ftp-server", 0),
    ("repository-server", 0),
    ("wallet", 0),
    ("Stocks.exe", 0),
    ("News.exe", 0),
    ("ExploitReport.exe", 0),
    ("HiringManager.exe", 0),
    ("ConfigCompany.exe", 0),
];
const NET_SERVICES_PROGRAMS: &[(&str, u32)] = &[("ConfigLan.exe", 0)];

pub const HACK_SHOP_LIBRARIES: [LibraryKind; 3] = [
    LibraryKind::Metaxploit,
    LibraryKind::Crypto,
    LibraryKind::Rshell,
];

#[must_use]
pub const fn shop_programs(kind: NetworkKind) -> Option<&'static [(&'static str, u32)]> {
    match kind {
        NetworkKind::HackShop => Some(HACK_SHOP_PROGRAMS),
        NetworkKind::ComputerShop => Some(COMPUTER_SHOP_PROGRAMS),
        NetworkKind::NetServices => Some(NET_SERVICES_PROGRAMS),
        _ => None,
    }
}

/// The game strips extensions before or after uppercasing depending on the shop; both agree for lowercase `.exe`.
#[must_use]
pub fn create_detail_key(name: &str) -> String {
    format!(
        "{}_DETAIL",
        name.replace(".exe", "").replace(".so", "").to_uppercase()
    )
}
