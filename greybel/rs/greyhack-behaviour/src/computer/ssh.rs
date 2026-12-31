const END_MARKER: &str = ">END;";

pub const SSHD_CONFIG_PATH: &str = "/server/conf/sshd.conf";
pub const SSH_SCRIPT_FOLDER: &str = "/server/conf";
pub const SSH_SCRIPT_PARAM: &str = "ssh_enc";

#[must_use]
pub fn parse_end_result(output: &str) -> Option<&str> {
    let start = output.find(END_MARKER)?;

    if output.matches(END_MARKER).count() != 1 {
        return None;
    }

    let mut parts = output[start..].split(';');

    if parts.next()? != END_MARKER.trim_end_matches(';') {
        return None;
    }

    let result = parts.next()?;

    (parts.next()? == "1" && parts.next().is_none()).then_some(result)
}

#[must_use]
pub fn strip_end_marker(output: &str) -> &str {
    match output.find(END_MARKER.trim_end_matches(';')) {
        Some(index) => output[..index].trim(),
        None => output,
    }
}
