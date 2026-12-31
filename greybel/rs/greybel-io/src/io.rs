use std::rc::Rc;

use crate::{GuiHost, NullGui, Stdin, Stdout};

pub struct Io {
    pub stdout: Rc<dyn Stdout>,
    pub stdin: Rc<dyn Stdin>,
    pub gui: Rc<dyn GuiHost>,
}

impl Io {
    #[must_use]
    pub fn new(stdout: Rc<dyn Stdout>, stdin: Rc<dyn Stdin>) -> Self {
        Self {
            stdout,
            stdin,
            gui: Rc::new(NullGui::default()),
        }
    }
}
