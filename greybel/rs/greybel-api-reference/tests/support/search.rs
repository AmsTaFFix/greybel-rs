use super::reader::MemberPath;

pub fn create_member_path(owner: &str, name: &str) -> MemberPath {
    MemberPath {
        owner: owner.into(),
        name: name.into(),
    }
}
