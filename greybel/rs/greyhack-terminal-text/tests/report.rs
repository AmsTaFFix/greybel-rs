use std::fmt::Write as _;

use greyhack_terminal_text::{LineSplitRule, OverlapExemption, TerminalReport};

use crate::support::report::create_report;

#[test]
fn should_list_the_styles_of_lines_with_markup() {
    let report = create_report(
        &[
            "plain line",
            "<color=#FF0000><b>Error:</b></color> file missing",
            "aaa<pos=0>bbb",
            "<mark=#00FF0080><u>marked</u></mark> <sprite=0> <align=center>mid",
        ],
        600.0,
    );

    let styles = report.styles();

    assert_eq!(
        styles,
        "Unlisted lines are plain #00F0DD at 16.5px. Runs are separated by `|`: quoted text with the styles that differ from plain text, and layout tags where they start (`line-height=14px`) and end (`/line-height`).\n\
         2: \"Error:\" #FF0000 bold | \" file missing\"\n\
         3: \"aaa\" | pos=0px | \"bbb\"\n\
         4: \"marked\" underline mark=#00FF0080 | \" \" | sprite=0 | \" \" | align=center | \"mid\""
    );
}

#[test]
fn should_note_literal_tags_and_size_caps() {
    let report = create_report(&["<colr=red>typo</colr> and <size=80>huge</size>"], 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        [
            "Line 1: TextMesh Pro shows `<colr=red>` as text.",
            "Line 1: TextMesh Pro shows `</colr>` as text.",
            "Line 1: `<size=80>` size 80; Grey Hack size cap 60.",
        ]
    );
}

#[test]
fn should_collapse_notes_on_consecutive_lines() {
    let lines = [
        "ab<pos=0>cd<br><colr=red><size=80>x",
        "ab<pos=0>cd<br><colr=red><size=80>x",
        "ab<pos=0>cd<br><colr=red><size=80>x",
    ];
    let report = create_report(&lines, 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        [
            "Lines 1 to 3: 'c' over 'a'; overlapping glyph pairs 2.",
            "Lines 1 to 3: TextMesh Pro shows `<colr=red>` as text.",
            "Lines 1 to 3: `<size=80>` size 80; Grey Hack size cap 60.",
        ]
    );
}

#[test]
fn should_join_equal_notes_on_separate_lines() {
    let lines = [
        "<colr=red>x",
        "plain",
        "<colr=red>x",
        "<colr=red>x",
        "plain",
        "<colr=red>x",
    ];
    let report = create_report(&lines, 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        ["Lines 1, 3 to 4, 6: TextMesh Pro shows `<colr=red>` as text."]
    );
}

#[test]
fn should_note_only_characters_from_unavailable_fonts() {
    let report = create_report(&["Ａ", "龘", "龘", "😀", "<#fff>龘</color>"], 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        [
            "Lines 2 to 3, 5: '龘' is drawn by Grey Hack from a font the simulator doesn't include; the simulator shows '?'."
        ]
    );
}

#[test]
fn should_explain_glyphs_over_other_terminal_lines_once() {
    let lines = [
        "<#a00>██████████",
        "<line-height=10px><#00a>██████████<br><pos=0px><voffset=30px><#f0f>RAISED",
        "<#a00>██████████",
        "<line-height=10px><#00a>██████████<br><pos=0px><voffset=30px><#0f0>LIFTED",
    ];
    let diagnostics = create_report(&lines, 600.0).diagnostics();
    let explanation_count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.contains("Grey Hack stacks separate terminal lines"))
        .count();
    let overlap_count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.contains(": glyphs over line"))
        .count();

    assert_eq!(explanation_count, 1, "{diagnostics:?}");
    assert_eq!(overlap_count, 2, "{diagnostics:?}");
}

