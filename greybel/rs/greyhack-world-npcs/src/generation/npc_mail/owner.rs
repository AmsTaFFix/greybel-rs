use greyhack_behaviour::CompanyAlign;

use super::Colleague;

#[derive(Debug, Clone)]
pub(crate) struct Owner {
    pub colleague: Colleague,
    /// Grey Hack `NPCSchedule.GetActivityTimeStart(Activity.DescansoBreve)`, seconds from midnight.
    pub break_start: u64,
    pub company_align: CompanyAlign,
    /// Grey Hack `NpcInfo.GetDayZeroContact`, a mail address.
    pub day_zero_contact: Option<String>,
}
