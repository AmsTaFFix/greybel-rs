use greyhack_behaviour::{SECONDS_PER_DAY, day_of_year};
use greyhack_world_storage::sql::{execute, fetch_all, fetch_value};
use greyhack_world_storage::{Migration, MigrationFuture, MigrationStep};
use turso::{Connection, params};

pub(crate) const VERSION: u32 = 2;

pub(crate) const MIGRATIONS: &[Migration] = &[Migration {
    description: "Grey Hack 0.9.7442 replaces the wake-up time and alarm day with a late-until date",
    step: MigrationStep::Rust(LateUntilMigration::run),
}];

struct LateUntilMigration;

impl LateUntilMigration {
    fn run(conn: &Connection) -> MigrationFuture<'_> {
        Box::pin(async move {
            conn.execute_batch("ALTER TABLE npcs ADD COLUMN late_until INTEGER;")
                .await?;

            let now = fetch_value::<i64>(conn, "SELECT elapsed_seconds FROM world_meta", ())
                .await?
                .map_or(0, i64::cast_unsigned);
            let rows: Vec<(i64, i64, i64)> = fetch_all(
                conn,
                "SELECT person_id, wake_up_time, day_alarm FROM npcs WHERE wake_up_time IS NOT NULL",
                (),
            )
            .await?;

            for (person, wake_up, day_alarm) in rows {
                if let Some(late_until) =
                    Self::convert(wake_up.cast_unsigned(), day_alarm.cast_unsigned(), now)
                {
                    execute(
                        conn,
                        "UPDATE npcs SET late_until = ?2 WHERE person_id = ?1",
                        params![person, late_until.cast_signed()],
                    )
                    .await?;
                }
            }

            conn.execute_batch(
                "ALTER TABLE npcs DROP COLUMN wake_up_time;
ALTER TABLE npcs DROP COLUMN day_alarm;",
            )
            .await
        })
    }

    /// Grey Hack 0.9.7398 waited for `wake_up`, seconds from midnight, from the alarm day on.
    fn convert(wake_up: u64, day_alarm: u64, now: u64) -> Option<u64> {
        let today = u64::from(day_of_year(now));
        let midnight = now / SECONDS_PER_DAY * SECONDS_PER_DAY;

        if day_alarm == today + 1 {
            Some(midnight + SECONDS_PER_DAY + wake_up)
        } else if day_alarm <= today {
            Some(midnight + wake_up)
        } else {
            None
        }
    }
}
