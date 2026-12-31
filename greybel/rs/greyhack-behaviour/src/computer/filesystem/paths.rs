use crate::computer::permissions::PermissionSet;
use crate::path;

pub const PASSWD_FOLDER: &str = "/etc";
pub const PASSWD_FOLDER_PERMISSIONS: &str = "drwxr-xr-x";
const HOME_FOLDERS: [&str; 3] = ["Desktop", "Downloads", "Config"];
const TRASH_FOLDER: &str = ".Trash";
pub const PASSWD_NAME: &str = "passwd";
pub const PASSWD_PATH: &str = "/etc/passwd";
pub const BASH_PATH: &str = "/bin/bash";
pub const DOWNLOADS_PATH: &str = "/Public/htdocs/downloads";
pub const WEBSITE_PATH: &str = "/Public/htdocs/website.html";

#[must_use]
pub fn mail_config_path(user: &str) -> String {
    format!("{}/Config/Mail.txt", path::home(user))
}

#[must_use]
pub fn bank_config_path(user: &str) -> String {
    format!("{}/Config/Bank.txt", path::home(user))
}

#[must_use]
pub fn create_home_folders(
    folder_permissions: PermissionSet,
) -> [(&'static str, PermissionSet); 4] {
    let [desktop, downloads, config] = HOME_FOLDERS;
    let config_permissions = if folder_permissions == PermissionSet::OPEN_FOLDER {
        PermissionSet::OPEN_FOLDER
    } else {
        PermissionSet::HOME_FOLDER
    };

    [
        (desktop, folder_permissions),
        (downloads, folder_permissions),
        (config, config_permissions),
        (TRASH_FOLDER, PermissionSet::PRIVATE_FOLDER),
    ]
}
