use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::GameLayout;

pub trait GameProcess {
    fn is_active(&self, game: &GameLayout) -> bool;
}

pub struct SystemGameProcess;

impl SystemGameProcess {
    fn matches_path(executable: &std::path::Path, path: &std::path::Path) -> bool {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

        path == executable || path.starts_with(executable)
    }
}

impl GameProcess for SystemGameProcess {
    fn is_active(&self, game: &GameLayout) -> bool {
        let mut system = System::new();
        let executable = std::fs::canonicalize(game.executable())
            .unwrap_or_else(|_| game.executable().to_path_buf());

        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );

        system.processes().values().any(|process| {
            process
                .exe()
                .is_some_and(|path| Self::matches_path(&executable, path))
        })
    }
}
