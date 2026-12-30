use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::ManualClock;
use greybel_test_support::local::run_local;
use greyhack_behaviour::{START_DATE, SubscriptionKind, TIME_SCALE};
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::{TickOptions, WorldServer};

use crate::support::clock::current_date;
use crate::support::program::{PlayerCurrentDate, ProgramThrottle};
use crate::support::{Notice, connect, create_server_with_clock, settle};

#[test]
fn should_run_the_worlds_clock_fourteen_times_as_fast_as_real_time() {
    run_local(async {
        let clock = ManualClock::new();
        let server = create_server_with_clock(Rc::new(clock.clone()));
        let runtime = connect(&server);
        let session = runtime.start("/bin/date").await;
        let mut dates = Vec::new();

        for advance in [0, 4, 1, 3_600] {
            clock.advance(Duration::from_millis(advance * 1_000 + 500));
            dates.push(
                runtime
                    .channel
                    .send(&PlayerCurrentDate {
                        program: session.program,
                    })
                    .expect("the date is requested")
                    .await
                    .expect("the game server responds"),
            );
        }

        assert_eq!(dates[0], START_DATE);
        assert_eq!(
            dates[1..],
            [
                "03/Jan/2000 - 06:01".to_owned(),
                "03/Jan/2000 - 06:01".to_owned(),
                "03/Jan/2000 - 20:01".to_owned(),
            ]
        );
    });
}

#[test]
fn should_go_on_ticking_after_the_date_was_set() {
    run_local(async {
        let clock = ManualClock::new();
        let server = create_server_with_clock(Rc::new(clock.clone()));

        server.tick().await;
        server
            .change_world(async |world| world.modules.routines.set_date("04/Jan/2000 - 06:00"))
            .await;

        let start = server.world().await.time_seconds();

        clock.advance(Duration::from_secs(1));
        server.tick().await;

        assert_eq!(server.world().await.time_seconds() - start, TIME_SCALE);
    });
}

#[test]
fn should_jump_over_the_ticks_a_late_wake_missed() {
    run_local(async {
        let clock = ManualClock::new();
        let server = create_server_with_clock(Rc::new(clock.clone()));

        server.tick().await;

        let start = server.world().await.time_seconds();

        clock.advance(Duration::from_secs(60));
        server.tick().await;

        assert_eq!(server.world().await.time_seconds() - start, 60 * TIME_SCALE);
    });
}

#[test]
fn should_throttle_a_tree_that_waited_for_its_budget() {
    run_local(async {
        let clock = ManualClock::new();
        let server = create_server_with_clock(Rc::new(clock.clone()));

        server.set_tick_options(TickOptions {
            operations: 1,
            operation_cap: 1,
            ..TickOptions::default()
        });

        let (busy_runtime, other_runtime) = (connect(&server), connect(&server));
        let busy_program = busy_runtime.start("/bin/busy").await.program;
        let other_program = other_runtime.start("/bin/other").await.program;

        current_date(&busy_runtime, busy_program).await;

        let world = server.world().await;
        let waiting_request = current_date(&other_runtime, other_program);

        settle().await;

        let held_request = current_date(&busy_runtime, busy_program);

        settle().await;
        drop(world);
        clock.advance(Duration::from_millis(100));
        held_request.await;
        waiting_request.await;
        settle().await;

        let throttle = Notice::Throttle(ProgramThrottle {
            program: busy_program,
            milliseconds: 72,
        });

        assert_eq!(busy_runtime.notices.borrow().as_slice(), [throttle]);
        assert_eq!(other_runtime.notices.borrow().as_slice(), []);
    });
}

#[test]
fn should_run_the_daily_upkeep_when_a_world_day_passes() {
    run_local(async {
        let clock = ManualClock::new();
        let server = create_server_with_clock(Rc::new(clock.clone()));
        let runtime = connect(&server);
        let _session = runtime.start("/bin/date").await;

        let (coin, initial_price) = server
            .change_world(async |world| {
                let coin = world
                    .modules
                    .economy
                    .coins
                    .coins()
                    .await
                    .unwrap()
                    .swap_remove(0);

                world
                    .modules
                    .economy
                    .market
                    .record_trade(coin.id, 500, 1)
                    .await
                    .unwrap();

                (coin.id, coin.price)
            })
            .await;

        clock.advance(Duration::from_secs(86_400 / TIME_SCALE + 10));
        settle().await;
        settle().await;
        settle().await;

        let final_price = server
            .change_world(async |world| {
                world
                    .modules
                    .economy
                    .coins
                    .coin(coin)
                    .await
                    .unwrap()
                    .unwrap()
                    .price
            })
            .await;

        assert_ne!(
            final_price, initial_price,
            "the daily upkeep recalculated the price"
        );
    });
}

#[test]
fn should_restore_payment_timers_when_a_world_server_opens() {
    run_local(async {
        let database = Database::open_in_memory().await.unwrap();
        let world = World::new(&PlayerOptions::default()).await.unwrap();

        world
            .modules
            .economy
            .bank
            .add_subscription("test", SubscriptionKind::Bank, 50, "")
            .await
            .unwrap();

        let expected = world
            .modules
            .economy
            .bank
            .bank_subscription("test", SubscriptionKind::Bank)
            .await
            .unwrap()
            .unwrap()
            .next_payment_at;

        world
            .handle
            .db()
            .connection()
            .execute("DELETE FROM routines WHERE kind = 'economy.payment'", ())
            .await
            .unwrap();
        world.save_into(&database).await.unwrap();
        drop(world);

        let server = WorldServer::open(database, Rc::new(ManualClock::new_constant()))
            .await
            .unwrap();
        let world = server.world().await;
        let payments: Vec<_> = world
            .modules
            .routines
            .scheduled_routines()
            .await
            .unwrap()
            .into_iter()
            .filter(|routine| routine.key == "economy.payment")
            .collect();

        assert_eq!(payments.len(), 1);
        assert_eq!(payments[0].at, expected);
        assert_eq!(
            payments[0].data::<(String, SubscriptionKind)>(),
            Some(&("test".to_owned(), SubscriptionKind::Bank)),
        );
    });
}
