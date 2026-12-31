use greyhack_terminal_text::{LineSplitRule, TerminalReport};

pub fn create_report(lines: &[&str], height: f32) -> TerminalReport {
    let lines: Vec<String> = lines.iter().map(|&line| line.to_owned()).collect();

    TerminalReport::new(&lines, LineSplitRule::Game, 1000.0, height)
}
