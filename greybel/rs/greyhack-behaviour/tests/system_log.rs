use greyhack_behaviour::{LogAction, MAX_LOG_ENTRIES, SystemLog};

use crate::support::system_log::create_entry;

#[test]
fn should_serialize_the_game_format() {
    let mut log = SystemLog::default();

    log.add(create_entry(LogAction::Shell, "1.2.3.4"));

    let json = log.to_json();

    assert_eq!(
        json,
        r#"{"contentLog":[{"action":2,"ip":"1.2.3.4","fecha":"01/Dec/2000 - 06:00","puerto":22,"file":"","bounceIp":"","playerNetID":"abc","tutorial":false,"tokenTrace":"token"}]}"#
    );
}

#[test]
fn should_read_back_what_it_serialized() {
    let mut log = SystemLog::default();

    log.add(create_entry(LogAction::Open, "1.2.3.4"));
    log.add(create_entry(LogAction::Remove, "5.6.7.8"));

    let parsed_log = SystemLog::parse(&log.to_json());

    assert_eq!(parsed_log, Some(log));
}

#[test]
fn should_read_an_empty_content_as_an_empty_log() {
    assert_eq!(SystemLog::parse(""), Some(SystemLog::default()));
    assert_eq!(SystemLog::parse("not a log"), None);
}

#[test]
fn should_keep_the_newest_entries() {
    let mut log = SystemLog::default();

    for index in 0..MAX_LOG_ENTRIES + 3 {
        log.add(create_entry(LogAction::Open, &index.to_string()));
    }

    assert_eq!(log.content_log.len(), MAX_LOG_ENTRIES);
    assert_eq!(log.content_log[0].ip, "3");
    assert_eq!(
        log.content_log.last().unwrap().ip,
        (MAX_LOG_ENTRIES + 2).to_string()
    );
}
