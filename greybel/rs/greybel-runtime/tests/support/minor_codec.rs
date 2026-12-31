use std::path::Path;

use greybel_terminal_extension::Batch;
use typecast_core::Encode;
use typecast_termbase::{Termbase, TermbaseWriter};
use typecast_termbase_greyscript::GreyScriptCodec;
use typecast_termbase_layout::TermbaseLayout;
use typedef_schema::{Schema, VersionHistory};

pub use crate::bindings::minors::*;

pub struct MinorCodec;

impl MinorCodec {
    pub const URI: &str = "file:///project/minors.src";

    pub fn generate(minor: u16) -> String {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minors");
        let history = VersionHistory::<Schema>::load(&folder).expect("the fixture loads");
        let version = history.latest().expect("a version");
        let layout = TermbaseLayout::new(&version.definition, &version.additions)
            .expect("the fixture has a termbase layout");
        let code = GreyScriptCodec::new(&layout, minor)
            .generate(&["Shape"], &["Report"])
            .expect("the fixture has only GreyScript-encodable items");

        format!("#import termbase from \"greybel:termbase\"\n{code}")
    }

    pub fn write_line<T: Encode<Termbase>>(minor: u16, values: &[T]) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(minor);

        for value in values {
            value
                .encode(&mut writer)
                .expect("the value has the minor's items");
        }

        Batch::write(
            minor,
            &[0, values.len() as u64],
            writer.values(),
            writer.buffer(),
        )
    }

    pub fn create_report() -> Report {
        Report::Status {
            note: Note {
                title: "a~b".to_owned(),
                side: Side::Bottom,
                is_wide: true,
                heading: "head".to_owned(),
                rank: 9,
                count: 4,
                tags: vec!["x".to_owned()],
                limit: Some(5),
            },
            points: vec![Point { x: 5, y: 6, z: -1 }],
            level: Side::Left,
        }
    }
}
