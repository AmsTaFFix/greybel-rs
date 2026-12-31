use greyhack_behaviour::{PermissionSet, path};
use greyhack_world_libraries::{ComputerDraft, NodeDraft};
use mono_random::Random;

use super::RandomContent;

pub(crate) fn add_to_draft(computer: &mut ComputerDraft, seed: i32, neurobox: bool) {
    let users: Vec<String> = computer
        .users
        .iter()
        .map(|user| user.name.clone())
        .collect();
    let fs = &computer.filesystem;
    let content = RandomContent::draw(
        &mut Random::new(seed),
        &users,
        neurobox,
        &|user, name| {
            fs.find_folder(&path::home(user), false)
                .is_some_and(|home| fs.has_child(home, name))
        },
        &|_| false,
    );

    for file in content.files {
        let fs = &mut computer.filesystem;
        let Some(home) = fs.find_folder(&path::home(&file.user), false) else {
            continue;
        };

        fs.add(
            home,
            NodeDraft::new_file(
                &file.name,
                &file.user,
                PermissionSet::from_folder_flag(false),
                file.data,
            ),
        );
    }
}
