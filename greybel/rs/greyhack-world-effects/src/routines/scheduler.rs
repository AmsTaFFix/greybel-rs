use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use greyhack_world_storage::TableSet;
use greyhack_world_storage::sql::{
    FromRow, RowView, execute, fetch_all, fetch_opt, fetch_value, insert,
};
use turso::{Connection, params};

use super::kind::{Adapter, DynRoutine};
use crate::{Result, Routine, RoutineId};

pub const QUEUE_TABLES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS routines (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    at   INTEGER NOT NULL,
    kind TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS routines_due ON routines (at, id);

",
    &["routines"],
);

#[derive(Debug)]
pub struct Entry {
    pub id: RoutineId,
    pub due_time: u64,
    pub key: &'static str,
    data: Box<dyn Any>,
}

impl Entry {
    #[must_use]
    pub fn data<D: Any>(&self) -> Option<&D> {
        self.data.downcast_ref()
    }

    #[must_use]
    pub fn into_data<D: Any>(self) -> Option<D> {
        self.data.downcast().ok().map(|data| *data)
    }

    #[must_use]
    pub fn into_any(self) -> Box<dyn Any> {
        self.data
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub current_time: u64,
    pub priority_raise_interval: u64,
}

struct QueueRow {
    id: i64,
    due_time: i64,
    kind: String,
}

impl FromRow for QueueRow {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            due_time: row.get("at")?,
            kind: row.get("kind")?,
        })
    }
}

pub struct Scheduler {
    kinds: RefCell<HashMap<&'static str, Rc<dyn DynRoutine>>>,
    order: RefCell<Vec<&'static str>>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self {
            kinds: RefCell::new(HashMap::new()),
            order: RefCell::new(Vec::new()),
        }
    }
}

impl std::fmt::Debug for Scheduler {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_list()
            .entries(self.order.borrow().iter())
            .finish()
    }
}

impl Scheduler {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<R: Routine>(&self, kind: Rc<R>) -> &Self {
        assert!(
            !self.kinds.borrow().contains_key(R::KEY),
            "routine kind key {} is registered twice",
            R::KEY
        );
        self.kinds
            .borrow_mut()
            .insert(R::KEY, Rc::new(Adapter(kind)));
        self.order.borrow_mut().push(R::KEY);

        self
    }

    #[must_use]
    pub fn with<R: Routine>(self, kind: Rc<R>) -> Self {
        self.register(kind);

        self
    }

    #[must_use]
    pub fn kind_tables(&self) -> Vec<TableSet> {
        self.order
            .borrow()
            .iter()
            .map(|key| self.kinds.borrow()[key].tables())
            .collect()
    }

    fn kind(&self, key: &str) -> Option<Rc<dyn DynRoutine>> {
        self.kinds.borrow().get(key).cloned()
    }

    pub async fn schedule<R: Routine>(
        &self,
        conn: &Connection,
        due_time: u64,
        data: &R::Data,
    ) -> Result<RoutineId> {
        let kind = self
            .kind(R::KEY)
            .unwrap_or_else(|| panic!("routine kind key {} is not registered", R::KEY));
        let id = insert(
            conn,
            "INSERT INTO routines (at, kind) VALUES (?1, ?2)",
            params![due_time.cast_signed(), R::KEY],
        )
        .await?
        .cast_unsigned();
        let id = RoutineId::new(id);

        kind.store(conn, id, data).await?;

        Ok(id)
    }

    pub async fn cancel(&self, conn: &Connection, id: RoutineId) -> Result<bool> {
        let kind = fetch_value::<String>(
            conn,
            "SELECT kind FROM routines WHERE id = ?1",
            params![id.value().cast_signed()],
        )
        .await?;
        let Some(kind) = kind else {
            return Ok(false);
        };
        let removed_flag = execute(
            conn,
            "DELETE FROM routines WHERE id = ?1",
            params![id.value().cast_signed()],
        )
        .await?
            > 0;

        if removed_flag && let Some(kind) = self.kind(&kind) {
            kind.handle_removal(id).await?;
        }

        Ok(removed_flag)
    }

