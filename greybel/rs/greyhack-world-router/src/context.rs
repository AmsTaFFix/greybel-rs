use std::cell::RefCell;
use std::rc::Rc;

use greyhack_world_programs::protocol::{ObjectId, PrintLine, ProgramId, ProgramPrint};
use greyhack_world_programs::{Process, ProgramTreePool, TreeId};

use crate::CycleAccess;

pub trait WorldContext {
    type Computer: Copy + PartialEq;
    type Error;

    fn module<M: 'static>(&self) -> Rc<M>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    pub tree: TreeId,
    pub program: ProgramId,
}

#[derive(Clone, Default)]
pub struct PrintQueue {
    lines: Rc<RefCell<Vec<ProgramPrint>>>,
}

impl PrintQueue {
    pub fn push(&self, call: Call, line: PrintLine) {
        self.lines.borrow_mut().push(ProgramPrint {
            program: call.program,
            line,
        });
    }

    pub fn drain(&self) -> Vec<ProgramPrint> {
        std::mem::take(&mut *self.lines.borrow_mut())
    }
}

pub struct RouteContext<'a, W: WorldContext> {
    pub modules: Rc<W>,
    pub trees: Rc<ProgramTreePool<W::Computer>>,
    cycles: Option<CycleAccess<'a, W>>,
    prints: PrintQueue,
}

impl<'a, W: WorldContext> RouteContext<'a, W> {
    #[must_use]
    pub fn new(modules: Rc<W>, trees: Rc<ProgramTreePool<W::Computer>>) -> Self {
        Self {
            modules,
            trees,
            cycles: None,
            prints: PrintQueue::default(),
        }
    }

    #[must_use]
    pub fn with_cycles(
        modules: Rc<W>,
        trees: Rc<ProgramTreePool<W::Computer>>,
        cycles: CycleAccess<'a, W>,
    ) -> Self {
        Self {
            modules,
            trees,
            cycles: Some(cycles),
            prints: PrintQueue::default(),
        }
    }

    #[must_use]
    pub fn with_prints(mut self, prints: PrintQueue) -> Self {
        self.prints = prints;

        self
    }

    pub fn print(&self, call: Call, line: PrintLine) {
        self.prints.push(call, line);
    }

    #[must_use]
    pub fn cycles(&self) -> CycleAccess<'a, W> {
        self.cycles.expect("only wait routes receive cycle access")
    }

    #[must_use]
    pub fn session(&self, call: Call) -> Option<ObjectId> {
        self.trees.get(call.tree)?.session(call.program)
    }

    #[must_use]
    pub fn root_process(&self, call: Call) -> Option<Process<W::Computer>> {
        self.trees.get(call.tree)?.root_process()
    }

    #[must_use]
    pub fn command_process(&self, call: Call) -> Option<Process<W::Computer>> {
        self.trees.get(call.tree)?.command_process(call.program)
    }

    #[must_use]
    pub fn last_shell(&self, call: Call, player: W::Computer) -> W::Computer {
        self.trees
            .get(call.tree)
            .map_or(player, |tree| tree.last_shell(player))
    }

    #[must_use]
    pub fn depth(&self, call: Call, program: ProgramId) -> u32 {
        self.trees
            .get(call.tree)
            .map_or(0, |tree| tree.depth(program))
    }

    #[must_use]
    pub fn has_safe_terminal(&self, call: Call) -> bool {
        self.trees
            .get(call.tree)
            .is_some_and(|tree| tree.is_safe_terminal())
    }

    #[must_use]
    pub fn terminal_computers(&self, call: Call) -> Vec<W::Computer> {
        self.trees
            .get(call.tree)
            .map_or_else(Vec::new, |tree| tree.terminals.as_slice().to_vec())
    }

    pub fn request_terminal_reboot(&self, call: Call) {
        self.trees
            .get_mut(call.tree)
            .expect("the indexed tree exists")
            .effects_mut()
            .has_terminal_reboot = true;
    }
}
