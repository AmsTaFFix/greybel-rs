use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

/// A commit of the working tree on top of `HEAD`, built in a separate index so the repository's index stays as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub commit: String,
    pub tree: String,
}

pub struct SnapshotRepository {
    root: PathBuf,
    machine: String,
}

impl SnapshotRepository {
    pub fn new(root: &Path, machine: &str) -> Self {
        Self {
            root: root.to_owned(),
            machine: machine.to_owned(),
        }
    }

    pub fn snapshot_ref(&self) -> String {
        format!("refs/vm/{}/snapshot", self.machine)
    }

    /// The snapshot the guest has fetched; later bundles omit what it reaches.
    pub fn guest_ref(&self) -> String {
        format!("refs/vm/{}/guest", self.machine)
    }

    pub fn create_snapshot(&self, index: &Path) -> Result<Snapshot> {
        let repository_index = PathBuf::from(self.run_git([
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "index",
        ])?);

        fs::copy(&repository_index, index)
            .with_context(|| format!("can't copy {}", repository_index.display()))?;

        let tree = self
            .run_git_with_index(index, ["add", "--all"])
            .and_then(|_| self.run_git_with_index(index, ["write-tree"]))?;
        let parent = self.run_git(["rev-parse", "HEAD"])?;

        fs::remove_file(index).ok();

        if let Some(previous) = self.find_snapshot()?
            && previous.tree == tree
            && self.run_git(["rev-parse", &format!("{}^", previous.commit)])? == parent
        {
            return Ok(previous);
        }

        let commit = self.run_git(["commit-tree", &tree, "-p", &parent, "-m", "vm snapshot"])?;

        self.run_git(["update-ref", &self.snapshot_ref(), &commit])?;

        Ok(Snapshot { commit, tree })
    }

    pub fn find_snapshot(&self) -> Result<Option<Snapshot>> {
        let Some(commit) = self.resolve_ref(&self.snapshot_ref())? else {
            return Ok(None);
        };
        let tree = self.run_git(["rev-parse", &format!("{commit}^{{tree}}")])?;

        Ok(Some(Snapshot { commit, tree }))
    }

    pub fn find_guest_snapshot(&self) -> Result<Option<String>> {
        self.resolve_ref(&self.guest_ref())
    }

    /// Bundles what the guest is missing of `snapshot`: everything, or what `base` doesn't reach.
    /// Returns `false` when the guest has the snapshot already.
    pub fn write_bundle(
        &self,
        snapshot: &Snapshot,
        base: Option<&str>,
        path: &Path,
    ) -> Result<bool> {
        if base == Some(snapshot.commit.as_str()) {
            return Ok(false);
        }

        let path = path.to_string_lossy();
        let snapshot_ref = self.snapshot_ref();
        let mut arguments = vec!["bundle", "create", "--quiet", &path, &snapshot_ref];
        let exclusion = base.map(|base| format!("^{base}"));

        arguments.extend(exclusion.as_deref());
        self.run_git(arguments)?;

        Ok(true)
    }

    pub fn record_guest_snapshot(&self, snapshot: &Snapshot) -> Result<()> {
        self.run_git(["update-ref", &self.guest_ref(), &snapshot.commit])?;

        Ok(())
    }

    pub fn clear_guest_snapshot(&self) -> Result<()> {
        if self.find_guest_snapshot()?.is_some() {
            self.run_git(["update-ref", "-d", &self.guest_ref()])?;
        }

        Ok(())
    }

    fn resolve_ref(&self, name: &str) -> Result<Option<String>> {
        let output = Command::new("git")
            .current_dir(&self.root)
            .args(["rev-parse", "--verify", "--quiet", name])
            .output()
            .context("can't run git")?;

        Ok(output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned()))
    }

    fn run_git<I, S>(&self, arguments: I) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self::run_command(Command::new("git").current_dir(&self.root).args(arguments))
    }

    fn run_git_with_index<I, S>(&self, index: &Path, arguments: I) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self::run_command(
            Command::new("git")
                .current_dir(&self.root)
                .env("GIT_INDEX_FILE", index)
                .args(arguments),
        )
    }

    fn run_command(command: &mut Command) -> Result<String> {
        let output = command.output().context("can't run git")?;

        if !output.status.success() {
            bail!(
                "{command:?} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}
