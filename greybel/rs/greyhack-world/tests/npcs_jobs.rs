use greyhack_behaviour::{
    DeviceKind, FileData, GUEST_USER, JobRole, NetworkKind, NpcSchedule, ROOT_USER, Rng,
};
use greyhack_world_npcs::{FireFailure, HireFailure};

use crate::support::npcs_jobs::{create_world_with_network, list_accounts, list_homes, public_ip};

#[tokio::test]
async fn should_give_a_police_networks_npcs_police_roles_an_admin_and_the_camera_credentials() {
    let (world, network) = create_world_with_network(NetworkKind::Police).await;

    let npcs = world.modules.npcs.npcs.npcs_in(network).await.unwrap();
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap();
    let credentials = world
        .modules
        .smart_devices
        .traffic
        .traffic_credentials(network)
        .await
        .unwrap()
        .unwrap();

    assert!(!npcs.is_empty());
    for npc in &npcs {
        if Some(npc.person) == admin {
            assert_eq!(npc.job_role, JobRole::Admin);
        } else {
            assert!(
                JobRole::list_available(true).contains(&npc.job_role),
                "{npc:?}"
            );
        }

        if let Some(plate) = &npc.license_plate {
            let address = public_ip(&world, network).await;

            assert_eq!(
                Some(plate),
                greyhack_behaviour::generate_license_plate(
                    world.handle.world().world_seed(),
                    &address,
                    &npc.user
                )
                .as_ref()
            );
            assert_eq!(
                greyhack_behaviour::decode_license_plate_address(
                    world.handle.world().world_seed(),
                    plate
                ),
                address
            );
        }
    }

    assert!(
        JobRole::POLICE.contains(&credentials.job_role) || Some(credentials.person) == admin,
        "{credentials:?}"
    );
}

#[tokio::test]
async fn should_log_a_fired_npc_out_for_good() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let at_work_time = (world.handle.time_seconds()..world.handle.time_seconds() + 7 * 86_400)
        .step_by(60)
        .find(|at| npc.schedule.is_in_work_block(*at))
        .expect("the NPC works this week");

    world
        .tick(at_work_time - world.handle.time_seconds())
        .await
        .unwrap();

    let online_at_work = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    world.tick(60).await.unwrap();

    let online_after_fire = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    world.tick(7 * 86_400).await.unwrap();

    let online_after_week = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap()
        .online;

    assert!(online_at_work);
    assert!(!online_after_fire);
    assert!(!online_after_week);
}

#[tokio::test]
async fn should_fire_an_npc_who_stays_alive_and_opens_their_position() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);

    let unknown_fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, "nobody")
        .await
        .unwrap();
    let fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    let npc_row = world
        .modules
        .npcs
        .npcs
        .npc(npc.person)
        .await
        .unwrap()
        .unwrap();
    let is_alive = npc_row.dead_at.is_none();
    let second_fire = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();
    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let vacancy_computer = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap()
        .computer;

    assert_eq!(unknown_fire_result, Some(Err(FireFailure::UnknownPerson)));
    assert_eq!(fire_result, Some(Ok(())));
    assert!(npc_row.is_fired);
    assert!(is_alive);
    assert_eq!(second_fire, Some(Err(FireFailure::Unavailable)));
    assert_eq!(vacancy_computer, npc.computer);
}

#[tokio::test]
async fn should_hire_an_npc_onto_an_open_position_who_cant_be_fired_for_a_month() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let role = npc.job_role;

    let police_hire_result = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, JobRole::Sergeant)
        .await
        .unwrap();
    let hire_without_vacancy = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, role)
        .await
        .unwrap();

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let npc_row = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap();
    let account = world
        .modules
        .core
        .computers
        .find_user(npc.computer, &npc_row.user)
        .await
        .unwrap();
    let recent_fire_result = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc_row.user)
        .await
        .unwrap();

    world.handle.world_mut().time_seconds += 31 * greyhack_behaviour::SECONDS_PER_DAY;

    let fire_after_month = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc_row.user)
        .await
        .unwrap();

    assert_eq!(police_hire_result, Some(Err(HireFailure::InvalidJob)));
    assert_eq!(
        hire_without_vacancy,
        Some(Err(HireFailure::NoVacancy(role)))
    );
    assert_eq!(npc_row.computer, npc.computer);
    assert_eq!(npc_row.job_role, role);
    assert!(account.is_some());
    assert_eq!(recent_fire_result, Some(Err(FireFailure::HiredRecently)));
    assert_eq!(fire_after_month, Some(Ok(())));
}

#[tokio::test]
async fn should_make_a_hired_admin_the_networks_admin() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();
    let user = world
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap()
        .user;

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, JobRole::Admin)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .npcs
            .npcs
            .network_admin_person(network)
            .await
            .unwrap(),
        Some(hire_person)
    );
}

