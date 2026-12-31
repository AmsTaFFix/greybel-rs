use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::config::{GuestSystem, MachineConfig, ShareMapping};
use crate::log::LogFollower;
use crate::machine::{GuestShell, Privilege, ScriptExit};
use crate::request::{GuestRequest, GuestStage, GuestStatus, SyncRequest, ToolchainSelection};
use crate::snapshot::{Snapshot, SnapshotRepository};

const GUEST_SCRIPTS: &str = "tools/vm/guest";
const EXCHANGE_FOLDER: &str = "target/vm";
const PROVIDER_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GuestScript {
    Run,
    Clean,
    Scan,
    Provision,
    ProvisionAdministrator,
}

impl GuestScript {
    fn file_name(self, system: GuestSystem) -> String {
        format!("{}.{}", self.log_name(), system.script_extension())
    }

    fn log_name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Clean => "clean",
            Self::Scan => "scan",
            Self::Provision => "provision",
            Self::ProvisionAdministrator => "provision-administrator",
        }
    }
}

/// The files of one guest script run in `target/vm/<machine>/logs/`.
struct RunFileSet {
    log: PathBuf,
    request: PathBuf,
    status: PathBuf,
}

/// One machine's operations: each writes a request into `target/vm/<machine>/`, runs a guest script and prints the
/// log it writes there.
pub struct MachineSession<'a> {
    root: PathBuf,
    config: &'a MachineConfig,
    shell: Box<dyn GuestShell>,
    share: ShareMapping,
    repository: SnapshotRepository,
    exchange: PathBuf,
}

impl<'a> MachineSession<'a> {
    pub fn new(root: &Path, name: &str, config: &'a MachineConfig) -> Result<Self> {
        let exchange = root.join(EXCHANGE_FOLDER).join(name);

        fs::create_dir_all(exchange.join("logs"))
            .with_context(|| format!("can't create {}", exchange.display()))?;

        let shell = <dyn GuestShell>::create(config);

        shell.start()?;

        let share = ShareMapping {
            host: root.to_owned(),
            guest: shell.share_repository(root)?,
            separator: config.system.path_separator(),
        };

        Ok(Self {
            root: root.to_owned(),
            config,
            shell,
            share,
            repository: SnapshotRepository::new(root, name),
            exchange,
        })
    }

    /// Copies the working tree, uncommitted changes included, into the guest's clone and runs `command` there.
    /// An empty `command` only syncs.
    pub fn run(&self, command: Vec<String>, directory: Option<String>) -> Result<i32> {
        let snapshot = self
            .repository
            .create_snapshot(&self.exchange.join("index"))?;
        let mut base = self.repository.find_guest_snapshot()?;

        loop {
            let (files, request) = self.prepare_request(GuestScript::Run)?;
            let request = GuestRequest {
                sync: Some(self.create_sync_request(&snapshot, base.as_deref())?),
                command: command.clone(),
                directory: directory.clone(),
                ..request
            };
            let status = self.run_script(GuestScript::Run, &request, &files, Privilege::User)?;

            match status {
                Some(GuestStatus {
                    stage: GuestStage::Sync,
                    code,
                }) if code != 0 && base.is_some() => {
                    eprintln!(
                        "vm: the guest lacks the previous snapshot; sending the whole history"
                    );
                    self.repository.clear_guest_snapshot()?;
                    base = None;
                }
                Some(GuestStatus {
                    stage: GuestStage::Sync,
                    code,
                }) if code != 0 => return Ok(code),
                Some(GuestStatus { code, .. }) => {
                    self.repository.record_guest_snapshot(&snapshot)?;

                    return Ok(code);
                }
                None => return Ok(1),
            }
        }
    }

    pub fn clean(&self) -> Result<i32> {
        let (files, request) = self.prepare_request(GuestScript::Clean)?;

        self.run_script_code(GuestScript::Clean, &request, &files, Privilege::User)
    }

    pub fn scan(&self, paths: Vec<String>) -> Result<i32> {
        if self.config.system != GuestSystem::Windows {
            bail!(
                "scanning needs Windows Defender, which {:?} guests lack",
                self.config.system
            );
        }

        let (files, request) = self.prepare_request(GuestScript::Scan)?;

        self.run_script_code(
            GuestScript::Scan,
            &GuestRequest { paths, ..request },
            &files,
            Privilege::User,
        )
    }

