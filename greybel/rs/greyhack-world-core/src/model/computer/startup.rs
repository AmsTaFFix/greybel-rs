/// Grey Hack `Computer.CheckInicio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupFailure {
    MissingKernelFile(&'static str),
    MissingGraphicsFile(&'static str),
    MissingSystemFile(&'static str),
    /// `/lib` expects a same-name library, `/etc/xorg.conf` text, other paths binary.
    InvalidFile(&'static str),
}
