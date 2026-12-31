use crate::ServiceId;

pub const LIBRARY_FOLDER: &str = "/lib";
pub const KERNEL_ROUTER_PATH: &str = "/lib/kernel_router.so";

#[must_use]
pub fn to_library_path(file_name: impl AsRef<str>) -> String {
    format!("{LIBRARY_FOLDER}/{}", file_name.as_ref())
}

define_enum! {
    pub enum Reward {
        Shell = 0,
        RandomFolder = 1,
        ChangePass = 2,
        Computer = 3,
        FirewallDisable = 4,
        OverrideSettings = 5,
        TrafficLightControl = 6,
    }
}

define_enum! {
    pub enum Requirement {
        Library = 0,
        NumberUsersRegister = 1,
        AnyActiveUser = 2,
        RootActiveUser = 3,
        LocalNetwork = 4,
        PortForward = 5,
        ConnGateway = 6,
        GuestActiveUser = 7,
        PathExist = 8,
    }
}

define_enum! {
    pub enum LibraryKind {
        Ssh = 0,
        Ftp = 1,
        Http = 2,
        Sql = 3,
        Smtp = 4,
        Cam = 5,
        Rshell = 6,
        Repository = 7,
        Blockchain = 8,
        Adb = 9,
        SmartAppliance = 10,
        KernelRouter = 11,
        AptClient = 12,
        Metaxploit = 13,
        Crypto = 14,
        KernelModule = 15,
        Init = 16,
        Net = 17,
        TrafficNet = 18,
    }
}

impl LibraryKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Init => "init",
            Self::KernelModule => "kernel_module",
            Self::Net => "net",
            Self::AptClient => "aptclient",
            Self::Crypto => "crypto",
            Self::Metaxploit => "metaxploit",
            Self::Blockchain => "blockchain",
            Self::KernelRouter => "kernel_router",
            Self::Ssh => "libssh",
            Self::Ftp => "libftp",
            Self::Http => "libhttp",
            Self::Sql => "libsql",
            Self::Smtp => "libsmtp",
            Self::Cam => "libcam",
            Self::Rshell => "librshell",
            Self::Repository => "librepository",
            Self::Adb => "libadb",
            Self::SmartAppliance => "libsmartappliance",
            Self::TrafficNet => "libtrafficnet",
        }
    }

    #[must_use]
    pub fn file_name(self) -> String {
        format!("{}.so", self.name())
    }

    #[must_use]
    pub fn from_file_name(file_name: &str) -> Option<Self> {
        let name = file_name.strip_suffix(".so")?;

        Self::ALL.iter().copied().find(|kind| kind.name() == name)
    }

    #[must_use]
    pub const fn is_remote(self) -> bool {
        self.code() <= Self::AptClient.code()
    }

    #[must_use]
    pub const fn role(self) -> LibraryRole {
        match self {
            Self::KernelRouter => LibraryRole::Router,
            _ => LibraryRole::Service,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRole {
    Service,
    Router,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryClass {
    Metaxploit,
    Crypto,
    AptClient,
    Blockchain,
    SmartAppliance,
    TrafficNet,
    Service(ServiceId),
}

impl LibraryClass {
    #[must_use]
    pub const fn from_kind(kind: LibraryKind) -> Option<Self> {
        Some(match kind {
            LibraryKind::Metaxploit => Self::Metaxploit,
            LibraryKind::Crypto => Self::Crypto,
            LibraryKind::AptClient => Self::AptClient,
            LibraryKind::Blockchain => Self::Blockchain,
            LibraryKind::SmartAppliance => Self::SmartAppliance,
            LibraryKind::TrafficNet => Self::TrafficNet,
            LibraryKind::Ssh => Self::Service(ServiceId::Ssh),
            LibraryKind::Ftp => Self::Service(ServiceId::Ftp),
            LibraryKind::Http => Self::Service(ServiceId::Http),
            LibraryKind::Rshell => Self::Service(ServiceId::Rshell),
            LibraryKind::Repository => Self::Service(ServiceId::Repository),
            _ => return None,
        })
    }
}
