use greyhack_behaviour::{AlarmConfig, Lateness, NpcSchedule, Rng, SECONDS_PER_DAY};

use crate::support::npc_schedule::create_schedule;

#[test]
fn should_use_half_open_weekday_work_blocks_and_rest_on_weekends() {
    // 03/Jan/2000 00:00 is 946,857,600 Unix seconds; worlds begin at 06:00.
    let monday = 946_857_600;
    let schedule = create_schedule(true, 0, 0);

    assert!(!schedule.is_in_work_block(monday + 7 * 3_600 + 29 * 60));
    assert!(schedule.is_in_work_block(monday + 7 * 3_600 + 30 * 60));
    assert!(schedule.is_in_work_block(monday + 11 * 3_600 + 29 * 60));
    assert!(!schedule.is_in_work_block(monday + 11 * 3_600 + 30 * 60));
    assert!(schedule.is_in_work_block(monday + 12 * 3_600));
    assert!(!schedule.is_in_work_block(monday + 16 * 3_600));
    assert!(!schedule.is_in_work_block(monday + 5 * SECONDS_PER_DAY + 12 * 3_600));
    assert!(!schedule.is_in_work_block(monday + 6 * SECONDS_PER_DAY + 12 * 3_600));
}

#[test]
fn should_carry_night_work_over_midnight_and_evaluate_at_the_next_boundary() {
    let monday = 946_857_600;
    let schedule = create_schedule(false, 0, 0);

    assert!(schedule.is_in_work_block(monday + 20 * 3_600 + 30 * 60));
    assert!(schedule.is_in_work_block(monday + SECONDS_PER_DAY + 15 * 60));
    assert_eq!(
        schedule.find_next_boundary(monday + 23 * 3_600),
        monday + SECONDS_PER_DAY + 30 * 60
    );
    assert_eq!(
        schedule.find_next_boundary(monday + 5 * SECONDS_PER_DAY + 23 * 3_600),
        monday + 7 * SECONDS_PER_DAY + 20 * 3_600 + 30 * 60
    );
}

#[test]
fn should_draw_the_games_quarter_hour_offsets() {
    let mut rng = Rng::new(7);
    let day = NpcSchedule::new(&mut rng, true);
    let night = NpcSchedule::new(&mut rng, false);

    for schedule in [&day, &night] {
        assert_eq!((schedule.work1_start() - 1_800) % 900, 0);
    }

    assert!(matches!(day.work1_start() - 1_800, 25_200..=27_900));
    assert!(matches!(night.work1_start() - 1_800, 72_000..=74_700));
}

#[test]
fn should_read_back_the_schedule_it_stores() {
    let schedule = NpcSchedule::new(&mut Rng::new(3), false);
    let stored_schedule = NpcSchedule::from_schedule(
        schedule.work1_start(),
        schedule.work2_start(),
        schedule.walk_to_appliance(),
    );

    assert_eq!(stored_schedule, schedule);
}

#[test]
fn should_be_at_work_through_the_break_between_work_blocks() {
    let monday = 946_857_600;
    let day = create_schedule(true, 0, 0);
    let night = create_schedule(false, 0, 0);

    assert!(!day.is_at_work(monday + 7 * 3_600 + 29 * 60));
    assert!(day.is_at_work(monday + 7 * 3_600 + 30 * 60));
    assert!(!day.is_in_work_block(monday + 11 * 3_600 + 45 * 60));
    assert!(day.is_at_work(monday + 11 * 3_600 + 45 * 60));
    assert!(day.is_at_work(monday + 15 * 3_600 + 59 * 60));
    assert!(!day.is_at_work(monday + 16 * 3_600));
    assert!(!day.is_at_work(monday + 5 * SECONDS_PER_DAY + 12 * 3_600));
    assert!(night.is_at_work(monday + SECONDS_PER_DAY + 30 * 60));
    assert!(!night.is_at_work(monday + 12 * 3_600));
}

#[test]
fn should_be_late_from_the_commute_of_the_late_day_until_its_end() {
    let monday = 946_857_600;
    let commute = 7 * 3_600;
    let late_until = Some(monday + SECONDS_PER_DAY + 10 * 3_600);
    let is_late = |at| Lateness::calculate(late_until, commute, at);

    assert_eq!(
        is_late(monday + 8 * 3_600),
        Lateness {
            is_late: false,
            is_complete: false
        }
    );
    assert!(!is_late(monday + SECONDS_PER_DAY + commute - 1).is_late);
    assert!(is_late(monday + SECONDS_PER_DAY + commute).is_late);
    assert_eq!(
        is_late(monday + SECONDS_PER_DAY + 10 * 3_600),
        Lateness {
            is_late: false,
            is_complete: true
        }
    );
    assert_eq!(
        Lateness::calculate(None, commute, monday),
        Lateness {
            is_late: false,
            is_complete: false
        }
    );
}

#[test]
fn should_be_late_until_the_alarm_at_most_three_hours_after_the_commute() {
    let monday = 946_857_600;
    let work_start = 7 * 3_600 + 1_800;
    let create_alarm = |hour, minute, is_deleted| AlarmConfig {
        hour,
        minute,
        is_modified: true,
        is_deleted,
    };

    assert_eq!(
        create_alarm(7, 30, false).calculate_late_until(work_start, monday + 6 * 3_600),
        None
    );
    assert_eq!(
        create_alarm(9, 0, false).calculate_late_until(work_start, monday + 6 * 3_600),
        Some(monday + 9 * 3_600)
    );
    assert_eq!(
        create_alarm(11, 0, false).calculate_late_until(work_start, monday + 6 * 3_600),
        Some(monday + 10 * 3_600)
    );
    assert_eq!(
        create_alarm(0, 0, true).calculate_late_until(work_start, monday + 7 * 3_600),
        Some(monday + 10 * 3_600)
    );
    assert_eq!(
        create_alarm(0, 0, true).calculate_late_until(work_start, monday + 7 * 3_600 + 1),
        Some(monday + SECONDS_PER_DAY + 10 * 3_600)
    );
}

#[test]
fn should_look_at_the_npc_at_the_earliest_of_boundary_forced_login_and_late_until() {
    let monday = 946_857_600;
    let schedule = create_schedule(true, 0, 0);
    let boundary = schedule.find_next_boundary(monday);

    assert_eq!(schedule.find_next_switch(None, None, monday), boundary);
    assert_eq!(
        schedule.find_next_switch(Some(monday + 60), None, monday),
        monday + 60
    );
    assert_eq!(
        schedule.find_next_switch(Some(monday), None, monday),
        boundary
    );
    assert_eq!(
        schedule.find_next_switch(None, Some(monday + 120), monday),
        monday + 120
    );
    assert_eq!(
        schedule.find_next_switch(Some(monday + 60), Some(monday), monday),
        monday + 60
    );
}
