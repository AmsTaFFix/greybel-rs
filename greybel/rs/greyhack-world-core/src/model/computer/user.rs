use greyhack_behaviour::{
    FileData, GUEST_USER, PASSWD_NAME, PermissionSet, ROOT_USER, format_passwd_content,
    hash_password,
};

use crate::model::{FileSystemDraft, NodeDraft, NodeId, PersonId};

/// Each user has a same-named group (`Computer.User`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    /// MD5, as stored in `/etc/passwd`.
    pub password_hash: String,
    pub password: String,
    pub groups: Vec<String>,
    pub deletable: bool,
    pub person: Option<PersonId>,
}

impl User {
    #[must_use]
    pub fn new(name: &str, password: &str) -> Self {
        Self {
            name: name.to_owned(),
            password_hash: hash_password(password),
            password: password.to_owned(),
            groups: vec![name.to_owned()],
            deletable: false,
            person: None,
        }
    }

    /// Present on every computer but omitted from its user list.
    #[must_use]
    pub fn new_guest() -> Self {
        Self {
            password_hash: String::new(),
            ..Self::new(GUEST_USER, "")
        }
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        self.name == ROOT_USER
    }

    pub fn add_group(&mut self, group: &str) {
        if !self.groups.iter().any(|group_name| group_name == group) {
            self.groups.push(group.to_owned());
        }
    }

    pub fn set_password(&mut self, password: &str) {
        password.clone_into(&mut self.password);
        self.password_hash = hash_password(password);
    }

    /// One `name:md5` line per user.
    #[must_use]
    pub fn format_passwd(users: &[User]) -> String {
        format_passwd_content(
            users
                .iter()
                .map(|user| (user.name.as_str(), user.password_hash.as_str())),
        )
    }

    /// Grey Hack `FileSystem.CrearPasswords` terminates every line; `Computer.GeneratePasswdFile` trims the final
    /// line break after account changes.
    #[must_use]
    pub fn format_initial_passwd(users: &[User]) -> String {
        let mut content = Self::format_passwd(users);

        if !users.is_empty() {
            content.push('\n');
        }

        content
    }

    #[must_use]
    pub fn is_passwd_reusable(data: Option<&FileData>, recreate: bool) -> bool {
        !recreate && !data.is_some_and(FileData::is_binary)
    }

    #[must_use]
    pub fn new_etc_folder<L>() -> NodeDraft<L> {
        NodeDraft::new_folder("etc", ROOT_USER, PermissionSet::from_folder_flag(true))
    }

    #[must_use]
    pub fn new_passwd_file<L>() -> NodeDraft<L> {
        NodeDraft::new_file(
            PASSWD_NAME,
            ROOT_USER,
            PermissionSet::from_folder_flag(false),
            FileData::from_text(""),
        )
    }

    #[must_use]
    pub fn create_home_folders<L>(
        owner: &str,
        folder_permissions: PermissionSet,
    ) -> Vec<NodeDraft<L>> {
        greyhack_behaviour::create_home_folders(folder_permissions)
            .into_iter()
            .map(|(name, permissions)| {
                let mut folder = NodeDraft::new_folder(name, owner, permissions);

                folder.timestamp = greyhack_behaviour::parse_date(greyhack_behaviour::START_DATE);

                folder
            })
            .collect()
    }

    pub fn add_home_folders<L>(
        fs: &mut FileSystemDraft<L>,
        folder: NodeId,
        owner: &str,
        folder_permissions: PermissionSet,
    ) {
        for node in Self::create_home_folders(owner, folder_permissions) {
            fs.add(folder, node);
        }
    }
}
