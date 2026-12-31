use greyhack_behaviour::MILLIS_PER_SECOND;
use greyhack_world_core::WorldError;
use greyhack_world_programs::protocol::{ObjectId, ProgramId};
use tokio::sync::MutexGuard;

use super::budget::Owner;
use super::{ServerState, ServerWorld};

impl ServerState {
    pub(crate) async fn cycle<T>(
        &self,
        apply: impl AsyncFnOnce(&mut ServerWorld) -> T,
        commit: bool,
    ) -> T {
        let mut state = self.lock_cycle().await;
        let result = apply(&mut state).await;

        self.settle(&mut state, commit).await;
        self.send_program_prints();
        self.send_program_ends();

        result
    }

    pub(crate) async fn respond<T>(
        &self,
        connection: u32,
        program: Option<ProgramId>,
        apply: impl AsyncFnOnce(&mut ServerWorld) -> T,
        respond: impl FnOnce(T),
        commit: bool,
    ) {
        let _claim = self.draw(connection, program).await;
        let mut state = self.lock_cycle().await;
        let result = apply(&mut state).await;

        self.settle(&mut state, commit).await;
        self.send_program_prints();
        respond(result);
        self.send_program_ends();
    }

    pub(crate) async fn cycle_for<T>(
        &self,
        connection: u32,
        program: ProgramId,
        apply: impl AsyncFnOnce(&mut ServerWorld) -> T,
    ) -> T {
        let _claim = self.draw(connection, Some(program)).await;

        self.cycle(apply, true).await
    }

    pub(super) async fn draw(
        &self,
        _connection: u32,
        program: Option<ProgramId>,
    ) -> Option<super::budget::Claim<'_>> {
        let tree = self.trees.tree_by_program(program?)?;
        let claim = self.budgets.claim(Owner::Tree(tree));

        self.budgets
            .draw(tree, self.ticks.options.get().operation_cap)
            .await;

        Some(claim)
    }

    pub(crate) fn take_throttle(&self, _connection: u32, program: ProgramId) -> Option<u32> {
        let tree = self.trees.tree_by_program(program)?;

        self.budgets.take_throttle(tree).then(|| {
            u32::try_from(MILLIS_PER_SECOND)
                .expect("value fits the target integer type")
                .div_ceil(self.ticks.options.get().ticks_per_second.max(1))
        })
    }

    pub(crate) fn routine_budget(&self) -> usize {
        self.ticks.options.get().routines
    }

    pub(crate) async fn lock_cycle(&self) -> MutexGuard<'_, ServerWorld> {
        let state = self.world.lock().await;

        if let Err(error) = state.world.begin().await {
            self.record_failure(error);
        }

        state
    }

    pub(crate) fn send_program_prints(&self) {
        for print in self.prints.drain() {
            let Some(tree) = self.trees.tree_by_program(print.program) else {
                continue;
            };
            let connection = self
                .trees
                .get(tree)
                .expect("the indexed tree exists")
                .connection();
            let Some(channel) = self.index.borrow().channel(tree, connection) else {
                continue;
            };

            let _ = channel.send_program_print(&print);
        }
    }

    pub(crate) fn record_failure(&self, error: WorldError) {
        self.failure.replace(Some(error));
    }

    pub(crate) fn release(&self, connection: u32, objects: &[ObjectId]) {
        self.trees.release(connection, objects);
    }

    pub(super) async fn commit(&self, state: &mut ServerWorld) -> bool {
        match state.world.commit().await {
            Ok(()) => true,
            Err(error) => {
                self.record_failure(error);

                false
            }
        }
    }

    pub(crate) async fn save(&self) -> bool {
        if self.database.is_none() {
            return false;
        }

        let mut state = self.lock_cycle().await;

        self.settle(&mut state, true).await && self.failure.take().is_none()
    }

    pub(super) async fn settle(&self, state: &mut ServerWorld, commit: bool) -> bool {
        if let Err(error) = state.world.assembly.events.dispatch_async().await {
            self.record_failure(error.into());
        }

        let reboots = std::mem::take(&mut *self.pending_reboots.borrow_mut());

        self.terminate_ended_programs(state, &reboots).await;

        if !commit {
            if let Err(error) = state.world.rollback().await {
                self.record_failure(error);
            }

            return false;
        }

        let success = self.commit(state).await;

        if success {
            self.resolve_jobs(
                state,
                std::mem::take(&mut *self.pending_envelopes.borrow_mut()),
            );
        }

        success
    }
}
