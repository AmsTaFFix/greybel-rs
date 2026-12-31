use greybel_terminal_extension::{Command, TransactionBuffer, TransactionStatus, TransactionStep};

use crate::support::TransactionFixture;

#[test]
fn should_run_the_shared_transaction_cases() {
    for case in TransactionFixture::read_all() {
        let run = case.run();

        assert_eq!(run.results, case.results, "{}", case.name);
        assert_eq!(run.execution_names, case.execution_names, "{}", case.name);
        assert_eq!(run.rejection_names, case.rejection_names, "{}", case.name);

        if let Some(image_ids) = &case.image_ids {
            assert_eq!(&run.image_ids, image_ids, "{}", case.name);
        }
    }
}

#[test]
fn should_run_requests_at_once_inside_a_transaction() {
    let mut buffer = TransactionBuffer::default();
    let now = std::time::Duration::ZERO;

    buffer.receive(Command::Begin { transaction: 1 }, now, 0);

    assert_eq!(
        buffer.receive(Command::TextSize { request: 2 }, now, 0),
        TransactionStep::Execute(Command::TextSize { request: 2 })
    );

    let TransactionStep::Report(result) = buffer.receive(
        Command::Commit {
            transaction: 1,
            command_count: 1,
        },
        now,
        0,
    ) else {
        panic!("a result without commands");
    };

    assert_eq!(result.status, TransactionStatus::Incomplete);
    assert!(!buffer.is_open());
}

#[test]
fn should_discard_the_open_transaction_without_a_result() {
    let mut buffer = TransactionBuffer::default();
    let now = std::time::Duration::ZERO;

    buffer.receive(Command::Begin { transaction: 1 }, now, 0);
    buffer.clear();

    assert!(!buffer.is_open());
    assert_eq!(
        buffer.receive(Command::Show, now, 0),
        TransactionStep::Execute(Command::Show)
    );
}
