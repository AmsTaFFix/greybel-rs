mod calls;
mod control;
mod operands;
mod operators;
mod variables;

use std::rc::Rc;

use super::implementation::{GreyHack, MiniScript};
use super::native::Completion;
use super::scheduler::{AWAIT_OPS, Scheduler};
use super::{ContextExit, RunResult, State, Vm};
use crate::bytecode::{CodeId, Op, Program};
use crate::error::RuntimeError;

impl Vm {
    pub(crate) async fn run(
        &mut self,
        scheduler: &mut impl Scheduler,
    ) -> Result<RunResult, RuntimeError> {
        let outcome = self.execute(scheduler).await;

        self.host.stdout.flush();
        self.mark_profile_output();

        outcome
    }

    async fn execute(&mut self, scheduler: &mut impl Scheduler) -> Result<RunResult, RuntimeError> {
        if self.state == State::Pause {
            self.state = State::Active;
        }

        loop {
            if let Err(error) = self.await_pending_native().await {
                self.exit_or_fail(error)?;

                continue;
            }

            if self.check_debug_pause() {
                self.state = State::Pause;
            }

            match self.state {
                State::Complete if self.has_parent() => {
                    self.pop_context(ContextExit::Completion);

                    continue;
                }
                State::Complete => return Ok(RunResult::Complete),
                State::Failure => {
                    let error = self.take_failure();

                    self.exit_or_fail(error)?;

                    continue;
                }
                State::Pause => {
                    return Ok(RunResult::Breakpoint(self.frame_location(self.frame())));
                }
                State::Active | State::Await { .. } | State::Yield => {}
            }

            if scheduler.check_collection() {
                self.collect_garbage();
            }

            let op_count = match self.run_batch(scheduler.batch_size().max(1)) {
                Ok(op_count) => op_count,
                Err(error) => {
                    self.exit_or_fail(error)?;

                    continue;
                }
            };

            let is_due = match self.state {
                State::Yield => {
                    self.state = State::Active;

                    true
                }
                State::Active => scheduler.check_yield(op_count),
                State::Await { .. } => scheduler.check_yield(op_count + AWAIT_OPS),
                _ => false,
            };

            if is_due {
                self.yield_to(scheduler).await;
            }
        }
    }

    pub(super) async fn yield_to(&self, scheduler: &mut impl Scheduler) {
        self.host.stdout.flush_if_due();

        if let Some(pause) = self.host.stdout.pause() {
            self.host.clock.sleep(pause).await;
            self.host.stdout.flush_if_due();
        }

        self.host.stdout.start_wait();
        scheduler.yield_now().await;
        self.host.stdout.finish_wait();
    }

    pub(super) async fn await_pending_native(&mut self) -> Result<(), RuntimeError> {
        let State::Await { discard } = self.state else {
            return Ok(());
        };

        self.host.stdout.start_wait();
        self.host.stdout.flush();

        let future = self
            .pending_call
            .as_mut()
            .expect("a waiting call has a future");
        let output = future.await;

        self.host.stdout.finish_wait();
        self.pending_call = None;
        self.finish_profile_wait();
        self.mark_profile_output();

        let has_native_profile = std::mem::take(&mut self.is_native_profile_active);
        let result = output.finish(self);

        if let Some(pause) = self.host.stdout.pause() {
            self.host.clock.sleep(pause).await;
            self.host.stdout.flush_if_due();
        }

        if has_native_profile {
            self.pop_native_profile();
        }

        match result {
            Ok(Completion::Value(_)) if self.state == State::Complete => Ok(()),
            Ok(Completion::Value(value)) => {
                self.push_unless(discard, value);
                self.state = State::Active;

                Ok(())
            }
            Ok(Completion::Context(entry)) => {
                self.push_context(entry, discard);

                Ok(())
            }
            Err(mut error) => {
                error.stack = self.stack_trace();
                self.state = State::Complete;

                Err(error)
            }
        }
    }

    pub(super) fn run_batch(&mut self, budget: usize) -> Result<usize, RuntimeError> {
        if self.heap.last_allocation_size() >= self.collector.next {
            self.collect_garbage();

            if let Err(mut error) = self.check_memory() {
                error.stack = self.stack_trace();
                self.state = State::Complete;

                return Err(error);
            }
        }

        let program = Rc::clone(&self.program);
        let has_line_profile = self.line_profiler.is_some();

        for op_count in 0..budget {
            if !matches!(self.state, State::Active) {
                return Ok(op_count);
            }

            let frame = self.frame();
            let code = program.code(frame.code);
            let ip = frame.ip;
            let Some(op) = code.ops.get(ip) else {
                if self.calls.frames.len() > 1 {
                    self.pop_frame();
                } else {
                    self.state = State::Complete;
                }

                continue;
            };
            let code_id = frame.code;
            let frame = self.frame_mut();

            frame.ip = ip + 1;
            frame.current = ip;

            if has_line_profile {
                self.step_line_profile(&program, code_id, ip);
            }

            if let Err(mut error) = self.step(op) {
                error.stack = self.stack_trace();
                self.state = State::Complete;

                return Err(error);
            }
        }

        Ok(budget)
    }

    #[cold]
    #[inline(never)]
    fn step_line_profile(&mut self, program: &Program, code: CodeId, ip: usize) {
        if let Some(profiler) = &mut self.line_profiler {
            profiler.step(program, code, ip);
        }
    }

