use greybel_terminal_extension::{Command, CommandBatch};

use crate::support::clear_screen::{
    COMMAND_PROGRAM, COMMIT_PROGRAM, COOLDOWN_PROGRAM, ClearScreenRecord, DELIVERY_PROGRAM,
    DISCARD_PROGRAM,
};

#[test]
fn should_discard_the_text_printed_right_before_clear_screen() {
    let (harness, exit) = ClearScreenRecord::simulate(DISCARD_PROGRAM);

    ClearScreenRecord::assert_discard(&harness, &exit);
}

#[test]
fn should_show_the_text_sent_before_clear_screen_and_clear_it() {
    let (harness, exit) = ClearScreenRecord::simulate(DELIVERY_PROGRAM);

    ClearScreenRecord::assert_delivery(&harness, &exit);
}

#[test]
fn should_count_a_raw_command_discarded_by_clear_screen_as_missing_and_keep_the_librarys() {
    let (harness, exit) = ClearScreenRecord::simulate(COMMAND_PROGRAM);

    ClearScreenRecord::assert_commands(&harness, &exit);
}

#[test]
fn should_show_the_commands_of_a_commit_right_before_clear_screen() {
    let (harness, exit) = ClearScreenRecord::simulate(COMMIT_PROGRAM);
    let shows = harness
        .terminal
        .print_log
        .borrow()
        .iter()
        .flat_map(|text| text.split('\n'))
        .filter_map(CommandBatch::read_commands)
        .flatten()
        .filter(|command| matches!(command, Ok(Command::Show)))
        .count();

    ClearScreenRecord::assert_commit(&harness, &exit);
    assert_eq!(shows, 1);
}

#[test]
fn should_fail_at_a_second_clear_screen_within_a_tenth_of_a_second() {
    let (_, exit) = ClearScreenRecord::simulate(COOLDOWN_PROGRAM);

    ClearScreenRecord::assert_cooldown(&exit, "");
}