#[test]
fn should_note_text_raised_over_an_earlier_terminal_line() {
    let lines = [
        "<#a00>██████████",
        "<line-height=10px><#00a>██████████<br><pos=0px><voffset=30px><#f0f>RAISED",
    ];
    let report = create_report(&lines, 600.0);

    let diagnostics = report.diagnostics();

    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .starts_with("Line 2: glyphs over line 1; overlapping glyph pairs ")),
        "{diagnostics:?}"
    );
    assert!(
        create_report(&lines, 600.0)
            .with_overlap_exemption(OverlapExemption::All)
            .diagnostics()
            .iter()
            .all(|diagnostic| !diagnostic.contains("glyphs over line")),
    );
}

#[test]
fn should_not_note_transparent_glyphs_raised_over_an_earlier_terminal_line() {
    let lines = [
        "<#a00>██████████",
        "<line-height=10px><#00a>██████████<br><pos=0px><voffset=30px><alpha=#00><mark=#00000000>RAISED",
    ];
    let report = create_report(&lines, 600.0);

    let diagnostics = report.diagnostics();

    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.contains("glyphs over line")),
        "{diagnostics:?}"
    );
}

#[test]
fn should_not_note_block_rows_that_meet_between_terminal_lines() {
    let lines = [
        "<line-height=12px>████████<br>████████",
        "<line-height=12px>████████<br>████████",
    ];
    let report = create_report(&lines, 600.0);

    let diagnostics = report.diagnostics();

    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.contains("glyphs over line")),
        "{diagnostics:?}"
    );
}

#[test]
fn should_list_each_printed_line_in_one_row() {
    let report = create_report(&["<b>bold</b>", "one<br>two"], 600.0);

    assert_eq!(
        report.line_table(),
        "Printed line: visible characters (of 256), tag characters (of 2048), terminal lines, rows, height. \
         Diagnostics number terminal lines, which Grey Hack makes by splitting long printed lines.\n\
         1: 4 visible, 7 tags, 1 terminal lines, 1 rows, 24 px\n\
         2: 6 visible, 4 tags, 1 terminal lines, 2 rows, 42.27 px"
    );
}

#[test]
fn should_not_note_rows_made_only_with_explicit_breaks() {
    let report = create_report(&["first<br>second"], 600.0);

    let diagnostics = report.diagnostics();

    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn should_distinguish_explicit_rows_from_width_wraps() {
    let line = format!("first<br>{}", "word ".repeat(80));
    let report = create_report(&[&line], 600.0);

    let diagnostics = report.diagnostics();

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.contains("explicit row breaks 1") && diagnostic.contains("wraps 1")
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn should_report_per_line_geometry() {
    let report = create_report(&["<size=8><line-height=8px>row<br>row", "plain"], 600.0);

    let geometry = report.geometry();

    assert_eq!(
        geometry,
        "Top is the viewport y at the current scroll position; heights include Grey Hack's 24 px minimum. Each row lists its layout top, baseline and the drawn bounds of its glyphs and marks.\n\
         1: top=10px height=24px rows=2 drawn height=19.55px visible characters=6 tag characters=29\n  row 1: top=12.59px baseline=20.47px drawn top=16.25px bottom=20.81px\n  row 2: top=21.34px baseline=29.22px drawn top=24.99px bottom=29.55px\n\
         2: top=34.01px height=24px rows=1 drawn height=21.75px visible characters=5 tag characters=0\n  row 1: top=35.62px baseline=51.88px drawn top=39.58px bottom=55.76px"
    );
}

#[test]
fn should_report_rows_with_negative_line_heights_without_negative_height_diagnostics() {
    let report = create_report(&["<size=12><line-height=-28px>one<br>two"], 600.0);

    let geometry = report.geometry();
    let diagnostics = report.diagnostics();

    assert!(
        geometry.contains("row 1: top=28.08px baseline=39.9px drawn top=33.56px bottom=40.4px"),
        "{geometry}"
    );
    assert!(
        geometry.contains("row 2: top=0.82px baseline=12.64px drawn top=4.57px bottom=13.14px"),
        "{geometry}"
    );
    assert!(geometry.contains("baseline="), "{geometry}");
    assert!(geometry.contains("drawn top="), "{geometry}");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.contains("actual height")
                && !diagnostic.contains("window overflow true")),
        "{diagnostics:?}"
    );
}

