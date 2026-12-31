use std::cell::{Cell, Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use crate::object::{ObjectTable, ObjectTableHandle};
use crate::program::{Process, ProgramTree};
use crate::protocol::{ObjectId, ProgramId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeId(pub(crate) u32);

impl TreeId {
    #[must_use]
    pub const fn new(id: u32) -> Self {
        Self(id)
    }
}

pub struct ProgramTreePool<C> {
    trees: RefCell<HashMap<TreeId, ProgramTree<C>>>,
    programs: RefCell<HashMap<ProgramId, TreeId>>,
    objects: RefCell<HashMap<u32, Rc<RefCell<ObjectTable<C>>>>>,
    next_id: Cell<u32>,
}

impl<C> Default for ProgramTreePool<C> {
    fn default() -> Self {
        Self {
            trees: RefCell::new(HashMap::new()),
            programs: RefCell::new(HashMap::new()),
            objects: RefCell::new(HashMap::new()),
            next_id: Cell::new(0),
        }
    }
}

impl<C: Copy + PartialEq> ProgramTreePool<C> {
    pub fn get(&self, id: TreeId) -> Option<Ref<'_, ProgramTree<C>>> {
        Ref::filter_map(self.trees.borrow(), |trees| trees.get(&id)).ok()
    }

    pub fn get_mut(&self, id: TreeId) -> Option<RefMut<'_, ProgramTree<C>>> {
        RefMut::filter_map(self.trees.borrow_mut(), |trees| trees.get_mut(&id)).ok()
    }

    #[must_use]
    pub fn tree_by_program(&self, program: ProgramId) -> Option<TreeId> {
        self.programs.borrow().get(&program).copied()
    }

    pub fn objects(&self, id: TreeId) -> ObjectTableHandle<C> {
        let connection = self
            .get(id)
            .map(|tree| tree.connection())
            .expect("an indexed tree exists");

        self.objects_by_connection(connection)
    }

    pub fn objects_by_connection(&self, connection: u32) -> ObjectTableHandle<C> {
        ObjectTableHandle(
            self.objects
                .borrow_mut()
                .entry(connection)
                .or_insert_with(|| Rc::new(RefCell::new(ObjectTable::default())))
                .clone(),
        )
    }

    pub fn insert(&self, tree: ProgramTree<C>) -> TreeId {
        let id = TreeId(self.next_id.get());

        self.next_id
            .set(self.next_id.get().checked_add(1).expect("tree IDs fit u32"));
        self.programs.borrow_mut().insert(tree.root().id, id);
        self.trees.borrow_mut().insert(id, tree);

        id
    }

    pub fn push(
        &self,
        id: TreeId,
        program: ProgramId,
        process: Option<Process<C>>,
        session: ObjectId,
        parent: ProgramId,
        kind: crate::ProgramKind<C>,
    ) {
        self.programs.borrow_mut().insert(program, id);
        self.trees
            .borrow_mut()
            .get_mut(&id)
            .expect("the indexed tree exists")
            .push(program, process, session, parent, kind);
    }

    pub fn remove(&self, id: TreeId) -> Option<ProgramTree<C>> {
        let tree = self.trees.borrow_mut().remove(&id)?;

        self.programs
            .borrow_mut()
            .retain(|_, owner: &mut TreeId| *owner != id);

        Some(tree)
    }

    #[must_use]
    pub fn trees_by_connection(&self, connection: u32) -> Vec<TreeId> {
        self.trees
            .borrow()
            .iter()
            .filter_map(|(&id, tree)| (tree.connection() == connection).then_some(id))
            .collect()
    }

    #[must_use]
    pub fn has_programs(&self, connection: u32) -> bool {
        self.trees
            .borrow()
            .values()
            .any(|tree| tree.connection() == connection && tree.has_programs())
    }

    pub fn remove_connection(&self, connection: u32) -> Vec<Process<C>> {
        let mut processes = Vec::new();

        for id in self.trees_by_connection(connection) {
            if let Some(tree) = self.remove(id) {
                processes.extend(tree.active_processes());
            }
        }

        self.objects.borrow_mut().remove(&connection);

        processes
    }

    pub fn release(&self, connection: u32, ids: &[ObjectId]) {
        self.objects_by_connection(connection).release(ids);
    }

    pub fn interrupt(&self, computer: C) {
        for objects in self.objects.borrow_mut().values_mut() {
            objects.borrow_mut().interrupt(computer);
        }
    }

    pub fn processes_by_computers(&self, computers: &[C]) -> Vec<(TreeId, ProgramId, Process<C>)> {
        self.trees
            .borrow()
            .iter()
            .flat_map(|(&id, tree)| {
                tree.processes_by_computers(computers)
                    .into_iter()
                    .map(move |(program, process)| (id, program, process))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[must_use]
    pub fn object_count(&self) -> usize {
        self.objects
            .borrow()
            .values()
            .map(|table| table.borrow().len())
            .sum()
    }

    pub fn for_each_mut(&self, mut visitor: impl FnMut(TreeId, &mut ProgramTree<C>)) {
        for (&id, tree) in self.trees.borrow_mut().iter_mut() {
            visitor(id, tree);
        }
    }
}