    #[cold]
    #[inline(never)]
    fn exit_or_fail(&mut self, error: RuntimeError) -> Result<(), RuntimeError> {
        if !self.has_parent() {
            return Err(error);
        }

        self.pop_context(ContextExit::Failure(error));

        Ok(())
    }

    #[cold]
    #[inline(never)]
    pub(super) fn raise(&mut self, error: RuntimeError) {
        self.failure = Some(error);
        self.state = State::Failure;
    }

    #[cold]
    #[inline(never)]
    pub(super) fn take_failure(&mut self) -> RuntimeError {
        let mut error = self.failure.take().expect("a failed run keeps its error");

        error.stack = self.stack_trace();
        self.state = State::Complete;

        error
    }

    #[inline(always)]
    #[expect(
        clippy::too_many_lines,
        reason = "The hot dispatch match stays in one forced-inline function; extracting groups of cases adds call boundaries"
    )]
    fn step(&mut self, op: &Op) -> Result<(), RuntimeError> {
        match op {
            Op::Push(value) => self.stack.push(value.clone()),
            Op::Pop => {
                self.pop();
            }
            Op::Duplicate(count) => self.duplicate(usize::from(*count)),
            Op::GetVariable {
                key,
                invoke,
                discard,
                cache,
            } => return self.load_variable(key, *invoke, *discard, cache),
            Op::GetProperty { call, discard } => {
                return self.load_property::<GreyHack>(*call, *discard);
            }
            Op::GetMember { key, call, discard } => {
                return self.load_member::<GreyHack>(key, *call, *discard);
            }
            Op::GetSelfProperty { key, call, discard } => {
                return self.load_self_property::<GreyHack>(key.as_ref(), *call, *discard);
            }
            Op::GetSuperProperty { key, call, discard } => {
                return self.load_super_property::<GreyHack>(key.as_ref(), *call, *discard);
            }
            Op::MiniScriptGetProperty { call, discard } => {
                return self.load_property::<MiniScript>(*call, *discard);
            }
            Op::MiniScriptGetMember { key, call, discard } => {
                return self.load_member::<MiniScript>(key, *call, *discard);
            }
            Op::MiniScriptGetSelfProperty { key, call, discard } => {
                return self.load_self_property::<MiniScript>(key.as_ref(), *call, *discard);
            }
            Op::MiniScriptGetSuperProperty { key, call, discard } => {
                return self.load_super_property::<MiniScript>(key.as_ref(), *call, *discard);
            }
            Op::GetScope(scope) => self.load_scope(*scope),
            Op::Assign => self.assign()?,
            Op::AssignLocal { key, cache } => self.assign_local(key, cache),
            Op::AssignMember(key) => self.assign_member(key)?,
            Op::Unary { operator, discard } => self.execute_unary(*operator, *discard),
            Op::Slice => self.execute_slice(),
            Op::Binary { operator, right } => self.execute_binary(*operator, right.as_ref()),
            Op::SlotBinary {
                operator,
                left,
                right,
                to,
            } => self.execute_slot_binary(*operator, left, right, *to),
            Op::VariableBinary {
                operator,
                left,
                right,
                to,
            } => self.execute_variable_binary(*operator, left, right, to),
            Op::GetSlot {
                slot,
                key,
                invoke,
                discard,
            } => return self.load_slot(*slot, key, *invoke, *discard),
            Op::AssignSlot { slot, value } => self.assign_slot(*slot, value),
            Op::CopyVariable { from, to } => self.copy_variable(from, to),
            Op::NextSlot {
                variable,
                index,
                body,
            } => self.next_slot_item(*variable, *index, *body),
            Op::AssignLocalBinary {
                key,
                operator,
                right,
                cache,
            } => self.assign_local_binary(key, *operator, right, cache),
            Op::BinaryJumpIf {
                operator,
                right,
                target,
                when,
            } => self.binary_jump_if(*operator, right.as_ref(), *target, *when),
            Op::SlotBinaryJumpIf {
                operator,
                left,
                right,
                target,
                when,
            } => self.slot_binary_jump_if(*operator, left, right, *target, *when),
            Op::VariableBinaryJumpIf {
                operator,
                left,
                right,
                target,
                when,
            } => self.variable_binary_jump_if(*operator, left, right, *target, *when),
            Op::Comparison(operators) => self.compare_chain(operators),
            Op::MakeList { items, discard } => self.make_list(*items, *discard),
            Op::MakeMap { entries, discard } => self.make_map(*entries, *discard),
            Op::Function {
                params,
                code,
                capture_outer,
            } => self.make_function(params, *code, *capture_outer),
            Op::Call { arguments, discard } => return self.call(*arguments, *discard),
            Op::Return(value) => self.return_from_frame(value.as_ref()),
            Op::Jump(target) => self.jump(*target),
            Op::JumpIf {
                target,
                when,
                push_condition,
            } => self.jump_if(*target, *when, *push_condition),
            Op::PushIterator => self.push_iterator(),
            Op::Next {
                variable,
                index,
                body,
            } => self.next_item(variable, index, *body),
            Op::PopIterator => {
                self.frame_mut().iterations.pop();
            }
            Op::Import { slot, code } => self.import(*slot, *code),
            Op::Export(slot) => self.export(*slot),
            Op::Breakpoint => {
                if self.breakpoints || self.check_debug_stop() {
                    self.state = State::Pause;
                }
            }
            Op::EnableBreakpoint => self.breakpoints = true,
        }

        Ok(())
    }
}
