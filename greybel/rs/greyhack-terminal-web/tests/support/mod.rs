pub mod meshes;
pub mod service;

pub fn create_output(count: usize) -> String {
    (0..count)
        .map(|index| format!("<color=#ff0000>line</color> {index}"))
        .collect::<Vec<_>>()
        .join("\n")
}
