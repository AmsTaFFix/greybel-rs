use greyhack_world_core::{Router, RouterId};

pub fn id(router: Option<Router>) -> Option<RouterId> {
    router.map(|router| router.id)
}
