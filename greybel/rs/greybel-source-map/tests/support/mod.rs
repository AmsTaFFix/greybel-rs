use greybel_source_map::Location;

pub fn create_location(source: &str, line: u32) -> Location<'_> {
    Location::new(source, line)
}
