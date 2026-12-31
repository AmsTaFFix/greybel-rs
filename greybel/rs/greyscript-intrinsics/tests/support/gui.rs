use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_interpreter::{Clock, InterpreterError, InterpreterOptions};
use greybel_io::{CensorMode, GuiEvent, GuiEventKind, GuiHost, GuiInbox, GuiOp};
use greybel_test_support::greyhack::connect;
use greybel_test_support::interpreter::{
    create_constant_clock, create_inline_provider, create_snapshot_options,
};
use greybel_test_support::local::run_local;
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::{GreyHackError, GreyHackInterpreter};

/// Test GUI host with timed flushes and events triggered by `ShowWindow`.
pub struct ScriptPage {
    clock: Rc<dyn Clock>,
    flushes: RefCell<Vec<(u128, Vec<GuiOp>)>>,
    inbox: Rc<GuiInbox>,
    events_on_show: RefCell<Vec<GuiEvent>>,
}

impl ScriptPage {
    pub fn send_on_show(&self, kind: GuiEventKind, id: Option<&str>, values: &[(&str, &str)]) {
        self.events_on_show.borrow_mut().push(GuiEvent {
            window: 0,
            id: id.map(str::to_owned),
            kind,
            values: values
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect::<BTreeMap<_, _>>(),
        });
    }

    #[must_use]
    pub fn flushes(&self) -> Vec<(u128, Vec<GuiOp>)> {
        self.flushes.borrow().clone()
    }

    #[must_use]
    pub fn ops(&self) -> Vec<GuiOp> {
        self.flushes
            .borrow()
            .iter()
            .flat_map(|(_, ops)| ops.clone())
            .collect()
    }
}

impl GuiHost for ScriptPage {
    fn apply(&self, ops: Vec<GuiOp>, _censor: &[CensorMode]) {
        for op in &ops {
            if let GuiOp::ShowWindow { window } = op {
                for event in self.events_on_show.borrow_mut().drain(..) {
                    self.inbox.push(GuiEvent {
                        window: *window,
                        ..event
                    });
                }
            }
        }

        self.flushes
            .borrow_mut()
            .push((self.clock.now().as_millis(), ops));
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

pub struct GuiRun {
    pub output: String,
    pub error: Option<String>,
    pub page: Rc<ScriptPage>,
}

/// The manual clock advances on each sleep, so GreyScript `time` measures program sleeps.
pub struct GuiHarness {
    page: Rc<ScriptPage>,
    clock: ManualClock,
}

impl Default for GuiHarness {
    fn default() -> Self {
        let clock = ManualClock::advance_on_sleep();

        Self {
            page: Rc::new(ScriptPage {
                clock: Rc::new(clock.clone()),
                flushes: RefCell::default(),
                inbox: Rc::default(),
                events_on_show: RefCell::default(),
            }),
            clock,
        }
    }
}

impl GuiHarness {
    #[must_use]
    pub fn page(&self) -> &ScriptPage {
        &self.page
    }

    #[must_use]
    pub fn run_code(code: &str) -> (String, Option<String>) {
        let run = Self::default().run(code);

        (run.output, run.error)
    }

    #[must_use]
    pub fn run(self, code: &str) -> GuiRun {
        let (stdout, options) = create_snapshot_options();
        let options = InterpreterOptions {
            clock: Rc::new(self.clock.clone()),
            gui: Rc::clone(&self.page) as Rc<dyn GuiHost>,
            ..options
        };
        let error = run_local(async move {
            let world = World::new(&PlayerOptions::default())
                .await
                .expect("a world");
            let server = WorldServer::with_database(
                world,
                Database::open_in_memory()
                    .await
                    .expect("an in-memory database"),
                create_constant_clock(),
            )
            .await
            .expect("the world is written to the database");
            let mut program = GreyHackInterpreter::start(
                &connect(&server),
                &PlayerOptions::default().user,
                options,
                create_inline_provider(code),
            )
            .await
            .expect("the program starts")
            .with_admin(true);

            match program.run().await {
                Ok(_) => None,
                Err(GreyHackError::Interpreter(InterpreterError::Runtime(error))) => {
                    Some(error.to_string())
                }
                Err(other) => panic!("{other}"),
            }
        });

        GuiRun {
            output: stdout.text(),
            error,
            page: self.page,
        }
    }
}
