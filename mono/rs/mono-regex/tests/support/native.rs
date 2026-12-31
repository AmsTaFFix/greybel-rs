use mono_regex::{NativeRegexEngine, RegexEngine, RegexOptions};

pub const NONE: RegexOptions = RegexOptions::empty();

pub fn split(input: &str, pattern: &str, options: RegexOptions) -> Vec<String> {
    NativeRegexEngine::default()
        .split(input, pattern, options)
        .expect("splits")
}

pub fn is_match(input: &str, pattern: &str, options: RegexOptions) -> bool {
    NativeRegexEngine::default()
        .is_match(input, pattern, options)
        .expect("matches")
}

pub const DUPLICATE_TAG_PATTERN: &str = r"(<#\w\w\w>)(?<=\1█+\1)";

pub fn create_colour_grid(rows: usize, cells: usize) -> String {
    let tags = ["<#f00>█", "<#0f0>█", "<#00f>█"];
    let mut seed: u64 = 42;
    let mut lines = Vec::with_capacity(rows);

    for _ in 0..rows {
        let mut line = String::new();

        for _ in 0..cells {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            line.push_str(tags[((seed >> 33) % 3) as usize]);
        }

        lines.push(line);
    }

    lines.join("\n")
}
