use std::fmt::{self, Display};
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

pub const WIDTH: u32 = 1000;

#[derive(Deserialize)]
pub struct Captures<C> {
    pub width: f32,
    pub cases: Vec<C>,
}

impl<C: DeserializeOwned> Captures<C> {
    #[must_use]
    pub fn read(path: &Path) -> Self {
        let json = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));

        serde_json::from_str(&json).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }
}

impl<C> Captures<C> {
    pub fn differences(
        &self,
        mut compare: impl FnMut(&mut Differences, &C, f32),
    ) -> Vec<Difference> {
        self.cases
            .iter()
            .enumerate()
            .flat_map(|(index, case)| {
                let mut differences = Differences::new(index);

                compare(&mut differences, case, self.width);

                differences.entries
            })
            .collect()
    }
}

pub struct KnownDifference {
    pub case: usize,
    pub field: &'static str,
    pub reason: &'static str,
}

impl KnownDifference {
    #[must_use]
    pub fn matches(&self, difference: &Difference) -> bool {
        self.case == difference.case && self.field == difference.field
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub case: usize,
    pub field: String,
    pub expected: String,
    pub actual: String,
}

impl Display for Difference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "case {} {}: TMP {} vs {}",
            self.case, self.field, self.expected, self.actual
        )
    }
}

pub struct Differences {
    case: usize,
    entries: Vec<Difference>,
}

impl Differences {
    #[must_use]
    pub const fn new(case: usize) -> Self {
        Self {
            case,
            entries: Vec::new(),
        }
    }

    pub fn compare_count(&mut self, field: &str, expected: usize, actual: usize) {
        if expected != actual {
            self.push(field, expected, actual);
        }
    }

    pub fn compare_flag(&mut self, field: &str, expected: bool, actual: bool) {
        if expected != actual {
            self.push(field, expected, actual);
        }
    }

    pub fn compare_float(&mut self, field: &str, expected: f32, actual: f32, tolerance: f32) {
        if (expected - actual).abs() > tolerance || actual.is_nan() {
            self.push(field, expected, actual);
        }
    }

    pub fn push(&mut self, field: &str, expected: impl Display, actual: impl Display) {
        self.entries.push(Difference {
            case: self.case,
            field: field.to_owned(),
            expected: expected.to_string(),
            actual: actual.to_string(),
        });
    }
}

pub fn assert_known(differences: &[Difference], known: &[KnownDifference]) {
    let unexpected_differences: Vec<String> = differences
        .iter()
        .filter(|difference| !known.iter().any(|known| known.matches(difference)))
        .map(ToString::to_string)
        .collect();
    let resolved_differences: Vec<String> = known
        .iter()
        .filter(|known| {
            !differences
                .iter()
                .any(|difference| known.matches(difference))
        })
        .map(|known| format!("case {} {}: {}", known.case, known.field, known.reason))
        .collect();

    assert!(
        unexpected_differences.is_empty(),
        "{} differences:\n{}",
        unexpected_differences.len(),
        unexpected_differences.join("\n")
    );
    assert!(
        resolved_differences.is_empty(),
        "listed differences no longer differ:\n{}",
        resolved_differences.join("\n")
    );
}
