use greyhack_behaviour::{ServiceId, define_enum};
use serde::{Deserialize, Serialize};

define_enum! {
    #[derive(Default, Serialize, Deserialize)]
    #[serde(into = "i64", try_from = "i64")]
    pub enum RecordKind {
        #[default]
        Unknown = 0,
        Student = 1,
        Police = 2,
        Employee = 3,
    }
}

define_enum! {
    #[derive(Default, Serialize, Deserialize)]
    #[serde(into = "i64", try_from = "i64")]
    pub enum Crime {
        #[default]
        Robbery = 0,
        Murder = 1,
        Fraud = 2,
        Exhibitionism = 3,
        Drugs = 4,
        Tax = 5,
        Aggression = 6,
        Kidnapping = 7,
        Hacking = 8,
    }
}

define_enum! {
    #[derive(Default, Serialize, Deserialize)]
    #[serde(into = "i64", try_from = "i64")]
    pub enum Subject {
        #[default]
        Mathematics = 0,
        Physics = 1,
        Programming = 2,
        Economy = 3,
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordDatabase {
    pub records: Vec<Record>,
}

impl RecordDatabase {
    #[must_use]
    pub fn parse(content: &str) -> Option<Self> {
        let mut database: Self = serde_json::from_str(content).ok()?;

        for record in &mut database.records {
            if record.kind == RecordKind::Unknown {
                return None;
            }

            record.conform(record.kind);
        }

        Some(database)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("records serialize")
    }

    pub fn update(&mut self, record: Record) -> bool {
        let Some(current_record) = self
            .records
            .iter_mut()
            .find(|current_record| current_record.person_id == record.person_id)
        else {
            return false;
        };

        *current_record = record;

        true
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub kind: RecordKind,
    pub person_id: String,
    pub full_name: String,
    pub age: i32,
    pub phone: String,
    pub mail_address: String,
    pub face_parts: Vec<FacePart>,
    pub schedule: String,
    pub license_plate: String,
    pub local_ip: String,
    pub work_performance: i32,
    pub job_role: i32,
    pub late_work_strikes: i32,
    pub dead: bool,
    pub fired: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offenses: Option<Vec<Offense>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grades: Option<Vec<Grade>>,
}

impl Record {
    #[must_use]
    pub fn parse_service_record(service: ServiceId, content: &str) -> Option<Self> {
        let mut record: Self = serde_json::from_str(content).ok()?;

        record.conform(match service {
            ServiceId::Criminals => RecordKind::Police,
            ServiceId::Students => RecordKind::Student,
            _ => RecordKind::Employee,
        });

        Some(record)
    }

    fn conform(&mut self, kind: RecordKind) {
        let offenses = self.offenses.take();
        let grades = self.grades.take();

        match kind {
            RecordKind::Police => self.offenses = Some(offenses.unwrap_or_default()),
            RecordKind::Student => self.grades = Some(grades.unwrap_or_default()),
            RecordKind::Employee | RecordKind::Unknown => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Offense {
    pub id: i32,
    pub crime: Crime,
    pub start_year: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Grade {
    pub subject: Subject,
    pub mark: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FacePart {
    pub name: String,
    pub scale: Vector,
    pub position: Vector,
}

impl Default for FacePart {
    fn default() -> Self {
        Self {
            name: String::new(),
            scale: Vector { x: 1.0, y: 1.0 },
            position: Vector::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
}

#[cfg(test)]
#[path = "tests/records.rs"]
pub(crate) mod tests;