    pub async fn cancel_computers(&self, conn: &Connection, computers: &[u32]) -> Result<()> {
        let order = self.order.borrow().clone();

        for key in order {
            let kind = self.kind(key).expect("ordered kind exists");

            kind.cancel_for_computers(conn, computers).await?;
        }

        Ok(())
    }

    pub async fn next_due_time(&self, conn: &Connection) -> Result<Option<u64>> {
        Ok(
            fetch_value::<i64>(conn, "SELECT at FROM routines ORDER BY at LIMIT 1", ())
                .await?
                .map(i64::cast_unsigned),
        )
    }

    pub async fn entries(&self, conn: &Connection) -> Result<Vec<Entry>> {
        let rows: Vec<QueueRow> = fetch_all(
            conn,
            "SELECT id, at, kind FROM routines ORDER BY at, id",
            (),
        )
        .await?;
        let mut entries = Vec::new();

        for row in rows {
            let Some(kind) = self.kind(&row.kind) else {
                continue;
            };

            if let Some(data) = kind
                .load(conn, RoutineId::new(row.id.cast_unsigned()))
                .await?
            {
                entries.push(Entry {
                    id: RoutineId::new(row.id.cast_unsigned()),
                    due_time: row.due_time.cast_unsigned(),
                    key: kind.key(),
                    data,
                });
            }
        }

        Ok(entries)
    }

    pub async fn next_due_entry(&self, conn: &Connection, window: Window) -> Result<Option<Entry>> {
        loop {
            let priority = self.priority_sql();
            let sql = format!(
                "SELECT id, at, kind FROM routines WHERE at <= ?1 \
                 ORDER BY MAX({priority} - (?1 - at) / ?2, 0), at, id LIMIT 1"
            );
            let row: Option<QueueRow> = fetch_opt(
                conn,
                &sql,
                params![
                    window.current_time.cast_signed(),
                    window.priority_raise_interval.max(1).cast_signed()
                ],
            )
            .await?;
            let Some(row) = row else {
                return Ok(None);
            };
            let id = RoutineId::new(row.id.cast_unsigned());
            let data = match self.kind(&row.kind) {
                Some(kind) => kind.load(conn, id).await?,
                None => None,
            };

            match data {
                Some(data) => {
                    return Ok(Some(Entry {
                        id,
                        due_time: row.due_time.cast_unsigned(),
                        key: self.kind(&row.kind).expect("loaded kind exists").key(),
                        data,
                    }));
                }
                None => {
                    self.cancel(conn, id).await?;
                }
            }
        }
    }

    pub async fn run_next_due_entry(
        &self,
        conn: &Connection,
        window: Window,
    ) -> Result<Option<Entry>> {
        let Some(entry) = self.next_due_entry(conn, window).await? else {
            return Ok(None);
        };
        let kind = self.kind(entry.key).expect("selected kind exists");

        execute(
            conn,
            "DELETE FROM routines WHERE id = ?1",
            params![entry.id.value().cast_signed()],
        )
        .await?;
        kind.run(entry.id, entry.data).await?;

        Ok(Some(Entry {
            id: entry.id,
            due_time: entry.due_time,
            key: entry.key,
            data: Box::new(()),
        }))
    }

    pub async fn run_due(
        &self,
        conn: &Connection,
        window: Window,
        budget: usize,
        mut handle_entry: impl FnMut(Entry),
    ) -> Result<usize> {
        let mut run_count = 0;

        while run_count < budget {
            let Some(entry) = self.run_next_due_entry(conn, window).await? else {
                break;
            };

            handle_entry(entry);
            run_count += 1;
        }

        Ok(run_count)
    }

    fn priority_sql(&self) -> String {
        let mut sql = "CASE kind".to_owned();

        for key in self.order.borrow().iter() {
            let kind = self.kind(key).expect("ordered kind exists");

            let _ = write!(
                sql,
                " WHEN '{}' THEN {}",
                key.replace('\'', "''"),
                kind.priority()
            );
        }

        sql.push_str(" ELSE 0 END");

        sql
    }
}
