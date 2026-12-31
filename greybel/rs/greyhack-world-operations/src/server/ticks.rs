use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

use greyhack_behaviour::{TIME_SCALE, calculate_time_after_ticks};

use super::ServerState;
use super::budget::Owner;
use crate::connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickOptions {
    pub ticks_per_second: u32,
    pub routines: usize,
    pub operations: u32,
    pub operation_cap: u32,
}

impl Default for TickOptions {
    fn default() -> Self {
        Self {
            ticks_per_second: u32::try_from(TIME_SCALE)
                .expect("value fits the target integer type"),
            routines: 64,
            operations: 32,
            operation_cap: 256,
        }
    }
}

#[derive(Default)]
pub(super) struct TickState {
    pub(super) options: Cell<TickOptions>,
    started_flag: Cell<bool>,
    anchor: Cell<Option<(Duration, u32)>>,
    count: Cell<u64>,
    ticks_since_commit: Cell<u64>,
    skip: Cell<u32>,
    backoff: Cell<u32>,
}

const MAX_BACKOFF: u32 = 64;

impl ServerState {
    pub(super) fn start_ticks(self: &Rc<Self>, spawn: &connection::Spawner) {
        if self.ticks.started_flag.replace(true) {
            return;
        }

        if self.ticks.anchor.get().is_none() {
            let rate = self.ticks.options.get().ticks_per_second.max(1);

            self.ticks.anchor.set(Some((self.clock.now(), rate)));
        }

        let state = Rc::downgrade(self);

        spawn(Box::pin(async move {
            loop {
                let Some(sleep) = state.upgrade().map(|state| {
                    let ticks_per_second = state.ticks.options.get().ticks_per_second.max(1);

                    state.clock.sleep(Duration::from_secs(1) / ticks_per_second)
                }) else {
                    return;
                };

                sleep.await;
                // Even an immediately-completed clock sleep must yield to other tasks.
                YieldPoint::default().await;

                let Some(state) = state.upgrade() else {
                    return;
                };

                state.tick().await;
            }
        }));
    }

    pub(super) async fn tick(&self) {
        let options = self.ticks.options.get();
        let rate = options.ticks_per_second.max(1);
        let mut due = self.due_ticks(rate);
        let limit = u64::from(rate);

        if due == 0 {
            self.run_routines(options.routines).await;

            return;
        }

        if due > limit {
            self.pass_ticks(due - limit, rate, false).await;
            due = limit;
        }

        while due > 0 {
            let idle = {
                let state = self.world.lock().await;
                let target =
                    calculate_time_after_ticks(state.world.handle.time_seconds(), due, rate);

                match state.world.modules.routines.next_due_time().await {
                    Ok(next_due_time) => next_due_time.is_none_or(|at| at > target),
                    Err(error) => {
                        self.record_failure(error);

                        false
                    }
                }
            };

            if idle {
                self.pass_ticks(due, rate, false).await;

                return;
            }

            if !self.pass_ticks(1, rate, true).await {
                return;
            }

            self.run_routines(options.routines).await;
            due -= 1;
        }
    }

    fn due_ticks(&self, rate: u32) -> u64 {
        let now = self.clock.now();
        let ticks = &self.ticks;
        let (start, anchor_rate) = match ticks.anchor.get() {
            Some(anchor) => anchor,
            None => {
                ticks.anchor.set(Some((now, rate)));

                (now, rate)
            }
        };

        if anchor_rate != rate {
            ticks.anchor.set(Some((now, rate)));
            ticks.count.set(0);

            return 0;
        }

        let total = now.saturating_sub(start).as_nanos() * u128::from(rate) / 1_000_000_000;

        u64::try_from(total)
            .unwrap_or(u64::MAX)
            .saturating_sub(ticks.count.get())
    }

    async fn pass_ticks(&self, count: u64, rate: u32, commit: bool) -> bool {
        let options = self.ticks.options.get();
        let ticks = &self.ticks;
        let _claim = self.budgets.claim(Owner::World);
        let mut state = self.lock_cycle().await;

        state.world.modules.routines.advance_ticks(count, rate);
        ticks.count.set(ticks.count.get().saturating_add(count));
        self.budgets
            .refill(count, options.operations, options.operation_cap);

        if let Err(error) = state
            .world
            .handle
            .events()
            .publish_now(greyhack_world_core::ClockAdvanceEnd)
            .await
        {
            self.record_failure(error.into());
        }

        if ticks.skip.get() > 0 {
            ticks.skip.set(ticks.skip.get() - 1);

            return false;
        }

        let ticks_since_commit = ticks.ticks_since_commit.get().saturating_add(count);
        let minute = u64::from(rate) * 60;
        let commit_due = commit || ticks.backoff.get() > 0 || ticks_since_commit >= minute;

        ticks
            .ticks_since_commit
            .set(if commit_due { 0 } else { ticks_since_commit });

        if !self.settle(&mut state, commit_due).await && commit_due {
            self.refuse_commit();

            return false;
        }

        self.ticks.backoff.set(0);
        drop(state);
        self.send_program_ends();

        true
    }

    async fn run_routines(&self, budget: usize) {
        for _ in 0..budget {
            let _claim = self.budgets.claim(Owner::World);
            let mut state = self.lock_cycle().await;
            let mut report = state.world.modules.routines.create_report();
            let executed_flag = match state
                .world
                .modules
                .routines
                .run_next_due_routine(&mut report)
                .await
            {
                Ok(executed_flag) => executed_flag,
                Err(error) => {
                    self.record_failure(error);

                    false
                }
            };

            if !executed_flag {
                return;
            }

            if !self.settle(&mut state, true).await {
                self.refuse_commit();

                return;
            }

            drop(state);
            self.send_program_ends();
        }
    }

    fn refuse_commit(&self) {
        let backoff = (self.ticks.backoff.get() * 2).clamp(1, MAX_BACKOFF);

        self.ticks.backoff.set(backoff);
        self.ticks.skip.set(backoff);
    }
}

#[derive(Default)]
struct YieldPoint(bool);

impl Future for YieldPoint {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }

        self.0 = true;
        context.waker().wake_by_ref();

        Poll::Pending
    }
}
