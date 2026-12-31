use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::future::{Future, poll_fn, ready};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Poll, Waker};

use crate::schema::{CensorMode, GuiEventDrop, GuiEventKind, GuiOp};

pub trait GuiHost {
    /// Applies `GuiState.TakePendingOps` in order; `censor` selects addresses to censor.
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]);

    fn inbox(&self) -> Rc<GuiInbox>;

    /// Delivers events due before the program's `count`-th read; the future completes after delivery.
    fn read_events(&self, _count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        Box::pin(ready(()))
    }

    fn report(&self, _report: GuiEventReport) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiEventReport {
    pub window: u32,
    pub id: Option<String>,
    pub kind: GuiEventKind,
    pub values: Option<String>,
    pub drop: Option<GuiEventDrop>,
}

impl GuiEventReport {
    #[must_use]
    pub fn describe(&self) -> String {
        let id = self
            .id
            .as_deref()
            .map_or_else(String::new, |id| format!(" {id}"));
        let event = format!("{}{id}", self.kind.name());

        match (&self.drop, &self.values) {
            (Some(drop), _) => format!("{event} → dropped: {}", drop.describe()),
            (None, Some(values)) => format!("{event} values {values}"),
            (None, None) => event,
        }
    }

    #[must_use]
    pub fn create_drop(event: &GuiEvent, drop: GuiEventDrop) -> Self {
        Self {
            window: event.window,
            id: event.id.clone(),
            kind: event.kind,
            values: None,
            drop: Some(drop),
        }
    }
}

impl GuiEventKind {
    /// GreyScript `type` name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Close => "close",
            Self::Submit => "submit",
            Self::Change => "change",
        }
    }
}

impl GuiEventDrop {
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Limits => "outside Grey Hack's event limits",
            Self::FullInbox => "16 events were waiting for the program",
            Self::NoWindow => "no window was open",
            Self::OtherWindow => "it was for another window",
            Self::InvisibleWindow => "the window wasn't shown",
            Self::FullQueue => "16 events were queued on the window",
            Self::InactiveWidget => "the widget was disabled",
            Self::InvisibleWidget => "the widget or a container of it was hidden",
            Self::UnknownWidget => "no widget had that id",
            Self::WrongWidget => "the event doesn't fit the widget",
        }
    }
}

/// Without a page, `wait_event` waits until the run ends.
#[derive(Default)]
pub struct NullGui {
    inbox: Rc<GuiInbox>,
}

impl GuiHost for NullGui {
    fn apply(&self, _ops: Vec<GuiOp>, _censor: &[CensorMode]) {}

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

pub struct GuiCensor {
    host: Rc<dyn GuiHost>,
    censor: Vec<CensorMode>,
    has_reads: bool,
}

impl GuiCensor {
    #[must_use]
    pub fn new(host: Rc<dyn GuiHost>, censor: Vec<CensorMode>) -> Self {
        Self {
            host,
            censor,
            has_reads: false,
        }
    }

    #[must_use]
    pub fn with_reads(self, has_reads: bool) -> Self {
        Self { has_reads, ..self }
    }
}

impl GuiHost for GuiCensor {
    fn apply(&self, ops: Vec<GuiOp>, _censor: &[CensorMode]) {
        self.host.apply(ops, &self.censor);
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        self.host.inbox()
    }

    fn read_events(&self, count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        if self.has_reads {
            self.host.read_events(count)
        } else {
            Box::pin(ready(()))
        }
    }

    fn report(&self, report: GuiEventReport) {
        self.host.report(report);
    }
}

/// Matches `ScriptWindow.SendToScript`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiEvent {
    pub window: u32,
    /// Absent for `Close`.
    pub id: Option<String>,
    pub kind: GuiEventKind,
    pub values: BTreeMap<String, String>,
}

impl GuiEvent {
    const MAX_ID_LENGTH: usize = 32;
    const MAX_VALUES_LENGTH: usize = 8256;
    const MAX_VALUE_COUNT: usize = 32;
    const MAX_VALUE_LENGTH: usize = 2000;

    /// `GuiEvent.IsWithinLimits`, with .NET string lengths (UTF-16 units).
    #[must_use]
    pub fn is_within_limits(&self) -> bool {
        let length = |text: &str| text.encode_utf16().count();

        if self
            .id
            .as_deref()
            .is_some_and(|id| length(id) > Self::MAX_ID_LENGTH)
            || self.values.len() > Self::MAX_VALUE_COUNT
        {
            return false;
        }

        let mut total = 0;

        for (key, value) in &self.values {
            let value_length = length(value);

            if length(key) > Self::MAX_ID_LENGTH || value_length > Self::MAX_VALUE_LENGTH {
                return false;
            }

            total += value_length;
        }

        total <= Self::MAX_VALUES_LENGTH
    }
}

/// Grey Hack's process-wide `AppLauncher.pendingGuiEvents` queue.
#[derive(Default)]
pub struct GuiInbox {
    state: RefCell<InboxState>,
}

#[derive(Default)]
struct InboxState {
    events: VecDeque<GuiEvent>,
    waker: Option<Waker>,
    is_closed: bool,
}

impl GuiInbox {
    pub const CAPACITY: usize = 16;

    /// Implements `GuiEventServerRpc` and `AppLauncher.SetPendingGuiEvent`.
    pub fn push(&self, event: GuiEvent) -> bool {
        self.try_push(event).is_ok()
    }

    /// A closed inbox reports `FullInbox`.
    pub fn try_push(&self, event: GuiEvent) -> Result<(), GuiEventDrop> {
        let mut state = self.state.borrow_mut();

        if !event.is_within_limits() {
            return Err(GuiEventDrop::Limits);
        }

        if state.is_closed || state.events.len() >= Self::CAPACITY {
            return Err(GuiEventDrop::FullInbox);
        }

        state.events.push_back(event);

        if let Some(waker) = state.waker.take() {
            waker.wake();
        }

        Ok(())
    }

    pub fn try_next(&self) -> Option<GuiEvent> {
        self.state.borrow_mut().events.pop_front()
    }

    /// The next event; `None` once the inbox is closed and empty.
    pub fn next(self: &Rc<Self>) -> impl Future<Output = Option<GuiEvent>> + 'static {
        let inbox = Rc::clone(self);

        poll_fn(move |context| {
            let mut state = inbox.state.borrow_mut();

            if let Some(event) = state.events.pop_front() {
                return Poll::Ready(Some(event));
            }

            if state.is_closed {
                return Poll::Ready(None);
            }

            state.waker = Some(context.waker().clone());

            Poll::Pending
        })
    }

    pub fn close(&self) {
        let mut state = self.state.borrow_mut();

        state.is_closed = true;

        if let Some(waker) = state.waker.take() {
            waker.wake();
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.state.borrow().events.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.state.borrow().events.is_empty()
    }
}