#[test]
fn should_use_drawn_bounds_and_character_counts_in_geometry() {
    let report = create_report(&["<b>ab</b>"], 600.0);

    let geometry = report.geometry();

    assert!(geometry.contains("drawn height=18.56px"), "{geometry}");
    assert!(
        geometry.contains("visible characters=2 tag characters=7"),
        "{geometry}"
    );
}

#[test]
fn should_note_block_glyphs_reaching_into_the_next_row() {
    let report = create_report(
        &[
            "<size=6.362><line-height=7.26px>█<br>█",
            "<size=12><line-height=-28px>one<br>two",
        ],
        600.0,
    );

    let geometry = report.geometry();
    let rows: Vec<&str> = geometry
        .lines()
        .filter(|line| line.trim_start().starts_with("row "))
        .collect();

    assert!(
        rows[0].ends_with("(glyphs reach 1.02px into the next row)"),
        "{geometry}"
    );
    assert!(!rows[2].contains("into the next row"), "{geometry}");
}

#[test]
fn should_not_report_a_gap_covered_by_tall_glyphs() {
    let report = create_report(&["<size=8><line-height=6.1px>█<br>█<br>█"], 600.0);

    let summary = report.summary();
    let geometry = report.geometry();

    assert!(!summary.contains("gap"), "{summary}");
    assert!(geometry.contains("height=24px rows=3"), "{geometry}");
    assert!(geometry.contains("drawn height=25.16px"), "{geometry}");
}

#[test]
fn should_not_report_excess_height_for_dense_rows_that_fit_the_layout() {
    let report = create_report(&["<size=6.362><line-height=7.26px>█<br>█<br>█"], 600.0);

    let diagnostics = report.diagnostics();

    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.contains("actual height")),
        "{diagnostics:?}"
    );
}

#[test]
fn should_note_extra_height_from_vertical_offsets_and_window_overflow() {
    let line = "<size=8><line-height=8px><voffset=12px>row<br>row";
    let report = create_report(&[line], 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        ["Line 1: vertical offsets add 6.82 px; height 30.82 px, 24 px without them.",]
    );

    let report = create_report(&[line; 4], 80.0);

    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.contains("the added height scrolls the window")),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn should_not_report_height_for_an_overlay_raised_into_earlier_lines() {
    let rows = "<size=9.5><line-height=11.26px>██<br>▓▓";

    for offset in ["141px", "526px"] {
        let overlay = format!("<size=10><line-height=10px> <br><voffset={offset}>LABEL</voffset>");
        let mut lines = vec![rows; 22];

        lines.push(&overlay);

        let report = create_report(&lines, 600.0);
        let diagnostics = report.diagnostics();

        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| !diagnostic.contains("vertical offsets add")),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn should_leave_out_gap_hints_of_offset_overlays_when_overlaps_are_ignored() {
    let overlay = "<size=10><line-height=10px> <br><voffset=141px>LABEL</voffset>";
    let report =
        create_report(&["text", overlay], 600.0).with_overlap_exemption(OverlapExemption::All);

    let summary = report.summary();

    assert!(summary.contains("Line 1: drawn height"), "{summary}");
    assert!(!summary.contains("Line 2:"), "{summary}");
}

#[test]
fn should_leave_out_overlaps_of_exempt_lines_only() {
    let lines = ["aaa<pos=0>bbb", "ccc<pos=0>ddd", "eee<pos=0>fff"];
    let report = create_report(&lines, 600.0)
        .with_overlap_exemption(OverlapExemption::Lines(vec![1..=1, 3..=3]));

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        ["Line 2: 'd' over 'c'; overlapping glyph pairs 3."]
    );
}

