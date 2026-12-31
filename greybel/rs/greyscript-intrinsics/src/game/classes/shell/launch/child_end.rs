use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_interpreter::{ContextExit, NativeFuture, NativeOutput, PrintOptions, Stdout, Vm};
use greybel_source_map::SourceMap;

use crate::game::client::state::reset_custom_object;
use crate::game::{CrashReport, game, session_mut};
use crate::protocol::{ClientEnd, EndProgram, ProgramChannel, ProgramId};

pub(super) struct ChildEnd {
    pub(super) program: ProgramId,
    pub(super) server: Rc<dyn ProgramChannel>,
    pub(super) stdout: Rc<dyn Stdout>,
    pub(super) source_map: SourceMap,
    pub(super) launcher_folder: Rc<RefCell<Option<String>>>,
    pub(super) terminal_exit: Option<Rc<Cell<bool>>>,
}

impl ChildEnd {
    pub(super) fn finish(self, vm: &mut Vm, exit: ContextExit) -> NativeFuture {
        let reason = match exit {
            ContextExit::Completion
                if self
                    .terminal_exit
                    .as_ref()
                    .is_some_and(|terminal_exit| terminal_exit.get()) =>
            {
                ClientEnd::Exited
            }
            ContextExit::Completion => ClientEnd::Finished,
            ContextExit::Termination => ClientEnd::Acknowledged,
            ContextExit::Failure(_)
                if game(vm).is_ok_and(|game| game.server.has_ended(self.program)) =>
            {
                ClientEnd::Acknowledged
            }
            ContextExit::Failure(error) => {
                let report = CrashReport {
                    error: &error,
                    source_map: &self.source_map,
                    launcher_frame_count: vm.stack_trace().len(),
                };

                for line in report.create_lines() {
                    self.stdout.print(&line, PrintOptions::default());
                }

                let _ = reset_custom_object(vm);

                ClientEnd::Error
            }
        };

        let window_close = game(vm).ok().map(|game| {
            game.launches.borrow_mut().pop();
            game.server.deregister(self.program);

            (Rc::clone(&game.output), game.launches.borrow().len())
        });

        if let Some(folder) = self.launcher_folder.borrow_mut().take()
            && let Ok(session) = session_mut(vm)
        {
            session.current_path = folder;
        }

        Box::pin(async move {
            // Greybel's context loop sends the program's last slice before it closes the program's window.
            if let Some((output, depth)) = window_close {
                output.send_after_pause().await;
                output.gui().state().close_window_above(Some(depth));
            }

            self.send(reason, true).await
        })
    }

    pub(super) async fn send(self, reason: ClientEnd, success: bool) -> NativeOutput {
        let end = self.server.send_end_program(&EndProgram {
            program: self.program,
            reason,
        });

        if let Ok(end) = end {
            let _ = end.await;
        }

        NativeOutput::new(success)
    }
}
