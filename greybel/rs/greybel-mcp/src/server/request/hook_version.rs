use std::fmt;

pub struct HookVersionWarning {
    pub version: String,
    pub target_version: String,
}

impl fmt::Display for HookVersionWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Warning: Grey Hack's message hook is version {}, and this Greybel uses {}; the doctor_fix tool's `install-hook` fix updates it.",
            self.version, self.target_version
        )
    }
}
