use std::fmt::Write as _;
use std::time::Duration;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::ProfileReport;

struct LineProfileRow {
    uri: String,
    line: u32,
    hits: u64,
    self_time: Duration,
}

/// Source lines of a profiled run by descending self time.
pub struct LineProfileTable {
    rows: Vec<LineProfileRow>,
}

impl LineProfileTable {
    const ROW_LIMIT: usize = 15;

    pub fn new(report: &ProfileReport<'_>) -> Option<Self> {
        let rows = report
            .lines
            .as_deref()?
            .iter()
            .map(|line| LineProfileRow {
                uri: line.uri.clone(),
                line: line.line,
                hits: line.hits,
                self_time: Duration::from_micros(line.self_microseconds),
            })
            .collect();

        Some(Self { rows })
    }

    pub fn format(&self, limit: Option<u32>) -> String {
        let limit = limit.map_or(Self::ROW_LIMIT, |limit| {
            if limit == 0 {
                usize::MAX
            } else {
                limit as usize
            }
        });
        let line_time: Duration = self.rows.iter().map(|row| row.self_time).sum();
        let mut text = format!(
            "Lines by self time (time executing the line itself, including native calls it makes, without \
             `wait`, input and other waits; hits count entries from another line), {} of {}:",
            self.rows.len().min(limit),
            self.rows.len()
        );

        for row in self.rows.iter().take(limit) {
            let share = if line_time.is_zero() {
                0.0
            } else {
                row.self_time.as_secs_f64() / line_time.as_secs_f64() * 100.0
            };
            let (path, source) = Self::read_line(&row.uri, row.line);

            let _ = write!(
                text,
                "\n  {path}:{}: {} hits, self {:.2} ms, {share:.1}%: {source}",
                row.line,
                row.hits,
                row.self_time.as_secs_f64() * 1000.0
            );
        }

        text
    }

    fn read_line(uri: &str, line: u32) -> (String, String) {
        let Ok(file) = Uri::parse(uri) else {
            return (uri.to_owned(), String::new());
        };
        let source = FsProvider::text(&file)
            .and_then(|text| {
                text.lines()
                    .nth(line.saturating_sub(1) as usize)
                    .map(|text| text.trim().to_owned())
            })
            .unwrap_or_default();

        (FsProvider::display_path(&file), source)
    }
}
