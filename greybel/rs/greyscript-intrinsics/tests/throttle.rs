use std::cell::Cell;
use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_interpreter::InterpreterOptions;
use greybel_test_support::interpreter::{create_inline_provider, create_snapshot_options};
use greybel_test_support::local::run_local;
use greyscript_intrinsics::GreyHackInterpreter;

use crate::support::throttle::{create_throttling_server, pass, settle};

#[test]
fn should_pause_a_throttled_program_tree_on_its_clock() {
    run_local(async {
        let clock = ManualClock::new();
        let (stdout, options) = create_snapshot_options();
        let options = InterpreterOptions {
            clock: Rc::new(clock.clone()),
            ..options
        };
        let server = create_throttling_server(500);
        let mut program = GreyHackInterpreter::start(
            &server,
            "player",
            options,
            create_inline_provider("print 1"),
        )
        .await
        .expect("the program starts");
        let finish_status = Rc::new(Cell::new(None));
        let run = Rc::clone(&finish_status);

        tokio::task::spawn_local(async move { run.set(Some(program.run().await.is_ok())) });

        settle().await;
        pass(&clock, 450).await;

        let paused_output = (stdout.text(), finish_status.get());

        pass(&clock, 1_000).await;

        let resumed_output = (stdout.text(), finish_status.get());

        assert_eq!(paused_output, (String::new(), None));
        assert_eq!(resumed_output, ("1".to_owned(), Some(true)));
    });
}
