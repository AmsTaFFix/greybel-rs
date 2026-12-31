mod admin;
mod apt;
mod computer;
mod connection;
mod crypto;
mod ctf;
mod debug;
mod device;
mod economy;
mod exploit;
mod file;
mod job;
mod mail;
mod metaxploit;
mod mission;
mod refusal;
mod service_control;
mod shell;
mod shop;
mod sniffer;

pub(in crate::game) use apt::format_apt_update_line;
pub(in crate::game) use connection::{
    format_lan_failure, format_login_failure, format_smtp_failure, read_inactive_account_text,
};
pub(in crate::game) use debug::{format_debug_scan, format_unit_test_report};
pub(in crate::game) use economy::format_coin_status;
pub(in crate::game) use exploit::format_exploit_log;
use greybel_interpreter::Value;
pub(in crate::game) use metaxploit::format_weakness;
pub(in crate::game) use refusal::format_refusal;
pub(in crate::game) use shell::{INVALID_SHELL, format_invalid_password};
pub(in crate::game) use sniffer::format_sniffed_packet;

use crate::error::IntrinsicError;
use crate::protocol::Failure;

pub(in crate::game) fn create_failure_value(
    intrinsic: &'static str,
    failure: &Failure,
) -> Result<Value, IntrinsicError> {
    Ok(Value::from(format_failure(intrinsic, failure)?))
}

pub(crate) fn format_failure(
    intrinsic: &'static str,
    failure: &Failure,
) -> Result<String, IntrinsicError> {
    Ok(match failure {
        Failure::Refusal(refusal) => refusal::format_protocol_refusal(intrinsic, refusal)?,
        Failure::Market(failure) => economy::format_market_failure(intrinsic, failure)?,
        Failure::Economy(failure) => economy::format_economy_failure(intrinsic, failure),
        Failure::File(failure) => file::format_file_failure(intrinsic, failure),
        Failure::Apt(failure) => apt::format_apt_failure(intrinsic, failure),
        Failure::Computer(failure) => computer::format_computer_failure(intrinsic, failure),
        Failure::Crypto(failure) => crypto::format_crypto_failure(*failure).to_owned(),
        Failure::Mail(failure) => mail::format_mail_failure(intrinsic, *failure),
        Failure::Ctf(failure) => ctf::format_ctf_failure(*failure).to_owned(),
        Failure::Launch(failure) => shell::format_launch_failure(failure),
        Failure::Login(failure) => format_login_failure(failure),
        Failure::Shell(failure) => shell::format_shell_failure(failure),
        Failure::Debug(failure) => debug::format_debug_failure(failure),
        Failure::Admin(failure) => admin::format_admin_failure(failure),
        Failure::Rshell(failure) => metaxploit::format_rshell_failure(failure),
        Failure::Metaxploit(failure) => metaxploit::format_metaxploit_failure(*failure).to_owned(),
        Failure::Device(failure) => device::format_device_failure(intrinsic, failure),
        Failure::Job(failure) => job::format_job_failure(failure),
        Failure::Alarm(failure) => device::format_alarm_failure(*failure),
        Failure::Shop(failure) => shop::format_shop_failure(intrinsic, failure),
        Failure::Mission(failure) => mission::format_mission_failure(*failure),
        Failure::RshellRemove(failure) => {
            metaxploit::format_rshell_remove_failure(*failure).to_owned()
        }
        Failure::ServiceControl(failure) => {
            service_control::format_service_control_failure(intrinsic, *failure).to_owned()
        }
    })
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
