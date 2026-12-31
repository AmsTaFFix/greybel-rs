use typedef_core::Bytes;

use super::payload::Payload;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowPidKind<'a> {
    None,
    One(i32),
    List(Vec<i32>),
    Payload(&'a [u8]),
}

impl WindowPidKind<'_> {
    #[must_use]
    pub fn contains(&self, pid: i32) -> bool {
        match self {
            Self::None => false,
            Self::One(own) => *own == pid,
            Self::List(pids) => pids.contains(&pid),
            Self::Payload(_) => self.to_vec().contains(&pid),
        }
    }

    #[must_use]
    pub fn to_vec(&self) -> Vec<i32> {
        match self {
            Self::None => Vec::new(),
            Self::One(pid) => vec![*pid],
            Self::List(pids) => pids.clone(),
            Self::Payload(payload) => Bytes(payload.to_vec()).decode_json().unwrap_or_default(),
        }
    }
}
