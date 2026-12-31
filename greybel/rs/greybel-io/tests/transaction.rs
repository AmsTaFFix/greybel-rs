use std::time::Duration;

use greybel_io::Key;
use greybel_terminal_extension::{
    Command, CommandBatch, Response, TransactionResult, TransactionStatus,
};

use crate::support::extension_io::ExtensionIo;
use crate::support::terminal_extension::TransactionTerminal;

const PALETTE: Command = Command::Palette {
    first: 0,
    colors: Vec::new(),
};

fn result(transaction: u32, status: TransactionStatus, arrival_count: u32) -> TransactionResult {
    TransactionResult {
        transaction,
        status,
        arrival_count,
        failures: Vec::new(),
    }
}

#[test]
fn should_pass_a_transactions_commands_on_at_its_commit() {
    let terminal = TransactionTerminal::new();
    let first = CommandBatch::write_commands(&[Command::Begin { transaction: 1 }, PALETTE]);
    let second = CommandBatch::write_commands(&[
        Command::Show,
        Command::Commit {
            transaction: 1,
            command_count: 2,
        },
    ]);

    terminal.print(&first);
    terminal.print(&second);

    assert_eq!(
        *terminal.recorder.texts.borrow(),
        [
            CommandBatch::write_commands(&[Command::Begin { transaction: 1 }]),
            CommandBatch::write_commands(&[
                PALETTE,
                Command::Show,
                Command::Commit {
                    transaction: 1,
                    command_count: 2
                }
            ])
        ]
    );
    assert_eq!(*terminal.recorder.originals.borrow(), [first, second]);

    let mut transaction = result(1, TransactionStatus::Success, 2);

    transaction
        .failures
        .push(greybel_terminal_extension::Failure {
            kind: Command::Show.index(),
        });

    assert_eq!(*terminal.recorder.transactions.borrow(), [transaction]);
}

#[test]
fn should_pass_nothing_of_an_incomplete_transaction_on() {
    let terminal = TransactionTerminal::new();

    terminal.print(&CommandBatch::write_commands(&[
        Command::Begin { transaction: 2 },
        PALETTE,
        Command::Commit {
            transaction: 2,
            command_count: 3,
        },
    ]));

    assert_eq!(
        *terminal.recorder.texts.borrow(),
        [CommandBatch::write_commands(&[
            Command::Begin { transaction: 2 },
            Command::Commit {
                transaction: 2,
                command_count: 3
            }
        ])]
    );
    assert_eq!(
        *terminal.recorder.transactions.borrow(),
        [result(2, TransactionStatus::Incomplete, 1)]
    );
}

#[test]
fn should_print_lines_without_transactions_as_they_are() {
    let terminal = TransactionTerminal::new();
    let line = format!("text\n{}", CommandBatch::write_commands(&[Command::Show]));

    terminal.print(&line);

    assert_eq!(*terminal.recorder.texts.borrow(), [line]);
    assert!(terminal.recorder.originals.borrow().is_empty());
}

#[test]
fn should_respond_to_a_commit_request_with_its_result_and_show_its_commands() {
    let terminal = TransactionTerminal::new();

    terminal.print(&CommandBatch::write_commands(&[
        Command::Begin { transaction: 3 },
        PALETTE,
    ]));

    let response = ExtensionIo::send_request(
        &terminal.io,
        &[Command::Commit {
            transaction: 3,
            command_count: 1,
        }],
    )
    .expect("a response");

    assert_eq!(
        ExtensionIo::read_response(&response),
        Response::Transaction {
            result: result(3, TransactionStatus::Success, 1)
        }
    );
    assert_eq!(
        terminal.recorder.texts.borrow().last(),
        Some(&CommandBatch::write_commands(&[
            PALETTE,
            Command::Commit {
                transaction: 3,
                command_count: 1
            }
        ]))
    );
    assert_eq!(
        *terminal.recorder.transactions.borrow(),
        [result(3, TransactionStatus::Success, 1)]
    );
}

#[test]
fn should_put_transaction_results_into_snapshots() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(
        &terminal.io,
        &[Command::Hello {
            request: 1,
            version: 1,
        }],
    );
    terminal.print(&CommandBatch::write_commands(&[
        Command::Begin { transaction: 4 },
        Command::Commit {
            transaction: 4,
            command_count: 0,
        },
    ]));

    assert_eq!(terminal.poll_key(Key::Char('b')).transactions, [4]);
}

#[test]
fn should_abandon_a_transaction_without_commit_after_30_seconds() {
    let terminal = TransactionTerminal::new();

    terminal.print(&CommandBatch::write_commands(&[
        Command::Begin { transaction: 5 },
        PALETTE,
    ]));
    terminal.clock.advance(Duration::from_secs(30));

    terminal.print(&CommandBatch::write_commands(&[Command::Show]));

    assert_eq!(
        *terminal.recorder.transactions.borrow(),
        [result(5, TransactionStatus::Abandonment, 1)]
    );
    assert_eq!(
        terminal.recorder.texts.borrow().last(),
        Some(&CommandBatch::write_commands(&[Command::Show]))
    );
}
