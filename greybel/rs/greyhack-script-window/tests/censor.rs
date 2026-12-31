use greyhack_script_window::{Censor, CensorMode};

use crate::support::censor::CensorCase;

#[test]
fn should_censor_as_the_game_regexes_do() {
    let cases: Vec<CensorCase> =
        serde_json::from_str(include_str!("fixtures/censor.json")).expect("the fixtures are JSON");
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let censor = Censor::from_modes(case.modes.iter().map(|mode| match mode.as_str() {
                "ip" => CensorMode::Ip,
                "url" => CensorMode::Url,
                "email" => CensorMode::Email,
                _ => CensorMode::Bank,
            }));
            let actual = censor.apply(&case.text);

            (actual != case.output).then(|| {
                format!(
                    "{:?} {:?}: {actual:?}, expected {:?}",
                    case.modes, case.text, case.output
                )
            })
        })
        .collect();

    assert_eq!(cases.len(), 80);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn should_leave_text_alone_without_modes() {
    assert_eq!(
        Censor::default().apply("1.2.3.4 www.x.com a@b.com acct1234-x.com"),
        "1.2.3.4 www.x.com a@b.com acct1234-x.com"
    );
}
