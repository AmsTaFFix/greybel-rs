use greyhack_world_assets::GameTextTable;

use crate::protocol::MissionFailure;

pub(super) fn format_mission_failure(failure: MissionFailure) -> String {
    match failure {
        MissionFailure::NotAMissionShop | MissionFailure::NoMission => GameTextTable::english()
            .get("MISSION_ERROR")
            .unwrap_or("MISSION_ERROR")
            .to_owned(),
        MissionFailure::NoMailAccount => {
            "You must register an email account in order to accept a mission.".to_owned()
        }
    }
}
