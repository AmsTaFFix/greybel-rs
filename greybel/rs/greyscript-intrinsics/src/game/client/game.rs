use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_interpreter::{Pin, Value};

use super::object::Access;
use super::session::Session;
use super::terminal::TerminalOutput;
use crate::protocol::{ProgramId, ProgramSession};
use crate::runtime::ServerConnection;

#[derive(Clone)]
pub struct Game {
    pub server: ServerConnection,
    pub program: ProgramId,
    pub session: Session,
    pub admin: bool,
    pub(crate) custom_object: Rc<RefCell<Option<Value>>>,
    pub(crate) custom_pin: Rc<RefCell<Option<(Value, Pin)>>>,
    pub(crate) launches: Rc<RefCell<Vec<ProgramId>>>,
    pub(crate) absent_paths: Rc<RefCell<Vec<String>>>,
    pub(crate) login_encryption: bool,
    pub(crate) output: Rc<TerminalOutput>,
    pub(crate) launcher_folder: Option<Rc<RefCell<Option<String>>>>,
    pub(crate) terminal_exit: Option<Rc<Cell<bool>>>,
}

impl Game {
    const ABSENT_PATH_LIMIT: usize = 64;

    #[must_use]
    pub fn new(
        server: ServerConnection,
        session: ProgramSession,
        output: Rc<TerminalOutput>,
    ) -> Self {
        Self {
            program: session.program,
            session: Session {
                shell: Access::new(server.object(session.shell)),
                user: session.user,
                current_path: session.home,
                launch_path: session.path.clone(),
                program_path: session.path,
            },
            server,
            admin: true,
            custom_object: Rc::new(RefCell::new(None)),
            custom_pin: Rc::default(),
            launches: Rc::default(),
            absent_paths: Rc::default(),
            login_encryption: false,
            output,
            launcher_folder: None,
            terminal_exit: None,
        }
    }

    pub(crate) fn add_absent_path(&self, path: &str) {
        let mut paths = self.absent_paths.borrow_mut();

        if paths.len() < Self::ABSENT_PATH_LIMIT && !paths.iter().any(|entry| entry == path) {
            paths.push(path.to_owned());
        }
    }

    #[must_use]
    pub(crate) fn create_child(&self, session: Session, program: ProgramId) -> Self {
        Self {
            server: self.server.clone(),
            program,
            session,
            admin: self.admin,
            custom_object: Rc::clone(&self.custom_object),
            custom_pin: Rc::clone(&self.custom_pin),
            launches: Rc::clone(&self.launches),
            absent_paths: Rc::clone(&self.absent_paths),
            login_encryption: self.login_encryption,
            output: Rc::clone(&self.output),
            launcher_folder: None,
            terminal_exit: None,
        }
    }
}
