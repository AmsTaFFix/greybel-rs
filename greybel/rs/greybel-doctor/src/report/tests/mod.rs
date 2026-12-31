use greyhack_setup::Feature;

use super::{Check, CheckId, CheckState, DoctorReport, Fix};

fn create_fixes() -> [Fix; 8] {
    let version = || "1.0.0".to_owned();

    [
        Fix::UpdateGreybel { version: version() },
        Fix::InstallToolchain { version: version() },
        Fix::UpdateDaemon { version: version() },
        Fix::StopDaemon { pid: 4242 },
        Fix::InstallBepInEx { major: 5 },
        Fix::InstallHook { version: version() },
        Fix::RemoveDuplicateSteamApi,
        Fix::SetFeatures {
            features: vec![Feature::TerminalExtension],
        },
    ]
}

#[test]
fn should_name_each_fix_as_its_json_does() {
    for fix in create_fixes() {
        let report = DoctorReport {
            checks: vec![Check::new(CheckId::Hook, CheckState::Problem, "Hook", "").with_fix(fix)],
        };
        let json = report.to_json();
        let id = report.checks[0].fix.as_ref().expect("a fix").id();

        assert!(json.contains(&format!("\"{id}\"")), "{json}");
        assert_eq!(DoctorReport::read(&json).expect("a report"), report);
    }
}

#[test]
fn should_order_the_update_of_greybel_first() {
    let report = DoctorReport {
        checks: create_fixes()
            .into_iter()
            .rev()
            .map(|fix| Check::new(CheckId::Hook, CheckState::Problem, "Hook", "").with_fix(fix))
            .collect(),
    };

    assert_eq!(report.fixes()[0].id(), "update-greybel");
    assert_eq!(report.fixes()[1].id(), "set-features");
    assert_eq!(
        report.find_fix("install-bepinex"),
        Some(&Fix::InstallBepInEx { major: 5 })
    );
}

#[test]
fn should_write_the_ids_in_kebab_case() {
    let report = DoctorReport {
        checks: vec![Check::new(
            CheckId::DaemonVersion,
            CheckState::Ok,
            "Daemon",
            "greybel 1.0.0",
        )],
    };

    assert_eq!(
        report.to_json(),
        r#"{"checks":[{"id":"daemon-version","area":"daemon","state":"ok","title":"Daemon","detail":"greybel 1.0.0","fix":null,"manual":null}]}"#
    );
}
