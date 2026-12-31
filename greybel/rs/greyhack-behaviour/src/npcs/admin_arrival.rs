use crate::AdminAbsence;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminArrival {
    Same,
    Remove,
    Recover(AdminAbsence),
}

#[must_use]
pub fn resolve_admin_arrival(current: Option<AdminAbsence>, today: u64) -> AdminArrival {
    let Some(current) = current.filter(|record| !record.is_in_recovery) else {
        return AdminArrival::Same;
    };
    let percent = current.percent_on(today);

    if percent == 0 {
        return AdminArrival::Remove;
    }

    AdminArrival::Recover(AdminAbsence {
        percent,
        recovery_day: Some(today),
        is_in_recovery: true,
    })
}