    /// Installs the toolchains as the guest's user, after what needs an administrator, then syncs.
    pub fn provision(&self) -> Result<i32> {
        let (files, request) = self.prepare_request(GuestScript::ProvisionAdministrator)?;
        let code = self.run_script_code(
            GuestScript::ProvisionAdministrator,
            &request,
            &files,
            Privilege::Administrator,
        )?;

        if code != 0 {
            return Ok(code);
        }

        let (files, request) = self.prepare_request(GuestScript::Provision)?;
        let request = GuestRequest {
            toolchain: Some(ToolchainSelection::read(&self.root)?),
            ..request
        };
        let code =
            self.run_script_code(GuestScript::Provision, &request, &files, Privilege::User)?;

        if code != 0 {
            return Ok(code);
        }

        self.run(Vec::new(), None)
    }

    fn run_script_code(
        &self,
        script: GuestScript,
        request: &GuestRequest,
        files: &RunFileSet,
        privilege: Privilege,
    ) -> Result<i32> {
        Ok(self
            .run_script(script, request, files, privilege)?
            .map_or(1, |status| status.code))
    }

    /// Runs `script` until the provider reports its end, and returns the status the script wrote.
    fn run_script(
        &self,
        script: GuestScript,
        request: &GuestRequest,
        files: &RunFileSet,
        privilege: Privilege,
    ) -> Result<Option<GuestStatus>> {
        let script_path = self.to_guest_path(
            &self
                .root
                .join(GUEST_SCRIPTS)
                .join(self.config.system.script_folder())
                .join(script.file_name(self.config.system)),
        )?;

        for attempt in 1..=PROVIDER_ATTEMPTS {
            request.write(&files.request)?;

            let follower = LogFollower::spawn(files.log.clone());
            let exit = self.shell.run_script(
                &script_path,
                &self.to_guest_path(&files.request)?,
                privilege,
            );

            follower.stop();

            let ScriptExit {
                code,
                is_provider_failure,
            } = exit?;

            if files.status.exists() {
                eprintln!("vm: log {}", files.log.display());

                let status = GuestStatus::read(&files.status);

                fs::remove_file(&files.request).ok();
                fs::remove_file(&files.status).ok();

                return status.map(Some);
            }

            if !is_provider_failure || attempt == PROVIDER_ATTEMPTS {
                eprintln!(
                    "vm: {} ended with {code} before it wrote a status",
                    script.file_name(self.config.system)
                );

                return Ok(None);
            }

            eprintln!(
                "vm: the provider failed to run {}; retrying",
                script.file_name(self.config.system)
            );
        }

        Ok(None)
    }

    /// A request with the repository and the files of a new run: the guest gets new names for every run, since a
    /// Linux guest's shared folder can retain the entry of a file the host deleted.
    fn prepare_request(&self, script: GuestScript) -> Result<(RunFileSet, GuestRequest)> {
        let milliseconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis());
        let stem = self
            .exchange
            .join("logs")
            .join(format!("{milliseconds}-{}", script.log_name()));
        let files = RunFileSet {
            log: stem.with_extension("log"),
            request: stem.with_extension("request.json"),
            status: stem.with_extension("status.json"),
        };
        let request = GuestRequest {
            repository: self.config.repository.clone(),
            environment: self.config.environment.clone(),
            log: self.to_guest_path(&files.log)?,
            status: self.to_guest_path(&files.status)?,
            ..GuestRequest::default()
        };

        Ok((files, request))
    }

    fn create_sync_request(&self, snapshot: &Snapshot, base: Option<&str>) -> Result<SyncRequest> {
        let bundle_path = self.exchange.join("snapshot.bundle");

        fs::remove_file(&bundle_path).ok();

        let bundle = if self.repository.write_bundle(snapshot, base, &bundle_path)? {
            Some(self.to_guest_path(&bundle_path)?)
        } else {
            None
        };

        Ok(SyncRequest {
            bundle,
            reference: self.repository.snapshot_ref(),
            commit: snapshot.commit.clone(),
        })
    }

    fn to_guest_path(&self, path: &Path) -> Result<String> {
        self.share.to_guest_path(path)
    }
}
