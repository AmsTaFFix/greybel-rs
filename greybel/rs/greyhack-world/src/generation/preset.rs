use greyhack_behaviour::{ROOT_USER, START_DATE};
use greyhack_world_core::model::{STANDARD_DISK_MB, STANDARD_RAM_MB};
use greyhack_world_core::{Hardware, MinerHardware, NetCard, Part, User};
use greyhack_world_creation::{
    NetworkLayout, add_player_libraries, build_filesystem, create_system_processes,
};
use greyhack_world_libraries::ComputerDraft;

#[derive(Debug, Clone)]
pub struct PlayerOptions {
    pub user: String,
    pub password: String,
    pub computer_name: String,
    pub local_ip: String,
    pub public_ip: String,
    pub mail_address: Option<String>,
    pub mail_password: Option<String>,
    pub bank_number: Option<String>,
    pub bank_balance: f64,
    /// New-game players have only `crypto.so`; the defaults add libraries for testing sandbox exploits.
    pub libraries: Vec<String>,
    pub date: String,
    pub network: Option<NetworkLayout>,
}

impl Default for PlayerOptions {
    fn default() -> Self {
        Self {
            user: "test".to_owned(),
            password: "test".to_owned(),
            computer_name: "test".to_owned(),
            local_ip: "192.168.0.2".to_owned(),
            public_ip: "1.1.1.1".to_owned(),
            mail_address: Some("test@test.com".to_owned()),
            mail_password: None,
            bank_number: Some("test".to_owned()),
            bank_balance: 3000.0,
            libraries: ["metaxploit.so", "blockchain.so", "libssh.so"]
                .map(str::to_owned)
                .to_vec(),
            date: START_DATE.to_owned(),
            network: None,
        }
    }
}

pub(super) fn create_player_computer(options: &PlayerOptions) -> ComputerDraft {
    let mut computer = ComputerDraft::new(&options.computer_name, &options.local_ip);

    computer.is_player = true;

    computer.hardware = Hardware::new_standard(
        STANDARD_RAM_MB,
        STANDARD_DISK_MB,
        &MinerHardware::default(),
        vec![NetCard {
            part: Part::new("Atheros AR9271"),
            active: true,
            ..NetCard::new(true, true)
        }],
    );

    let mut player = User::new(&options.user, &options.password);

    // `PlayerComputer.CreatePlayer` adds the player user to the root group.
    player.add_group(ROOT_USER);
    computer.users = vec![User::new(ROOT_USER, &options.password), player];
    computer.processes = create_system_processes();
    build_filesystem(&mut computer);
    add_player_libraries(&mut computer, &options.user, &options.libraries);

    computer
}
