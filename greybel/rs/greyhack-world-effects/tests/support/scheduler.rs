use greyhack_world_effects::{RoutineId, Window};

use super::{Counter, Greeting, Host, TestScheduler};

pub fn create_window(current_time: u64) -> Window {
    Window {
        current_time,
        priority_raise_interval: 60,
    }
}

pub async fn run_all(scheduler: &TestScheduler, host: &mut Host, now: u64) -> Vec<String> {
    let conn = host.conn.clone();

    while scheduler
        .run_next_due_entry(&conn, create_window(now))
        .await
        .unwrap()
        .is_some()
    {}

    host.state.borrow().output.clone()
}

pub async fn greet(scheduler: &TestScheduler, host: &Host, due_time: u64, text: &str) -> RoutineId {
    scheduler
        .schedule::<Greeting>(&host.conn, due_time, &text.to_owned())
        .await
        .unwrap()
}

pub async fn count(
    scheduler: &TestScheduler,
    host: &Host,
    due_time: u64,
    amount: i64,
) -> RoutineId {
    scheduler
        .schedule::<Counter>(&host.conn, due_time, &amount)
        .await
        .unwrap()
}
