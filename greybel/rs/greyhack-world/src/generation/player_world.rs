use greyhack_behaviour::{
    DeviceKind, Gender, NetworkKind, Rng, Word, calculate_position_for_ip,
    create_main_router_address,
};
use greyhack_world_core::{
    ComputerId, Database, LanPlace, LayoutFailure, NetworkDraft, Person, PersonId, Result,
    WorldError,
};
use greyhack_world_creation::{
    DeviceLayout, RepositoryDraft, assign_player_libraries, generate_kernel_router,
};
use greyhack_world_libraries::RouterDraft;

use super::{PlayerOptions, WorldOptions, preset};
use crate::World;

async fn insert_custom_player_network(
    world: &World,
    player: &PlayerOptions,
    layout: &greyhack_world_creation::NetworkLayout,
) -> Result<()> {
    world.handle.world_mut().player_person = insert_player_person(world, player).await?;

    let mut layout = layout.clone();

    for node in &mut layout.nodes {
        if let DeviceLayout::Computer(draft) = &mut node.device
            && draft.is_player
        {
            for user in &mut draft.users {
                if user.name == player.user {
                    user.person = Some(world.handle.player_person());
                }
            }
        }
    }

    let (_, computer) = world
        .modules
        .creation
        .network_generation
        .add_network_layout(&layout)
        .await?;

    world.handle.world_mut().player =
        computer.ok_or_else(|| WorldError::Layout(LayoutFailure::NoPlayerComputer))?;
    world.commit().await?;

    Ok(())
}

async fn generate_player_network(
    world: &World,
    options: &WorldOptions,
    player: &PlayerOptions,
    player_rng: &mut Rng,
) -> Result<()> {
    let network = world
        .modules
        .core
        .networks
        .insert_network(&NetworkDraft {
            kind: NetworkKind::Residential,
            has_plan: false,
            public_ip: player.public_ip.clone(),
            domain: String::new(),
            contact: None,
            position: calculate_position_for_ip(&player.public_ip),
        })
        .await?;

    world
        .modules
        .libraries
        .updates
        .ensure_network_library_choices(network, &player.public_ip)
        .await?;

    let essid = Some(format!("{}_net", player.computer_name));
    let router_ip = create_main_router_address(0);
    let bssid = Some(player_rng.draw_mac());
    let wifi_password = Word::Password.generate(player_rng);
    let kernel = generate_kernel_router(player_rng);
    let root_password = Word::Password.generate(&mut Rng::derive_root_password_rng(
        options.seed,
        &player.public_ip,
    ));
    let computer = world
        .modules
        .creation
        .network_generation
        .generate_router_computer(
            &player.public_ip,
            DeviceKind::Router,
            &router_ip,
            &root_password,
            *kernel,
        );
    let router = world
        .modules
        .creation
        .network_generation
        .insert_router(
            &RouterDraft {
                essid,
                bssid,
                wifi_password,
                firewall_rules: Vec::new(),
                firewall_active: true,
                computer,
            },
            network,
            None,
        )
        .await?;

    world.handle.world_mut().player_person = insert_player_person(world, player).await?;

    let mut computer = preset::create_player_computer(player);

    assign_player_libraries(&mut computer, player_rng);
    world
        .modules
        .libraries
        .updates
        .apply_random_saved_libraries(&mut computer, player_rng)
        .await?;

    for user in &mut computer.users {
        if user.name == player.user {
            user.person = Some(world.handle.player_person());
        }
    }

    world.handle.world_mut().player = world
        .modules
        .libraries
        .libraries
        .insert_full_computer(
            &computer,
            network,
            &LanPlace::new_computer(router.computer(), router, &router_ip),
        )
        .await?;
    world.modules.libraries.check.ensure().await?;
    world.modules.economy.daily_upkeep.ensure_schedule().await?;
    world.commit().await?;

    Ok(())
}

pub(crate) async fn generate_player_world(options: &WorldOptions, db: Database) -> Result<World> {
    let mut rng = Rng::new(options.seed);
    let mut player_rng = rng.fork("player");
    let mut repo_rng = rng.fork("apt");
    let mut chain_rng = rng.fork("blockchain");
    let player = &options.player;
    let time = greyhack_behaviour::parse_date(&player.date);
    let world = World::from_database(db, options.seed, ComputerId(0), time);

    world.handle.world_mut().rng = rng;
    world.begin().await?;

    if player.network.is_none() {
        world
            .modules
            .libraries
            .versions
            .prepare_initial_versions()
            .await?;
    }

    let repository = RepositoryDraft::generate_default(&mut repo_rng)
        .store(&world.modules.libraries.generator)
        .await?;

    world
        .modules
        .services
        .apt
        .insert_repository(&repository)
        .await?;

    // New-game players have no currencies; sandbox defaults apply only outside mirrored worlds.
    if player.network.is_none() {
        for draft in greyhack_world_economy::generate_default_coins(&mut chain_rng, &player.date) {
            let coin = world
                .modules
                .economy
                .coins
                .insert_coin(&draft.coin, Some(&draft.password))
                .await?;

            for price in &draft.prices {
                world
                    .modules
                    .economy
                    .coins
                    .insert_price(coin, price)
                    .await?;
            }
        }
    }

    if let Some(bank_number) = &player.bank_number {
        world
            .modules
            .economy
            .bank
            .add_bank(bank_number, &player.password, player.bank_balance)
            .await?;
    }

    if let Some(mail_address) = &player.mail_address {
        world
            .modules
            .npcs
            .mail
            .add_player_mail(
                mail_address,
                player.mail_password.as_deref().unwrap_or(&player.password),
            )
            .await?;
    }

    if let Some(layout) = &player.network {
        insert_custom_player_network(&world, player, layout).await?;

        return Ok(world);
    }

    generate_player_network(&world, options, player, &mut player_rng).await?;

    Ok(world)
}

async fn insert_player_person(world: &World, player: &PlayerOptions) -> Result<PersonId> {
    let person = world
        .modules
        .core
        .computers
        .insert_person(&Person {
            id: PersonId(0),
            name: player.user.clone(),
            surname: String::new(),
            gender: Gender::Male,
        })
        .await?;

    world
        .modules
        .npcs
        .mail
        .set_mail_address(person, player.mail_address.as_deref())
        .await?;
    world
        .modules
        .economy
        .bank
        .set_bank_number(person, player.bank_number.as_deref())
        .await?;

    Ok(person)
}
