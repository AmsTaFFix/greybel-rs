use std::future::Future;
use std::pin::Pin;

use turso::Connection;

use crate::TableSet;

pub type MigrationFuture<'a> = Pin<Box<dyn Future<Output = turso::Result<()>> + 'a>>;

#[derive(Clone, Copy)]
pub struct Migration {
    pub description: &'static str,
    pub step: MigrationStep,
}

impl std::fmt::Debug for Migration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Migration")
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
pub enum MigrationStep {
    Sql(&'static str),
    Rust(for<'a> fn(&'a Connection) -> MigrationFuture<'a>),
}

impl std::fmt::Debug for MigrationStep {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(sql) => formatter.debug_tuple("Sql").field(sql).finish(),
            Self::Rust(_) => formatter.write_str("Rust(..)"),
        }
    }
}

impl MigrationStep {
    pub(crate) async fn run(&self, conn: &Connection) -> turso::Result<()> {
        match self {
            Self::Sql(sql) => conn.execute_batch(sql).await,
            Self::Rust(step) => step(conn).await,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DomainSchema {
    pub name: &'static str,
    pub dependencies: &'static [&'static str],
    pub tables: Vec<TableSet>,
    pub version: u32,
    pub migrations: &'static [Migration],
}

impl DomainSchema {
    #[must_use]
    pub fn new(name: &'static str, tables: impl IntoIterator<Item = TableSet>) -> Self {
        Self {
            name,
            dependencies: &[],
            tables: tables.into_iter().collect(),
            version: 1,
            migrations: &[],
        }
    }

    #[must_use]
    pub fn with_dependencies(mut self, dependencies: &'static [&'static str]) -> Self {
        self.dependencies = dependencies;

        self
    }

    #[must_use]
    pub fn with_migrations(mut self, version: u32, migrations: &'static [Migration]) -> Self {
        assert!(
            version > 0 && usize::try_from(version - 1).ok() == Some(migrations.len()),
            "a domain needs one migration per version step"
        );
        self.version = version;
        self.migrations = migrations;

        self
    }
}

pub const SCHEMA_VERSIONS: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS schema_versions (
    domain  TEXT PRIMARY KEY,
    version INTEGER NOT NULL
);

",
    &["schema_versions"],
);
