use std::rc::Rc;

use greyhack_world_modules::Dep;

use crate::storage::{ComputerRepository, UserRepository};
use crate::{FileSystemService, WorldRef};

pub mod accounts;
pub mod network_admin_lookup;
pub mod npc_state;
pub mod script_accounts;
pub mod sessions;

pub struct UserService {
    pub(crate) world: WorldRef,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) user_rows: Rc<UserRepository>,
    pub(crate) files: Dep<FileSystemService>,
    pub network_admins: Dep<dyn crate::NetworkAdminLookup>,
    pub npcs: Dep<dyn crate::NpcState>,
}

impl UserService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        user_rows: Rc<UserRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            computer_rows,
            user_rows,
            files: registry.request(),
            network_admins: registry.request(),
            npcs: registry.request(),
        }
    }
}
