use crate::support::editor::Exit;
use crate::support::minor_codec::{MinorCodec, Point, Shape, Side};
use crate::support::{Harness, MAIN};

const LINE: &str = "create_line = function(values)
\tnumbers = []
\tstrings = []
\tfor value in values
\t\tnumbers.push(value[0])
\t\tstrings.push(value[1])
\tend for
\treturn char(27) + \"]gb;\" + [codec.MINOR, 0, values.len].join(\",\") + \"|\" + numbers.join(\",\") + \"|\" + strings.join(\"\") + char(7)
end function
";

fn run(minor: u16, program: &str) -> String {
    let codec = MinorCodec::generate(minor);
    let program = format!("#import codec from \"minors.src\"\n{LINE}{program}");
    let mut harness = Harness::new(&[(MAIN, program.as_str()), (MinorCodec::URI, codec.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(Exit::Completion), "{output}");

    output
}

fn to_body(line: &str) -> String {
    let body = &line["\u{1b}]gb;".len()..line.len() - 1];

    format!("\"{}\"", body.replace('"', "\"\""))
}

#[test]
fn should_encode_the_items_of_its_minor_in_greyscript_like_rust() {
    let cases = [
        (
            0,
            "codec.encode_dot(1, -2), codec.encode_mark(3, 4, codec.Side.Bottom)",
            vec![
                Shape::Dot {
                    at: Point { x: 1, y: -2, z: 7 },
                    size: 1,
                },
                Shape::Mark {
                    at: Point { x: 3, y: 4, z: 7 },
                    side: Side::Bottom,
                },
            ],
        ),
        (
            1,
            "codec.encode_dot(1, -2, -9, 5), codec.encode_mark(3, 4, 7, codec.Side.Left), codec.encode_ring(0, 0, 1, 16384)",
            vec![
                Shape::Dot {
                    at: Point { x: 1, y: -2, z: -9 },
                    size: 5,
                },
                Shape::Mark {
                    at: Point { x: 3, y: 4, z: 7 },
                    side: Side::Left,
                },
                Shape::Ring {
                    at: Point { x: 0, y: 0, z: 1 },
                    radius: 16384,
                },
            ],
        ),
    ];

    for (minor, calls, shapes) in cases {
        let output = run(minor, &format!("print(create_line([{calls}]))"));

        assert_eq!(
            output,
            MinorCodec::write_line(minor, &shapes),
            "minor {minor}"
        );
    }
}

#[test]
fn should_decode_the_items_of_its_minor_in_greyscript() {
    let report = MinorCodec::create_report();
    let lines = [0, 1].map(|minor| {
        to_body(&MinorCodec::write_line(
            minor,
            std::slice::from_ref(&report),
        ))
    });
    let program = format!(
        "for text in [{}, {}]
\treports = codec.decode_report(text)
\tif reports == null then
\t\tprint(\"null\")
\telse
\t\treport = reports[0]
\t\tnote = report.note
\t\tpoint = report.points[0]
\t\tvalues = [report.kind, note.title, note.side, note.is_wide, point.x, point.y]
\t\tif codec.MINOR > 0 then values = values + [note.heading, note.rank, note.count, note.tags.join(\"/\"), note.limit, point.z, report.level]
\t\tprint(values.join(\" \"))
\tend if
end for",
        lines[0], lines[1]
    );

    assert_eq!(run(0, &program), "status a~b 1 1 5 6\nnull");
    assert_eq!(
        run(1, &program),
        "null\nstatus a~b 1 1 5 6 head 9 4 x 5 -1 2"
    );
}
