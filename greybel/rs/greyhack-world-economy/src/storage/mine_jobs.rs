use greyhack_world_core::{CoinId, ComputerId, Database, Result};
use greyhack_world_effects::WorkId;
use greyhack_world_storage::sql::{FromRow, RowView, execute, fetch_all, fetch_value, insert};
use turso::params;

use crate::MineJob;

const MINE_BASE: WorkId = WorkId::new(1 << 40);

const MINE_COLUMNS: &str = "mining_subscribers.id, mining_subscribers.coin_id, subwallets.user AS subwallet, \
     mining_subscribers.computer_id FROM mining_subscribers \
     JOIN subwallets ON subwallets.id = mining_subscribers.subwallet_id";

struct MineJobRow(MineJob);

impl FromRow for MineJobRow {
    fn from_row(row: &RowView<'_>) -> turso::Result<Self> {
        Ok(Self(MineJob {
            id: WorkId::new(MINE_BASE.value() + row.get::<i64>("id")?.cast_unsigned()),
            coin: CoinId(row.get("coin_id")?),
            subwallet: row.get("subwallet")?,
            computer: ComputerId(row.get("computer_id")?),
        }))
    }
}

pub(crate) struct MineJobRepository {
    db: Database,
}

impl MineJobRepository {
    pub(crate) fn new(db: Database) -> Self {
        Self { db }
    }

    pub(crate) async fn insert_mine_subscriber(
        &self,
        coin: CoinId,
        subwallet: &str,
        computer: ComputerId,
    ) -> Result<Option<WorkId>> {
        let Some(subwallet) = fetch_value::<i64>(
            &self.db.connection(),
            "SELECT id FROM subwallets WHERE coin_id = ?1 AND user = ?2",
            params![coin.0, subwallet],
        )
        .await?
        else {
            return Ok(None);
        };
        let id = insert(
            &self.db.connection(),
            "INSERT INTO mining_subscribers (coin_id, subwallet_id, computer_id) VALUES (?1, ?2, ?3)",
            params![coin.0, subwallet, computer.0],
        )
        .await?;

        Ok(Some(WorkId::new(MINE_BASE.value() + id.cast_unsigned())))
    }

    pub(crate) async fn mine_subscribers(&self) -> Result<Vec<MineJob>> {
        let rows: Vec<MineJobRow> = fetch_all(
            &self.db.connection(),
            &format!("SELECT {MINE_COLUMNS} ORDER BY mining_subscribers.id"),
            (),
        )
        .await?;

        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub(crate) async fn coin_subscribers(&self, coin: CoinId) -> Result<Vec<MineJob>> {
        let rows: Vec<MineJobRow> = fetch_all(
            &self.db.connection(),
            &format!("SELECT {MINE_COLUMNS} WHERE mining_subscribers.coin_id = ?1 ORDER BY mining_subscribers.id"),
            params![coin.0],
        )
        .await?;

        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub(crate) async fn computer_subscribers(&self, computer: ComputerId) -> Result<Vec<MineJob>> {
        let rows: Vec<MineJobRow> = fetch_all(
            &self.db.connection(),
            &format!("SELECT {MINE_COLUMNS} WHERE mining_subscribers.computer_id = ?1 ORDER BY mining_subscribers.id"),
            params![computer.0],
        )
        .await?;

        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub(crate) async fn remove_mine_subscriber(&self, id: WorkId) -> Result<bool> {
        let Some(row) = id
            .value()
            .checked_sub(MINE_BASE.value())
            .filter(|row| *row < (1 << 40))
            .map(u64::cast_signed)
        else {
            return Ok(false);
        };

        Ok(execute(
            &self.db.connection(),
            "DELETE FROM mining_subscribers WHERE id = ?1",
            params![row],
        )
        .await?
            > 0)
    }
}
