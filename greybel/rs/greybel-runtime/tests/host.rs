use greybel_documents_memory_provider::MemoryProvider;
use greybel_runtime::Runtime;
use greybel_runtime::protocol::{
    Environment, Exit, LaunchFailure, RunUser, SourceBreakpoint, StopReason,
};

use crate::support::host::{MAIN, create_setup, launch, run};

#[test]
fn runs_a_program_with_its_params_and_input() {
    let setup = create_setup(
        "name = user_input(\"Name: \")\nprint(params[0] + \" \" + name)",
        vec!["Ada"],
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller.launch(launch(false, &["Hello"])).await;

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert_eq!(
            setup.print_log.borrow().last().map(String::as_str),
            Some("Hello Name: Ada")
        );
    });
}

#[test]
fn stops_at_breakpoints_and_inspects_the_program() {
    let mut setup = create_setup("a = 1\nb = a + 1\nprint(b)", Vec::new());

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let set = controller.set_breakpoints(
            &MemoryProvider::create_uri(MAIN).to_string(),
            &[SourceBreakpoint {
                line: 2,
                condition: None,
                hit_condition: None,
                log_message: None,
            }],
        );

        assert!(set[0].verified || set[0].message.is_none());

        let exit = controller.launch(launch(true, &[]));
        let exit = tokio::task::spawn_local(exit);
        let stop = setup.stops.recv().await.expect("a stop");

        assert_eq!(stop.reason, StopReason::Breakpoint);
        assert_eq!(
            stop.location.as_ref().map(|location| location.line),
            Some(2)
        );

        let frames = controller.request_stack_trace().await.expect("a stack");
        let value = controller
            .evaluate("a * 10".to_owned())
            .await
            .expect("an evaluation")
            .expect("a value");

        assert!(!frames.is_empty());
        assert_eq!(value.value, "10");

        controller.resume();

        let exit = exit.await.expect("the launch completes");

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert_eq!(
            setup.print_log.borrow().last().map(String::as_str),
            Some("2")
        );
        assert!(setup.logs.borrow().is_empty());
    });
}

#[test]
fn terminates_a_running_program() {
    let setup = create_setup("i = 0\nwhile true\n  i = i + 1\nend while", Vec::new());

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = tokio::task::spawn_local(controller.launch(launch(false, &[])));

        tokio::task::yield_now().await;
        controller.terminate();

        let exit = exit.await.expect("the launch completes");

        assert!(matches!(exit, Ok(Exit::Termination)), "{exit:?}");
    });
}

#[test]
fn refuses_a_simulated_launch_without_a_world() {
    let mut setup = create_setup("print(1)", Vec::new());

    setup.host.has_worlds = false;

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller.launch(launch(false, &[])).await;

        assert!(matches!(exit, Err(LaunchFailure::Unavailable)), "{exit:?}");
        assert!(setup.print_log.borrow().is_empty());
    });
}

#[test]
fn interrupts_a_program_whose_world_server_closes_the_connection() {
    let setup = create_setup("while true\n  wait(0.01)\nend while", Vec::new());

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller.launch(launch(false, &[]));
        let mut exit = std::pin::pin!(exit);

        while setup.connections.borrow().is_empty() {
            tokio::select! {
                exit = &mut exit => panic!("the program ended: {exit:?}"),
                () = tokio::time::sleep(std::time::Duration::from_millis(10)) => {}
            }
        }

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        setup.connections.borrow()[0].close();

        let exit = tokio::time::timeout(std::time::Duration::from_secs(5), exit)
            .await
            .expect("the program stops");

        assert!(
            matches!(&exit, Ok(Exit::Crash { message, .. }) if message.contains("world server closed the connection")),
            "{exit:?}"
        );
    });
}

#[test]
fn runs_a_simulated_program_as_root() {
    let setup = create_setup(
        "print(active_user + \" \" + home_dir + \" \" + program_path)",
        Vec::new(),
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);
        let mut root = launch(false, &[]);

        if let Environment::Mock { user, .. } = &mut root.environment {
            *user = Some(RunUser::Root);
        }

        tokio::task::spawn_local(runtime.serve());

        let exit = controller.launch(root).await;

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert_eq!(
            setup.print_log.borrow().last().map(String::as_str),
            Some("root /root /root/myprogram")
        );
    });
}
