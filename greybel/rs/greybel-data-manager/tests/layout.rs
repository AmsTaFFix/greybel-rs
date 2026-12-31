use greybel_data_manager::DataManager;

#[test]
fn should_place_the_daemon_toolchains_and_worlds_in_the_root() {
    let manager = DataManager::new("/data/greybel");

    assert!(
        std::env::var_os(DataManager::WORLDS_VARIABLE).is_some()
            || manager.worlds_folder() == *"/data/greybel/worlds"
    );
    assert!(
        std::env::var_os(DataManager::TOOLCHAINS_VARIABLE).is_some()
            || manager.toolchains_folder() == *"/data/greybel/toolchains"
    );
    assert!(
        std::env::var_os(DataManager::DAEMON_FOLDER_VARIABLE).is_some()
            || manager.daemon_folder() == *"/data/greybel/daemon"
    );
}

#[test]
fn should_name_greybel_in_the_user_data_folder() {
    let manager = DataManager::locate().expect("the tests run with a home folder");

    assert!(manager.root().ends_with("greybel"));
}
