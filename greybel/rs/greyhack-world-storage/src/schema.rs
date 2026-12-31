/// Statements must be idempotent (`IF NOT EXISTS`); a persisted database re-runs them at every open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableSet {
    schema: &'static str,
    tables: &'static [&'static str],
    volatile_sql: &'static str,
}

impl TableSet {
    #[must_use]
    pub const fn new(schema: &'static str, tables: &'static [&'static str]) -> Self {
        Self {
            schema,
            tables,
            volatile_sql: "",
        }
    }

    #[must_use]
    pub const fn volatile(clear_sql: &'static str) -> Self {
        Self::new("", &[]).with_volatile(clear_sql)
    }

    #[must_use]
    pub const fn with_volatile(mut self, clear_sql: &'static str) -> Self {
        self.volatile_sql = clear_sql;

        self
    }

    #[must_use]
    pub const fn schema(&self) -> &'static str {
        self.schema
    }

    #[must_use]
    pub const fn tables(&self) -> &'static [&'static str] {
        self.tables
    }

    #[must_use]
    pub const fn volatile_sql(&self) -> &'static str {
        self.volatile_sql
    }
}

use crate::{DomainSchema, SCHEMA_VERSIONS};

#[derive(Debug, Clone, Default)]
pub struct Schema {
    sets: Vec<TableSet>,
    ownerless_sets: Vec<TableSet>,
    domains: Vec<DomainSchema>,
}

impl Schema {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sets: Vec::new(),
            ownerless_sets: Vec::new(),
            domains: Vec::new(),
        }
    }

    pub fn register(&mut self, set: TableSet) -> &mut Self {
        for table in set.tables {
            assert!(
                !self.sets.iter().any(|other| other.tables.contains(table)),
                "table `{table}` is registered twice"
            );
        }

        self.sets.push(set);
        self.ownerless_sets.push(set);

        self
    }

    #[must_use]
    pub fn with(mut self, set: TableSet) -> Self {
        self.register(set);

        self
    }

    pub fn register_domain(&mut self, domain: DomainSchema) -> &mut Self {
        assert!(
            !self.domains.iter().any(|other| other.name == domain.name),
            "domain `{}` is registered twice",
            domain.name
        );

        for set in &domain.tables {
            for table in set.tables {
                assert!(
                    !self.sets.iter().any(|other| other.tables.contains(table)),
                    "table `{table}` is registered twice"
                );
            }

            self.sets.push(*set);
        }

        self.domains.push(domain);
        self.order_domains();

        self
    }

    fn order_domains(&mut self) {
        if self.domains.iter().any(|domain| {
            domain
                .dependencies
                .iter()
                .any(|dependency| !self.domains.iter().any(|other| other.name == *dependency))
        }) {
            return;
        }

        let mut queue = std::mem::take(&mut self.domains);
        let mut result = Vec::with_capacity(queue.len());

        while !queue.is_empty() {
            let next = queue.iter().position(|domain| {
                domain.dependencies.iter().all(|dependency| {
                    result
                        .iter()
                        .any(|other: &DomainSchema| other.name == *dependency)
                })
            });
            let Some(next) = next else {
                let names = queue
                    .iter()
                    .map(|domain| domain.name)
                    .collect::<Vec<_>>()
                    .join("`, `");

                panic!("domain schema dependency cycle involving `{names}`");
            };

            result.push(queue.remove(next));
        }

        self.domains = result;
        self.sets = self
            .ownerless_sets
            .iter()
            .chain(self.domains.iter().flat_map(|domain| domain.tables.iter()))
            .copied()
            .collect();
    }

    fn validate_dependencies(&self) {
        for domain in &self.domains {
            for dependency in domain.dependencies {
                assert!(
                    self.domains.iter().any(|other| other.name == *dependency),
                    "domain `{}` depends on unknown domain `{dependency}`",
                    domain.name
                );
            }
        }
    }

    #[must_use]
    pub fn with_domain(mut self, domain: DomainSchema) -> Self {
        self.register_domain(domain);

        self
    }

    #[must_use]
    pub fn domains(&self) -> &[DomainSchema] {
        self.validate_dependencies();

        &self.domains
    }

    #[must_use]
    pub fn ownerless_sets(&self) -> &[TableSet] {
        &self.ownerless_sets
    }

    #[must_use]
    pub fn sets(&self) -> &[TableSet] {
        self.validate_dependencies();

        &self.sets
    }

    #[must_use]
    pub fn sql(&self) -> String {
        self.validate_dependencies();

        std::iter::once(&SCHEMA_VERSIONS)
            .chain(&self.sets)
            .map(|set| set.schema)
            .collect()
    }

    #[must_use]
    pub fn tables(&self) -> Vec<&'static str> {
        self.validate_dependencies();

        std::iter::once(&SCHEMA_VERSIONS)
            .chain(&self.sets)
            .flat_map(|set| set.tables)
            .copied()
            .collect()
    }

    #[must_use]
    pub fn volatile_sql(&self) -> String {
        self.validate_dependencies();

        self.sets.iter().map(|set| set.volatile_sql).collect()
    }
}
