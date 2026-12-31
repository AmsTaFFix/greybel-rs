use greyhack_behaviour::{
    GUEST_USER, PASSWD_FOLDER, PASSWD_FOLDER_PERMISSIONS, PASSWD_PATH, PermissionSet, ROOT_USER,
    check_account_capacity, check_account_name,
};

use crate::systems::UserService;
use crate::{ComputerId, NodeDraft, NpcLookup, Result, User, UserFailure};

impl UserService {
    pub async fn list_users(&self, computer: ComputerId) -> Result<Vec<User>> {
        self.user_rows.list_users(computer).await
    }

    /// First non-root user, used by normal-user exploits.
    pub async fn find_normal_user(&self, computer: ComputerId) -> Result<Option<String>> {
        Ok(self
            .user_rows
            .list_users(computer)
            .await?
            .into_iter()
            .find(|user| user.name != ROOT_USER)
            .map(|user| user.name))
    }

    /// Non-player computers also require a living, employed NPC (`Computer.ValidateUserPass`).
    pub async fn check_login(
        &self,
        computer: ComputerId,
        user: &str,
        password: &str,
    ) -> Result<Login> {
        if !self.check_password(computer, user, password).await? {
            return Ok(Login::InvalidCredentials);
        }

        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(Login::InvalidCredentials);
        };

        if self.world.is_player(computer) || row.network_kind.is_player_network() {
            return Ok(Login::Valid);
        }

        let state = if user == ROOT_USER {
            match self
                .network_admins
                .find_network_admin_person(&self.world, row.network)
                .await?
            {
                Some(person) => {
                    self.npcs
                        .find_npc_state(&self.world, NpcLookup::Person(person))
                        .await?
                }
                None => None,
            }
        } else {
            self.npcs
                .find_npc_state(&self.world, NpcLookup::Account { computer, user })
                .await?
        };

