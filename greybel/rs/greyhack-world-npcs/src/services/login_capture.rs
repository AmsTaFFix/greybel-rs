use greyhack_world_core::{ComputerId, Result};
use greyhack_world_effects::BoxFuture;

pub trait NpcLoginCapture {
    /// Records on path sniffers before forcing the NPC online (Grey Hack `Persona.ProcesaIngenieraSocial`).
    fn record_npc_login<'a>(
        &'a self,
        computer: ComputerId,
        user: &'a str,
    ) -> BoxFuture<'a, Result<()>>;
}
