use std::fmt;

use typedef_core::{AsValueRef, TagValue, ValueRef};

use crate::protocol::{client, server};

impl server::Program {
    #[must_use]
    pub fn executable_name(&self) -> &str {
        let ValueRef::Member { tags, .. } = self.as_value_ref() else {
            unreachable!("a program is an enumeration member");
        };

        tags.iter()
            .find_map(|tag| match (tag.name, &tag.value) {
                ("executable", TagValue::Text(name)) => Some(*name),
                _ => None,
            })
            .expect("the protocol tags every program with its executable")
    }

    #[must_use]
    pub fn platform_executable_name(&self) -> String {
        format!("{}{}", self.executable_name(), std::env::consts::EXE_SUFFIX)
    }
}

impl fmt::Display for server::Program {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.executable_name())
    }
}

impl From<client::Program> for server::Program {
    fn from(program: client::Program) -> Self {
        match program {
            client::Program::Runtime => Self::Runtime,
            client::Program::Builder => Self::Builder,
            client::Program::Doctor => Self::Doctor,
            client::Program::WorldServer => Self::WorldServer,
            client::Program::GameWatch => Self::GameWatch,
        }
    }
}

impl fmt::Display for client::Program {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        server::Program::from(*self).fmt(formatter)
    }
}