        Ok(if state.is_some_and(|npc| npc.dead_or_fired) {
            Login::AccountInactive
        } else {
            Login::Valid
        })
    }

    pub async fn check_password(
        &self,
        computer: ComputerId,
        user: &str,
        password: &str,
    ) -> Result<bool> {
        Ok(self
            .user_rows
            .find_user(computer, user)
            .await?
            .is_some_and(|user| user.password == password))
    }

    pub async fn add_user(
        &self,
        computer: ComputerId,
        name: &str,
        password: &str,
    ) -> Result<Result<(), UserFailure>> {
        if let Err(refusal) = check_account_name(name) {
            return Ok(Err(refusal.into()));
        }

        if self.find_user(computer, name).await?.is_some() {
            return Ok(Err(UserFailure::ExistingUser(name.to_owned())));
        }

        if let Err(refusal) = check_account_capacity(self.user_rows.count_users(computer).await?) {
            return Ok(Err(refusal.into()));
        }

        let mut user = User::new(name, password);

        user.deletable = true;
        self.user_rows.insert_user(computer, &user).await?;
        self.add_home(computer, name).await?;
        self.write_passwd(computer, false).await?;

        Ok(Ok(()))
    }

    /// Grey Hack `NetworkLan.HireNpc`.
    pub async fn replace_user(
        &self,
        computer: ComputerId,
        previous: &str,
        name: &str,
        password: &str,
    ) -> Result<Result<(), UserFailure>> {
        if let Err(refusal) = check_account_name(name) {
            return Ok(Err(refusal.into()));
        }

        if self.find_user(computer, name).await?.is_some() {
            return Ok(Err(UserFailure::ExistingUser(name.to_owned())));
        }

        let mut user = User::new(name, password);

        user.deletable = true;

        if !self
            .user_rows
            .replace_user(computer, previous, &user)
            .await?
        {
            return self.add_user(computer, name, password).await;
        }

        self.remove_home(computer, previous).await?;
        self.add_home(computer, name).await?;
        self.write_passwd(computer, false).await?;

        Ok(Ok(()))
    }

    async fn add_home(&self, computer: ComputerId, name: &str) -> Result<()> {
        let Some(root) = self.files.lookup.find_root(computer).await? else {
            return Ok(());
        };
        let home = match self
            .files
            .lookup
            .find_folder(computer, "/home", true)
            .await?
        {
            Some(home) => home,
            None => {
                self.files
                    .changes
                    .add_node(
                        &root,
                        &NodeDraft::new_folder(
                            "home",
                            ROOT_USER,
                            PermissionSet::from_folder_flag(true),
                        ),
                    )
                    .await?
            }
        };
        let folder = self
            .files
            .changes
            .add_node(
                &home,
                &NodeDraft::new_folder(name, name, PermissionSet::from_folder_flag(true)),
            )
            .await?;

        for child in User::create_home_folders(name, PermissionSet::GROUP_FOLDER) {
            self.files.changes.add_node(&folder, &child).await?;
        }

        Ok(())
    }

    async fn remove_home(&self, computer: ComputerId, name: &str) -> Result<()> {
        let Some(home) = self
            .files
            .lookup
            .find_folder(computer, "/home", true)
            .await?
        else {
            return Ok(());
        };
        let folder = self
            .files
            .lookup
            .list_folders(&home)
            .await?
            .into_iter()
            .find(|folder| folder.name() == name);

        if let Some(folder) = folder {
            self.files.changes.remove_node(&folder).await?;
        }

        Ok(())
    }

    /// Grey Hack `DeleteUser`.
    pub async fn remove_user(
        &self,
        computer: ComputerId,
        name: &str,
        remove_home: bool,
    ) -> Result<bool> {
        if !self.user_rows.remove_user(computer, name).await? {
            return Ok(false);
        }

        if remove_home {
            self.remove_home(computer, name).await?;
        }

        self.write_passwd(computer, false).await?;

        Ok(true)
    }

    pub async fn set_password(
        &self,
        computer: ComputerId,
        name: &str,
        password: &str,
    ) -> Result<()> {
        let Some(mut user) = self.user_rows.find_user(computer, name).await? else {
            return Ok(());
        };

        user.set_password(password);
        self.user_rows.save_user(computer, &user).await?;

        self.write_passwd(computer, true).await
    }

    /// Creating the file sets `/` and `/etc` to `drwxr-xr-x` (`Computer.GeneratePasswdFile`).
    pub async fn write_passwd(&self, computer: ComputerId, recreate: bool) -> Result<()> {
        let users = self.user_rows.list_users(computer).await?;
        let content = User::format_passwd(&users);
        let passwd = self
            .files
            .lookup
            .find_file(computer, PASSWD_PATH, true)
            .await?;
        let mut file = match passwd {
            Some(file) if User::is_passwd_reusable(file.data(), recreate) => file,
            _ => {
                if let Some(file) = passwd {
                    self.files.changes.remove_node(&file).await?;
                }

                let Some(root) = self.files.lookup.find_root(computer).await? else {
                    return Ok(());
                };
                let etc = match self
                    .files
                    .lookup
                    .find_folder(computer, PASSWD_FOLDER, true)
                    .await?
                {
                    Some(etc) => etc,
                    None => {
                        self.files
                            .changes
                            .add_node(&root, &User::new_etc_folder())
                            .await?
                    }
                };

                self.files
                    .changes
                    .set_permissions(
                        &[&root, &etc],
                        PermissionSet::parse(PASSWD_FOLDER_PERMISSIONS).expect("valid permissions"),
                    )
                    .await?;

                self.files
                    .changes
                    .add_node(&etc, &User::new_passwd_file())
                    .await?
            }
        };

        if let Some(data) = file.data_mut() {
            data.set_content(&content);
        }

        file.timestamp = self.world.time_seconds();

        self.files.changes.save_node(&file).await
    }

    /// Includes the implicit `guest` account.
    pub async fn find_user(&self, computer: ComputerId, name: &str) -> Result<Option<User>> {
        if name == GUEST_USER {
            return Ok(Some(User::new_guest()));
        }

        self.user_rows.find_user(computer, name).await
    }

    pub async fn add_group(&self, computer: ComputerId, user: &str, group: &str) -> Result<bool> {
        self.user_rows.add_group(computer, user, group).await
    }

    pub async fn remove_group(
        &self,
        computer: ComputerId,
        user: &str,
        group: &str,
    ) -> Result<bool> {
        self.user_rows.remove_group(computer, user, group).await
    }

    /// Grey Hack `Database.AddPassword`.
    pub async fn register_password(&self, plain: &str) -> Result<String> {
        self.user_rows.register_password(plain).await
    }

    /// Grey Hack `decipher`.
    pub async fn find_password_of_hash(&self, hash: &str) -> Result<Option<String>> {
        self.user_rows.find_plain_password(hash).await
    }
}

/// Grey Hack `Computer.ValidateUserPass`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Login {
    Valid,
    InvalidCredentials,
    /// The account NPC is dead or fired.
    AccountInactive,
}
