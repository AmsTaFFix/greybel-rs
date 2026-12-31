use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_interpreter::{ContextEntry, NativeOutput, PrintOptions, Vm};

use super::cache::{Code, create_launch_key};
use super::child_end::ChildEnd;
use super::{CachedCode, LaunchCache};
use crate::game::client::object::Access;
use crate::game::client::server::server;
use crate::game::client::state::reset_custom_object;
use crate::game::{Game, Session, game};
use crate::protocol::{ClientEnd, ProgramChannel, ProgramSession, SourceMap};
use crate::runtime::ChildRunner;

pub(in super::super) struct ChildLocation {
    pub(in super::super) current_folder: String,
    pub(in super::super) launch_path: String,
    pub(in super::super) program_path: String,
}

pub(in super::super) struct ChildStart {
    pub(in super::super) game: Game,
    pub(in super::super) runner: Option<ChildRunner>,
    pub(in super::super) launches: Rc<RefCell<std::collections::HashMap<u64, CachedCode>>>,
    pub(in super::super) stdout: Rc<dyn greybel_interpreter::Stdout>,
    pub(in super::super) custom_object_reset: bool,
    pub(in super::super) terminal: bool,
}

impl ChildStart {
    pub(in super::super) fn begin(vm: &mut Vm) -> Option<(Self, Rc<dyn ProgramChannel>)> {
        let (Ok(game), Ok(server)) = (game(vm).cloned(), server(vm)) else {
            return None;
        };

        Some((Self::new(vm, game), server))
    }

    pub(in super::super) fn new(vm: &mut Vm, game: Game) -> Self {
        Self {
            runner: vm.host_data::<ChildRunner>().cloned(),
            launches: Rc::clone(&vm.host_data_or_insert_with(LaunchCache::default).0),
            stdout: vm.stdout().clone(),
            custom_object_reset: false,
            terminal: false,
            game,
        }
    }

    pub(in super::super) async fn enter(
        self,
        session: ProgramSession,
        paths: ChildLocation,
        source: String,
        source_map: SourceMap,
        params: Vec<String>,
    ) -> NativeOutput {
        let server = Rc::clone(self.game.server.channel());
        let Some(runner) = self.runner else {
            return NativeOutput::new(true);
        };
        let key = create_launch_key(&session.path, &source);
        let hit = self.launches.borrow().get(&key).cloned();
        let program = session.program;
        let path = session.path.clone();

        self.game.server.register_output(
            program,
            Rc::clone(&self.game.output) as Rc<dyn greybel_interpreter::Stdout>,
        );

        let launcher_folder = Rc::new(RefCell::new(None));
        let mut child = self.game.create_child(
            Session {
                shell: Access::new(self.game.server.object(session.shell)),
                user: session.user,
                current_path: paths.current_folder,
                launch_path: paths.launch_path,
                program_path: paths.program_path,
            },
            program,
        );

        child.launcher_folder = Some(Rc::clone(&launcher_folder));

        let terminal_exit = self.terminal.then(Rc::<Cell<bool>>::default);

        child.terminal_exit.clone_from(&terminal_exit);

        let end = ChildEnd {
            program,
            server,
            stdout: self.stdout,
            source_map: hit
                .as_ref()
                .map_or_else(|| (&source_map).into(), |hit| hit.source_map.clone()),
            launcher_folder,
            terminal_exit,
        };

        let code = match hit {
            Some(hit) => Code::Entry(hit.entry),
            None => match runner.compile(&path, source).await {
                Ok(program) => Code::Program(Rc::unwrap_or_clone(program)),
                Err(error) => {
                    end.stdout
                        .print(&error.to_string(), PrintOptions::default());
                    child.server.deregister(program);

                    end.send(ClientEnd::Error, false).await;

                    return NativeOutput::with_vm(|vm| {
                        let _ = reset_custom_object(vm);

                        false
                    });
                }
            },
        };
        let launches = self.launches;
        let custom_object_reset = self.custom_object_reset;

        NativeOutput::enter(move |vm| {
            if custom_object_reset {
                let _ = reset_custom_object(vm);
            }

            let entry = match code {
                Code::Entry(entry) => entry,
                Code::Program(code) => {
                    let entry = vm.add_program(code);
                    let code_entry = CachedCode {
                        entry,
                        source_map: end.source_map.clone(),
                    };

                    launches.borrow_mut().insert(key, code_entry);

                    entry
                }
            };

            child.launches.borrow_mut().push(program);

            Ok(
                ContextEntry::new(entry, params, move |vm, exit| end.finish(vm, exit))
                    .with_host_data(child),
            )
        })
    }
}
