use super::object::Access;

#[derive(Debug, Clone)]
pub struct Session {
    pub(crate) shell: Access,
    pub user: String,
    pub current_path: String,
    pub launch_path: String,
    pub program_path: String,
}
