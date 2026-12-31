use greyhack_world_effects::Event;

pub(crate) struct FirstEvent(pub(crate) u32);
impl Event for FirstEvent {}

pub(crate) struct SecondEvent(pub(crate) u32);
impl Event for SecondEvent {}
