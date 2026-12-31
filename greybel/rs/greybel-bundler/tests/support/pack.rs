use greybel_bundler::{PackBundle, PackEntry, PackError, PackSelection};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_terminal_extension::{Command, CommandBatch, Point};
use greybel_test_support::future::poll_ready_output;

pub struct PackProject {
    pub provider: MemoryProvider,
}

impl PackProject {
    pub const NO_PIVOT: Point = Point { x: 0.0, y: 0.0 };
    pub const PALETTE: &str = "ff0000 00ff00\n0000ff 00000000 ffffff80";

    pub fn new() -> Self {
        let mut provider = MemoryProvider::new();

        provider.insert("/project/art/palette.txt", Self::PALETTE);

        Self { provider }
    }

    pub fn add_image(&mut self, path: &str, width: u32, height: u32, pixels: &[[u8; 4]]) {
        self.add_offset_image(path, width, height, pixels, None);
    }

    pub fn add_offset_image(
        &mut self,
        path: &str,
        width: u32,
        height: u32,
        pixels: &[[u8; 4]],
        offset: Option<[i32; 2]>,
    ) {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder.write_header().expect("a PNG header");

        if let Some([x, y]) = offset {
            writer
                .write_chunk(
                    png::chunk::ChunkType(*b"grAb"),
                    &[x.to_be_bytes(), y.to_be_bytes()].concat(),
                )
                .expect("the grAb chunk");
        }

        writer
            .write_image_data(&pixels.concat())
            .expect("the PNG pixels");
        writer.finish().expect("a PNG");
        self.provider
            .insert_bytes(&format!("/project/{path}"), bytes);
    }

    pub fn create_entry(level: u8) -> PackEntry {
        PackEntry {
            files: vec!["art/*.png".to_owned()],
            palette: "art/palette.txt".to_owned(),
            output: "art.pak".to_owned(),
            module: "src/art.src".to_owned(),
            level,
        }
    }

    pub fn pack(&self, entry: PackEntry) -> Result<PackBundle, PackError> {
        self.pack_entries(vec![entry])
    }

    pub fn pack_entries(&self, entries: Vec<PackEntry>) -> Result<PackBundle, PackError> {
        let selection = PackSelection { entries };

        poll_ready_output(selection.collect(&Uri::memory("/project"), &self.provider, &[]))
    }

    pub fn read_commands(bundle: &PackBundle) -> Vec<Command> {
        bundle
            .parts
            .iter()
            .flat_map(|part| Self::read_part_commands(&part.content))
            .collect()
    }

    pub fn read_part_commands(content: &str) -> Vec<Command> {
        content
            .split('\n')
            .flat_map(|line| CommandBatch::read_commands(line).expect("a command line"))
            .map(|command| command.expect("a valid command"))
            .collect()
    }
}
