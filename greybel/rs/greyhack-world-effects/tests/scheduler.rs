use std::rc::Rc;

use greyhack_world_effects::{QUEUE_TABLES, Routine, Scheduler};
use greyhack_world_storage::sql::{execute, fetch_value};
use turso::params;

use crate::support::scheduler::{count, create_window, greet, run_all};
use crate::support::{Counter, Greeting, create_host, create_scheduler};

#[tokio::test]
async fn should_run_routines_due_in_the_same_second_by_id() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    let first_routine = greet(&scheduler, &host, 10, "first").await;
    let second_routine = greet(&scheduler, &host, 10, "second").await;
    let third_routine = greet(&scheduler, &host, 10, "third").await;

    let output = run_all(&scheduler, &mut host, 10).await;

    assert!(first_routine < second_routine && second_routine < third_routine);
    assert_eq!(output, ["first", "second", "third"]);
}

#[tokio::test]
async fn should_run_routines_by_due_second_before_id() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    greet(&scheduler, &host, 30, "late id, early").await;
    greet(&scheduler, &host, 20, "early id, early").await;
    greet(&scheduler, &host, 20, "early id, late").await;

    let output = run_all(&scheduler, &mut host, 30).await;

    assert_eq!(
        output,
        ["early id, early", "early id, late", "late id, early"]
    );
}

#[tokio::test]
async fn should_run_a_lower_kind_code_first_when_equally_late() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    count(&scheduler, &host, 10, 7).await;
    greet(&scheduler, &host, 10, "hello").await;

    let output = run_all(&scheduler, &mut host, 10).await;

    assert_eq!(output, ["hello", "7"]);
}

#[tokio::test]
async fn should_raise_the_priority_of_late_routines() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    count(&scheduler, &host, 0, 1).await;
    greet(&scheduler, &host, 300, "fresh").await;

    let output = run_all(&scheduler, &mut host, 300).await;

    assert_eq!(output, ["1", "fresh"]);
}

#[tokio::test]
async fn should_not_run_routines_that_are_not_due() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    greet(&scheduler, &host, 11, "later").await;

    let output = run_all(&scheduler, &mut host, 10).await;
    let next_due_time = scheduler.next_due_time(&host.conn).await.unwrap();

    assert!(output.is_empty());
    assert_eq!(next_due_time, Some(11));
}

#[tokio::test]
async fn should_dispatch_each_routine_to_the_kind_of_its_code() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    count(&scheduler, &host, 1, 42).await;
    greet(&scheduler, &host, 2, "hi").await;

    run_all(&scheduler, &mut host, 10).await;

    assert_eq!(host.log(), ["greet hi with 1 queued", "count 42"]);
}

#[tokio::test]
async fn should_remove_the_queue_row_before_the_handler_runs() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    greet(&scheduler, &host, 1, "only").await;

    run_all(&scheduler, &mut host, 1).await;

    assert_eq!(host.log(), ["greet only with 0 queued"]);
}

#[tokio::test]
async fn should_remove_a_routine_whose_handler_failed() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);
    let conn = host.conn.clone();

    greet(&scheduler, &host, 1, "fail").await;

    let result = scheduler.run_next_due_entry(&conn, create_window(1)).await;

    assert_eq!(result.unwrap_err().to_string(), "the greeting failed");
    assert_eq!(scheduler.next_due_time(&conn).await.unwrap(), None);
}

#[tokio::test]
async fn should_cancel_a_routine_with_its_data() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    let cancelled_routine = greet(&scheduler, &host, 1, "cancelled").await;

    greet(&scheduler, &host, 1, "kept").await;

    let first_cancel = scheduler
        .cancel(&host.conn, cancelled_routine)
        .await
        .unwrap();
    let second_cancel = scheduler
        .cancel(&host.conn, cancelled_routine)
        .await
        .unwrap();
    let rows = fetch_value::<i64>(&host.conn, "SELECT COUNT(*) FROM routine_greetings", ())
        .await
        .unwrap();
    let output = run_all(&scheduler, &mut host, 1).await;

    assert!(first_cancel);
    assert!(!second_cancel);
    assert_eq!(rows, Some(1));
    assert_eq!(output, ["kept"]);
}

