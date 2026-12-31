use greyhack_world_effects::{WorkEnvelope, WorkId};
use greyhack_world_programs::protocol::ProgramId;
use tokio::sync::oneshot;

use super::{ServerState, ServerWorld};

pub(crate) struct DeferredJob {
    pub(crate) connection: u32,
    pub(crate) program: ProgramId,
    envelope_sender: oneshot::Sender<WorkEnvelope>,
}

impl ServerState {
    pub(crate) fn defer_envelope(
        &self,
        connection: u32,
        program: ProgramId,
        work: WorkId,
    ) -> oneshot::Receiver<WorkEnvelope> {
        let (envelope_sender, receiver) = oneshot::channel();

        self.deferred_jobs.borrow_mut().insert(
            work,
            DeferredJob {
                connection,
                program,
                envelope_sender,
            },
        );

        receiver
    }

    pub(super) fn resolve_jobs(&self, state: &mut ServerWorld, envelopes: Vec<WorkEnvelope>) {
        if envelopes.is_empty() {
            return;
        }

        let owners = state
            .world
            .registry
            .capabilities()
            .resolve_all::<dyn greyhack_world_effects::WorkOwner>();

        state.trees.for_each_mut(|_, tree| {
            for envelope in &envelopes {
                for owner in &owners {
                    owner.clear_tree(envelope.id, tree.state_map_mut());
                }
            }
        });

        let mut jobs = self.deferred_jobs.borrow_mut();

        for envelope in envelopes {
            if let Some(job) = jobs.remove(&envelope.id) {
                let _ = job.envelope_sender.send(envelope);
            }
        }
    }

    pub(crate) async fn cancel_jobs(
        &self,
        state: &mut ServerWorld,
        cancels: impl Fn(&DeferredJob) -> bool,
    ) -> greyhack_world_core::Result<()> {
        let cancellations: Vec<WorkId> = {
            let mut jobs = self.deferred_jobs.borrow_mut();
            let cancellations: Vec<WorkId> = jobs
                .iter()
                .filter(|(_, job)| cancels(job))
                .map(|(&work, _)| work)
                .collect();

            for work in &cancellations {
                jobs.remove(work);
            }

            cancellations
        };

        let owners = state
            .world
            .registry
            .capabilities()
            .resolve_all::<dyn greyhack_world_effects::WorkOwner>();

        state.trees.for_each_mut(|_, tree| {
            for &id in &cancellations {
                for owner in &owners {
                    owner.clear_tree(id, tree.state_map_mut());
                }
            }
        });

        for id in cancellations {
            for owner in &owners {
                if owner.cancel(id).await? {
                    break;
                }
            }
        }

        Ok(())
    }
}