#[test]
fn should_note_overlapping_glyphs_and_text_past_the_edge() {
    let report = create_report(&["aaa<pos=0>bbb", "<pos=1200>gone"], 600.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics,
        [
            "Line 1: 'b' over 'a'; overlapping glyph pairs 3.",
            "Line 2: row count 2; wraps 1.",
            "Line 2: right edge overflow 230 px.",
        ]
    );
}

#[test]
fn should_note_split_lines_and_lines_out_of_view() {
    let long = "word ".repeat(60);
    let mut lines = vec![long.as_str()];
    let rows: Vec<String> = (0..30).map(|row| format!("row {row}")).collect();

    lines.extend(rows.iter().map(String::as_str));

    let report = create_report(&lines, 300.0);

    let diagnostics = report.diagnostics();

    assert_eq!(
        diagnostics[..2],
        [
            "The 1000 × 300 window shows lines 20–32 of 32; the others are scrolled out of view.",
            "Terminal lines 1–2 are printed line 1 of 300 characters, split by Grey Hack's line length limit.",
        ]
    );
}

#[test]
fn should_measure_printed_lines_before_the_split() {
    let tagged = "<color=#FF0000>x</color>".repeat(100);
    let report = create_report(&[&tagged], 600.0);

    let summary = report.summary();

    assert!(
        summary.starts_with(
            "1 printed lines, shown as 14 terminal lines in 14 rows. The widest printed line has 100 visible \
             characters (39% of the 256 allowed before Grey Hack splits a line); the most tag characters in one \
             printed line are 2300 (112% of the 2048 allowed before Grey Hack splits a line)"
        ),
        "{summary}"
    );
}

#[test]
fn should_note_tags_without_a_layout() {
    let lines = ["ok".to_owned(), "<colr=red>x".to_owned()];

    let diagnostics = TerminalReport::tag_diagnostics(&lines, LineSplitRule::Game);

    assert_eq!(
        diagnostics,
        ["Line 2: TextMesh Pro shows `<colr=red>` as text."]
    );
}

#[test]
fn should_shorten_lines_of_many_runs() {
    let line = (0..20).fold(String::new(), |mut line, index| {
        let _ = write!(line, "<color=#{:02X}0000>x</color>", index * 10);

        line
    });
    let report = create_report(&[&line], 600.0);

    let styles = report.styles();

    assert!(
        styles.ends_with("\"x\" #6E0000 | ... and 8 more runs"),
        "{styles}"
    );
}

#[test]
fn should_count_lines_rows_and_characters() {
    let report = create_report(
        &[
            "<color=red>ab</color>",
            "<size=8><line-height=8px>row<br>row",
        ],
        600.0,
    );

    let summary = report.summary();

    assert_eq!(
        summary,
        "2 printed lines, shown as 2 terminal lines in 3 rows. The widest printed line has 6 visible characters \
         (2% of the 256 allowed before Grey Hack splits a line); the most tag characters in one printed line are 29 \
         (1% of the 2048 allowed before Grey Hack splits a line); 56 characters in total.\n\
         Line 1: drawn height 18.56 px; Grey Hack minimum line height 24 px; gap 5.44 px; fill row count 2 at \
         row height 20.78 px, each with a visible character.\n\
         Line 2: drawn height 19.55 px; Grey Hack minimum line height 24 px; gap 4.45 px; fill row count 3 at row \
         height 8 px, each with a visible character."
    );
}

#[test]
fn should_summarize_gaps_below_short_printed_lines() {
    let lines: Vec<String> = (0..22)
        .map(|_| "<size=8><line-height=7px>row<br>row".to_owned())
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let report = create_report(&refs, 600.0);

    let summary = report.summary();

    assert!(
        summary.ends_with(
            "\nLines 1 to 22: drawn height 19.05 px; Grey Hack minimum line height 24 px; gap 4.95 px; fill row count \
             3 at row height 7 px, each with a visible character."
        ),
        "{summary}"
    );
}