#[tokio::test]
async fn should_hire_an_npc_in_place_of_the_fired_npc_of_the_role() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let mail_address = world
        .modules
        .npcs
        .mail
        .mail_address(npc.person)
        .await
        .unwrap()
        .unwrap();
    let accounts_before: Vec<String> = world
        .modules
        .core
        .computers
        .list_users(npc.computer)
        .await
        .unwrap()
        .into_iter()
        .map(|user| user.name)
        .collect();
    let account_index = accounts_before
        .iter()
        .position(|name| *name == npc.user)
        .unwrap();
    let has_phone = world
        .modules
        .npcs
        .npcs
        .has_smartphone(network, npc.person)
        .await
        .unwrap();

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let hire = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap();
    let accounts_after: Vec<String> = world
        .modules
        .core
        .computers
        .list_users(npc.computer)
        .await
        .unwrap()
        .into_iter()
        .map(|user| user.name)
        .collect();
    let phone_owners: Vec<_> = world
        .modules
        .core
        .computers
        .list_computers_in(network)
        .await
        .unwrap()
        .into_iter()
        .filter(|computer| computer.kind == DeviceKind::Smartphone)
        .filter_map(|computer| computer.npc_owner)
        .collect();
    let old_home = world
        .modules
        .core
        .files
        .lookup
        .find_folder(npc.computer, &format!("/home/{}", npc.user), false)
        .await
        .unwrap();
    let fire_after_hire = world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    assert!(has_phone);
    assert_eq!(accounts_after.len(), accounts_before.len());
    assert_eq!(accounts_after[account_index], hire.user);
    assert!(!accounts_after.contains(&npc.user));
    assert!(old_home.is_none());
    assert!(
        world
            .modules
            .npcs
            .npcs
            .npc(npc.person)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        world
            .modules
            .npcs
            .mail
            .mail_account(&mail_address)
            .await
            .unwrap()
            .is_none()
    );
    assert!(!phone_owners.contains(&npc.person));
    assert!(phone_owners.contains(&hire_person));
    assert_eq!(fire_after_hire, Some(Err(FireFailure::UnknownPerson)));
}

#[tokio::test]
async fn should_hire_onto_the_day_shift_when_only_an_unavailable_colleague_works_it() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let mut rng = Rng::new(7);

    for colleague in world.modules.npcs.npcs.npcs_on(npc.computer).await.unwrap() {
        let is_day_shift = colleague.person == npc.person;

        world
            .modules
            .npcs
            .schedules
            .set_npc_schedule(colleague.person, NpcSchedule::new(&mut rng, is_day_shift))
            .await
            .unwrap();
    }

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let hire = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap();

    assert!(hire.schedule.is_day_shift());
}

#[tokio::test]
async fn should_rebuild_a_hires_computer_as_generated_with_the_hire_in_the_fired_npcs_place() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);
    let accounts_before = list_accounts(&world, npc.computer).await;
    let account_index = accounts_before
        .iter()
        .position(|(name, _)| *name == npc.user)
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .write_file(
            npc.computer,
            "/root/notes.txt",
            FileData::from_text("player file"),
        )
        .await
        .unwrap();
    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let hire = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap();
    let accounts_after = list_accounts(&world, npc.computer).await;
    let mut homes = list_homes(&world, npc.computer).await;

    homes.retain(|home| home != GUEST_USER);

    let player_file = world
        .modules
        .core
        .files
        .lookup
        .find_file(npc.computer, "/root/notes.txt", false)
        .await
        .unwrap();
    let mut target_accounts = accounts_before.clone();

    target_accounts[account_index] = (hire.user.clone(), accounts_before[account_index].1.clone());

    assert_eq!(accounts_after, target_accounts);
    assert_eq!(
        homes,
        target_accounts
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| name != ROOT_USER)
            .collect::<Vec<_>>()
    );
    assert!(player_file.is_none());
}

#[tokio::test]
async fn should_keep_a_hire_in_place_when_the_network_is_restored() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let npc = world
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap()
        .remove(0);

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &npc.user)
        .await
        .unwrap();

    let hire_person = world
        .modules
        .npcs
        .jobs
        .hire_npc(&address, npc.job_role)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let accounts_after_hire = list_accounts(&world, npc.computer).await;

    let hire_user = world
        .modules
        .npcs
        .npcs
        .npc(hire_person)
        .await
        .unwrap()
        .unwrap()
        .user;
    let hire_home = world
        .modules
        .core
        .files
        .lookup
        .find_folder(npc.computer, &format!("/home/{hire_user}"), false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&hire_home)
        .await
        .unwrap();
    world
        .modules
        .creation
        .restores
        .restore_admin_network(npc.computer)
        .await
        .unwrap();

    let hire = world.modules.npcs.npcs.npc(hire_person).await.unwrap();

    assert!(hire.is_some());
    assert_eq!(
        list_accounts(&world, npc.computer).await,
        accounts_after_hire
    );
    assert!(list_homes(&world, npc.computer).await.contains(&hire_user));
}
