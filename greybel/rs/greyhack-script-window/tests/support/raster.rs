use greyhack_script_window::{HitPart, WindowHost};

pub fn find_region(host: &WindowHost, part: &HitPart) -> [f32; 2] {
    let region = host
        .window()
        .expect("the window")
        .display_list()
        .regions
        .into_iter()
        .rev()
        .find(|region| region.part == *part)
        .expect("the region");

    [
        region.rect.x + region.rect.width / 2.0,
        region.rect.y + region.rect.height / 2.0,
    ]
}

pub fn widget(id: &str) -> HitPart {
    HitPart::Widget { id: id.to_owned() }
}