#[test]
fn should_leave_out_gap_hints_for_negative_height_overlays_on_request() {
    let overlay = "<size=8><line-height=8px>aa<br><line-height=-8px>bb";
    let regular = "<size=8><line-height=8px>aa<br>bb";
    let report = create_report(&[overlay, regular], 600.0);
    let overlay_report =
        create_report(&[overlay, regular], 600.0).with_overlap_exemption(OverlapExemption::All);

    let summary = report.summary();
    let overlay_summary = overlay_report.summary();

    assert!(summary.contains("Line 1: drawn height"), "{summary}");
    assert!(
        !overlay_summary.contains("Line 1: drawn height"),
        "{overlay_summary}"
    );
    assert!(
        overlay_summary.contains("Line 2: drawn height"),
        "{overlay_summary}"
    );
}

#[test]
fn should_not_report_blocks_that_overlap_to_close_their_seams() {
    let seam =
        create_report(&["<size=6.52><scale=2.91><cspace=-2.5px>████████"], 600.0).diagnostics();
    let letters =
        create_report(&["<size=6.52><scale=2.91><cspace=-6px>bbbbbbbb"], 600.0).diagnostics();
    let overlay =
        create_report(&["<size=6.52><scale=2.91><cspace=-6px>████████"], 600.0).diagnostics();

    assert_eq!(seam, Vec::<String>::new());
    assert_eq!(
        letters,
        ["Line 1: 'b' over 'b'; overlapping glyph pairs 7."]
    );
    assert_eq!(
        overlay,
        ["Line 1: '█' over '█'; overlapping glyph pairs 7."]
    );
}

#[test]
fn should_not_report_glyphs_that_voffset_moves_apart() {
    let apart =
        create_report(&["<voffset=200px>HELLO<pos=0><voffset=-200px>WORLD"], 600.0).diagnostics();
    let together =
        create_report(&["<voffset=2px>HELLO<pos=0><voffset=0px>WORLD"], 600.0).diagnostics();

    assert!(
        apart.iter().all(|note| !note.contains(" over ")),
        "{apart:?}"
    );
    assert!(
        together.iter().any(|note| note.contains("'W' over 'H'")),
        "{together:?}"
    );
}

#[test]
fn should_leave_out_overlap_notes_on_request() {
    let line = "ab<pos=0>cd";

    let diagnostics = (
        create_report(&[line], 600.0).diagnostics(),
        create_report(&[line], 600.0)
            .with_overlap_exemption(OverlapExemption::All)
            .diagnostics(),
    );

    assert_eq!(
        diagnostics,
        (
            vec!["Line 1: 'c' over 'a'; overlapping glyph pairs 2.".to_owned()],
            Vec::<String>::new()
        )
    );
}

#[test]
fn should_leave_out_overlaps_with_overlap_glyphs() {
    let lines = ["aaa<pos=0>███", "ccc<pos=0>ddd"];
    let report = create_report(&lines, 600.0).with_overlap_glyphs(vec!['█']);

    assert_eq!(
        report.diagnostics(),
        ["Line 2: 'd' over 'c'; overlapping glyph pairs 3."]
    );
}

#[test]
fn should_count_marks_in_the_content_height_of_half_block_lines() {
    let prefix = "<size=9.6><line-height=11.3px><cspace=-0.75px><#0000>█<pos=0px>";
    let with_marks = format!("{prefix}<#203060><mark=#d03030>▀▀▀<br><#203060><mark=#d03030>▀▀▀");
    let without_marks = format!("{prefix}<#203060>▀▀▀<br><#203060>▀▀▀");
    let report = create_report(&[&with_marks, &without_marks], 600.0);

    let summary = report.summary();
    let geometry = report.geometry();

    assert!(!summary.contains("Line 1:"), "{summary}");
    assert!(
        summary.contains("\nLine 2: drawn height 18.93 px;"),
        "{summary}"
    );
    assert!(
        geometry.contains("1: top=10px height=24.11px rows=2 drawn height=24.11px"),
        "{geometry}"
    );
}
