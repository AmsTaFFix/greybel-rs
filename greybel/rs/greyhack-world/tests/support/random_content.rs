use greyhack_behaviour::{FileKind, ROOT_USER};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::ComputerId;
use greyhack_world_creation::{ComputerOptions, NetworkOptions};

pub type FileEntry = (String, FileKind, String, String, String);

pub async fn random_files(world: &World, computer: ComputerId) -> Vec<FileEntry> {
    let mut files = Vec::new();

    for user in world
        .modules
        .core
        .computers
        .users
        .list_users(computer)
        .await
        .unwrap()
    {
        if user.name == ROOT_USER {
            continue;
        }

        let Some(home) = world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, &format!("/home/{}", user.name), false)
            .await
            .unwrap()
        else {
            continue;
        };

        for file in world
            .modules
            .core
            .files
            .lookup
            .list_files(&home)
            .await
            .unwrap()
        {
            let Some(data) = file.data() else {
                continue;
            };

            if matches!(
                data.kind,
                FileKind::ChatLog | FileKind::Pdf | FileKind::Image
            ) {
                files.push((
                    file.path.clone(),
                    data.kind,
                    file.owner.clone(),
                    file.group.clone(),
                    file.permissions.as_str().to_owned(),
                ));
            }
        }
    }

    files.sort_by(|a, b| a.0.cmp(&b.0));

    files
}

pub async fn generate_world_with_computers(computers: u32) -> (World, Vec<ComputerId>) {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let mut computer_ids = Vec::new();

    for _ in 0..computers {
        let router = world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                computers: Some(0),
                ..NetworkOptions::default()
            })
            .await
            .unwrap();

        computer_ids.push(
            world
                .modules
                .creation
                .network_generation
                .add_computer_to(router, &ComputerOptions::default())
                .await
                .unwrap()
                .unwrap(),
        );
    }

    (world, computer_ids)
}
