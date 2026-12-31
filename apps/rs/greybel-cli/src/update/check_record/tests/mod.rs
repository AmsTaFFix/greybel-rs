use super::*;

#[test]
fn should_read_the_record_greybel_3_1_wrote() {
    let record = UpdateCheckRecord::read(r#"{"lastCheck":1763900000,"version":"3.1.0"}"#);

    assert_eq!(
        record,
        Some(UpdateCheckRecord {
            last_check: 1_763_900_000,
            version: Some("3.1.0".to_owned()),
        })
    );
    assert_eq!(
        UpdateCheckRecord::read(r#"{"lastCheck":1763900000,"version":null}"#)
            .map(|record| record.version),
        Some(None)
    );
    assert_eq!(
        UpdateCheckRecord::read(r#"{"lastCheck":1763900000,"version":"3.1.0","later":1}"#)
            .map(|record| record.version),
        Some(Some("3.1.0".to_owned()))
    );
}

#[test]
fn should_write_the_record_as_greybel_3_1_reads_it() {
    let record = UpdateCheckRecord {
        last_check: 1_763_900_000,
        version: None,
    };

    assert_eq!(
        record.to_json(),
        r#"{"lastCheck":1763900000,"version":null}"#
    );
    assert_eq!(UpdateCheckRecord::read(&record.to_json()), Some(record));
}
