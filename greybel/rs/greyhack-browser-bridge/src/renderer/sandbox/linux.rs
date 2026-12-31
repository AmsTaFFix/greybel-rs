use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use landlock::{
    ABI, Access, AccessFs, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr,
    RulesetStatus,
};
use seccompiler::{BpfProgram, SeccompAction, SeccompFilter, SeccompRule, TargetArch};

use super::SandboxError;

/// Landlock's newest ABI the sandbox uses; older kernels enforce the rules they support.
const ABI: ABI = ABI::V5;

/// System calls the renderer can't make: no sockets at all, no `io_uring`, which bypasses the other filters, no new
/// programs, no access to other processes' memory, and no signals to other processes.
const SYSTEM_CALL_DENYLIST: [i64; 15] = [
    libc::SYS_socket,
    libc::SYS_io_uring_setup,
    libc::SYS_io_uring_enter,
    libc::SYS_io_uring_register,
    libc::SYS_execve,
    libc::SYS_execveat,
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
    libc::SYS_kill,
    libc::SYS_tkill,
    libc::SYS_tgkill,
    libc::SYS_rt_sigqueueinfo,
    libc::SYS_rt_tgsigqueueinfo,
    libc::SYS_pidfd_send_signal,
];

/// Folders the renderer reads: the system's libraries, configuration, fonts and font cache.
const SYSTEM_FOLDERS: [&str; 9] = [
    "/usr",
    "/lib",
    "/lib64",
    "/lib32",
    "/etc",
    "/opt",
    "/var/cache/fontconfig",
    "/sys/devices/system/cpu",
    "/proc/self",
];

const DEVICES: [&str; 4] = ["/dev/null", "/dev/zero", "/dev/random", "/dev/urandom"];

pub fn enter(folder: &Path, cache: &Path) -> Result<(), SandboxError> {
    restrict_files(folder, cache)?;

    restrict_system_calls()
}

/// Landlock: reading the plugin folder, the system's folders and the user's fonts, and writing only the cache.
/// Startup fails when the kernel cannot enforce filesystem confinement.
fn restrict_files(folder: &Path, cache: &Path) -> Result<(), SandboxError> {
    let read = AccessFs::from_read(ABI);
    let mut readable = SYSTEM_FOLDERS.iter().map(PathBuf::from).collect::<Vec<_>>();

    readable.push(folder.to_owned());
    readable.extend(user_font_folders());

    let ruleset = Ruleset::default()
        .handle_access(AccessFs::from_all(ABI))
        .and_then(Ruleset::create)
        .map_err(refusal)?;
    let ruleset = readable
        .iter()
        .filter_map(|path| PathFd::new(path).ok())
        .try_fold(ruleset, |ruleset, path| {
            ruleset.add_rule(PathBeneath::new(path, read))
        })
        .map_err(refusal)?;
    let ruleset = DEVICES
        .iter()
        .filter_map(|path| PathFd::new(path).ok())
        .try_fold(ruleset, |ruleset, path| {
            ruleset.add_rule(PathBeneath::new(
                path,
                AccessFs::ReadFile | AccessFs::WriteFile,
            ))
        })
        .map_err(refusal)?;
    let status = ruleset
        .add_rule(PathBeneath::new(
            PathFd::new(cache).map_err(refusal)?,
            AccessFs::from_all(ABI),
        ))
        .and_then(|ruleset| ruleset.restrict_self())
        .map_err(refusal)?;

    if status.ruleset == RulesetStatus::NotEnforced {
        return Err(refusal(
            "this kernel has no Landlock filesystem confinement",
        ));
    }

    Ok(())
}

fn user_font_folders() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".cache")));

    [
        home.as_ref().map(|home| home.join(".fontconfig")),
        home.map(|home| home.join(".fonts")),
        data.map(|data| data.join("fonts")),
        cache.map(|cache| cache.join("fontconfig")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A seccomp filter for every thread that fails the denied system calls with `EPERM`.
fn restrict_system_calls() -> Result<(), SandboxError> {
    let architecture = TargetArch::try_from(std::env::consts::ARCH).map_err(refusal)?;
    let rules = SYSTEM_CALL_DENYLIST
        .iter()
        .map(|call| (*call, Vec::<SeccompRule>::new()))
        .collect::<BTreeMap<_, _>>();
    let filter = SeccompFilter::new(
        rules,
        SeccompAction::Allow,
        SeccompAction::Errno(libc::EPERM as u32),
        architecture,
    )
    .map_err(refusal)?;
    let program = BpfProgram::try_from(filter).map_err(refusal)?;

    seccompiler::apply_filter_all_threads(&program).map_err(refusal)
}

fn refusal(error: impl std::fmt::Display) -> SandboxError {
    SandboxError::Refusal(error.to_string())
}