#[tokio::test]
async fn should_delete_a_routine_whose_data_is_missing() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    greet(&scheduler, &host, 1, "orphan").await;
    greet(&scheduler, &host, 2, "kept").await;
    execute(
        &host.conn,
        "DELETE FROM routine_greetings WHERE text = ?1",
        params!["orphan"],
    )
    .await
    .unwrap();

    let output = run_all(&scheduler, &mut host, 5).await;
    let queued_count = fetch_value::<i64>(&host.conn, "SELECT COUNT(*) FROM routines", ())
        .await
        .unwrap();

    assert_eq!(output, ["kept"]);
    assert_eq!(queued_count, Some(0));
}

#[tokio::test]
async fn should_delete_a_routine_of_an_unregistered_kind_when_selected() {
    let mut host = create_host().await;
    let scheduler = create_scheduler(&host);

    execute(
        &host.conn,
        "INSERT INTO routines (at, kind) VALUES (1, 'unknown')",
        (),
    )
    .await
    .unwrap();
    greet(&scheduler, &host, 2, "known").await;

    let entry_count = scheduler.entries(&host.conn).await.unwrap().len();
    let output = run_all(&scheduler, &mut host, 5).await;
    let queued_count = fetch_value::<i64>(&host.conn, "SELECT COUNT(*) FROM routines", ())
        .await
        .unwrap();

    assert_eq!(entry_count, 1);
    assert_eq!(output, ["known"]);
    assert_eq!(queued_count, Some(0));
}

#[tokio::test]
async fn should_list_entries_with_their_data_in_due_order() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);

    let late_routine = greet(&scheduler, &host, 9, "late").await;
    let count_id = count(&scheduler, &host, 3, 8).await;
    let early_routine = greet(&scheduler, &host, 3, "early").await;

    let entries = scheduler.entries(&host.conn).await.unwrap();

    let summary: Vec<_> = entries
        .iter()
        .map(|entry| (entry.id, entry.due_time, entry.key))
        .collect();

    assert_eq!(
        summary,
        [
            (count_id, 3, Counter::KEY),
            (early_routine, 3, Greeting::KEY),
            (late_routine, 9, Greeting::KEY)
        ]
    );
    assert_eq!(entries[0].data::<i64>(), Some(&8));
    assert_eq!(entries[0].data::<String>(), None);
    assert_eq!(
        entries[1].data::<String>().map(String::as_str),
        Some("early")
    );
    assert_eq!(
        entries
            .into_iter()
            .nth(2)
            .unwrap()
            .into_data::<String>()
            .as_deref(),
        Some("late")
    );
}

#[tokio::test]
async fn should_run_at_most_the_budget_and_call_back_after_each() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);
    let conn = host.conn.clone();

    greet(&scheduler, &host, 1, "a").await;
    greet(&scheduler, &host, 2, "b").await;
    greet(&scheduler, &host, 3, "c").await;

    let run_count = scheduler
        .run_due(&conn, create_window(10), 2, |entry| {
            let mut state = host.state.borrow_mut();

            state.log.push(format!("after {}", entry.id.value()));
            state.output.push("called".to_owned());
        })
        .await
        .unwrap();

    assert_eq!(run_count, 2);
    assert_eq!(host.state.borrow().output, ["a", "called", "b", "called"]);
    assert_eq!(scheduler.next_due_time(&conn).await.unwrap(), Some(3));
}

#[tokio::test]
async fn should_report_the_earliest_due_second() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);

    assert_eq!(scheduler.next_due_time(&host.conn).await.unwrap(), None);

    greet(&scheduler, &host, 50, "b").await;
    greet(&scheduler, &host, 20, "a").await;

    let next_due_time = scheduler.next_due_time(&host.conn).await.unwrap();

    assert_eq!(next_due_time, Some(20));
}

#[tokio::test]
async fn should_list_the_tables_of_the_registered_kinds_in_registration_order() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);

    let tables: Vec<_> = scheduler
        .kind_tables()
        .iter()
        .flat_map(|set| set.tables())
        .copied()
        .collect();

    assert_eq!(tables, ["routine_greetings", "routine_counters"]);
    assert_eq!(QUEUE_TABLES.tables(), ["routines"]);
}

#[tokio::test]
#[should_panic(expected = "routine kind key test.greeting is registered twice")]
async fn should_reject_a_kind_registered_twice() {
    let host = create_host().await;
    let scheduler = create_scheduler(&host);

    scheduler.register(Rc::new(Greeting::new(&host)));
}

#[tokio::test]
#[should_panic(expected = "routine kind key test.greeting is not registered")]
async fn should_reject_scheduling_an_unregistered_kind() {
    let scheduler = Scheduler::new();
    let host = create_host().await;

    let _ = scheduler
        .schedule::<Greeting>(&host.conn, 1, &"x".to_owned())
        .await;
}
