use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::pin::Pin;
use std::rc::Rc;

use greybel_io::{CensorMode, GuiEvent, GuiEventKind, GuiHost, GuiInbox, GuiOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTrigger {
    Create,
    Show,
}

#[derive(Default)]
pub struct ScriptPage {
    ops: RefCell<Vec<GuiOp>>,
    censors: RefCell<Vec<Vec<CensorMode>>>,
    inbox: Rc<GuiInbox>,
    events: RefCell<Vec<(PageTrigger, GuiEvent)>>,
    read_events: RefCell<Vec<(u32, GuiEvent)>>,
    reads: RefCell<Vec<u32>>,
}

impl ScriptPage {
    pub fn send_on(
        &self,
        trigger: PageTrigger,
        kind: GuiEventKind,
        id: Option<&str>,
        values: &[(&str, &str)],
    ) {
        self.events.borrow_mut().push((
            trigger,
            GuiEvent {
                window: 0,
                id: id.map(str::to_owned),
                kind,
                values: values
                    .iter()
                    .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                    .collect::<BTreeMap<_, _>>(),
            },
        ));
    }

    pub fn click_on_read(&self, count: u32, window: u32, id: &str) {
        self.read_events.borrow_mut().push((
            count,
            GuiEvent {
                window,
                id: Some(id.to_owned()),
                kind: GuiEventKind::Click,
                values: BTreeMap::new(),
            },
        ));
    }

    #[must_use]
    pub fn reads(&self) -> Vec<u32> {
        self.reads.borrow().clone()
    }

    #[must_use]
    pub fn ops(&self) -> Vec<GuiOp> {
        self.ops.borrow().clone()
    }

    #[must_use]
    pub fn censors(&self) -> Vec<Vec<CensorMode>> {
        self.censors.borrow().clone()
    }

    fn release(&self, trigger: PageTrigger, window: u32) {
        let mut events = self.events.borrow_mut();
        let (due, others) = events.drain(..).partition(|(at, _)| *at == trigger);

        *events = others;

        for (_, event) in due {
            self.inbox.push(GuiEvent { window, ..event });
        }
    }
}

impl GuiHost for ScriptPage {
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]) {
        self.censors.borrow_mut().push(censor.to_vec());

        for op in &ops {
            match op {
                GuiOp::CreateWindow { window, .. } => self.release(PageTrigger::Create, *window),
                GuiOp::ShowWindow { window } => self.release(PageTrigger::Show, *window),
                _ => {}
            }
        }

        self.ops.borrow_mut().extend(ops);
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }

    fn read_events(&self, count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        self.reads.borrow_mut().push(count);

        for (_, event) in self
            .read_events
            .borrow()
            .iter()
            .filter(|(read, _)| *read == count)
        {
            self.inbox.push(event.clone());
        }

        Box::pin(ready(()))
    }
}
