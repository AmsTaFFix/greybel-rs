mod error;
mod state;
mod widget;

use std::cell::{Cell, RefCell, RefMut};
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

pub use error::GuiError;
use greybel_io::{GuiEvent, GuiEventReport, GuiHost, GuiInbox, NullGui};
pub(crate) use state::{EventResult, GuiState, ScriptValue, WidgetSpec};
pub(crate) use widget::{ValueLimit, WidgetBehaviour};

/// Grey Hack `GreyInterpreter.gui`, shared by a launch chain.
pub(crate) struct Gui {
    state: RefCell<GuiState>,
    host: RefCell<Rc<dyn GuiHost>>,
    throttle: RefCell<Throttle>,
    read_count: Cell<u32>,
}

#[derive(Default)]
struct Throttle {
    last_send: Option<Duration>,
    last_poll: Option<Duration>,
    last_create: Option<Duration>,
    widget_times: VecDeque<u128>,
}

impl Gui {
    /// `CREATE_INTERVAL_GUI`.
    const CREATE_INTERVAL_MS: u128 = 1000;
    /// `POLL_INTERVAL_GUI`.
    const POLL_INTERVAL_MS: u128 = 100;
    /// `SEND_INTERVAL_GUI`.
    const SEND_INTERVAL_MS: u128 = 200;
    const WIDGET_BURST: usize = 64;
    const WIDGET_WINDOW_MS: u128 = 1000;

    pub(crate) fn new() -> Self {
        Self {
            state: RefCell::default(),
            host: RefCell::new(Rc::new(NullGui::default())),
            throttle: RefCell::default(),
            read_count: Cell::new(0),
        }
    }

    pub(crate) fn set_host(&self, host: Rc<dyn GuiHost>) {
        *self.host.borrow_mut() = host;
    }

    pub(crate) fn state(&self) -> RefMut<'_, GuiState> {
        self.state.borrow_mut()
    }

    pub(crate) fn inbox(&self) -> Rc<GuiInbox> {
        self.host.borrow().inbox()
    }

    /// Grey Hack `AddEvent`.
    pub(crate) fn add_event(&self, event: GuiEvent) {
        let report = event.clone();

        if let Err(drop) = self.state.borrow_mut().add_event(event) {
            let host = Rc::clone(&self.host.borrow());

            host.report(GuiEventReport::create_drop(&report, drop));
        }
    }

    /// Grey Hack `TakeEvent`.
    pub(crate) fn take_event(&self, serial: u64) -> Option<EventResult> {
        let event = self.state.borrow_mut().take_event(serial)?;
        let host = Rc::clone(&self.host.borrow());

        host.report(GuiEventReport {
            window: event.window,
            id: event.id.clone(),
            kind: event.kind,
            values: Some(event.format_values()),
            drop: None,
        });

        Some(event)
    }

    /// [`GuiHost::read_events`] delivers events scheduled for this read before the future resolves.
    pub(crate) fn read_events(&self) -> Pin<Box<dyn Future<Output = ()>>> {
        let count = self.read_count.get().saturating_add(1);

        self.read_count.set(count);

        self.host.borrow().read_events(count)
    }

    fn remaining_ms(last: Option<Duration>, now: Duration, interval: u128) -> Option<Duration> {
        let elapsed = now.saturating_sub(last?).as_millis();

        (elapsed < interval).then(|| Self::from_ms(interval - elapsed))
    }

    fn from_ms(ms: u128) -> Duration {
        Duration::from_millis(u64::try_from(ms).unwrap_or(u64::MAX))
    }

    /// Grey Hack `SendPendingGuiOps`: delay a non-empty op queue until 200 ms after the last flush.
    pub(crate) fn find_flush_pause(&self, now: Duration) -> Option<Duration> {
        if !self.state.borrow().has_ops() {
            return None;
        }

        Self::remaining_ms(
            self.throttle.borrow().last_send,
            now,
            Self::SEND_INTERVAL_MS,
        )
    }

    pub(crate) fn flush(&self, now: Duration) -> bool {
        if self.find_flush_pause(now).is_some() {
            return true;
        }

        self.flush_now(now);

        false
    }

    pub(crate) fn flush_now(&self, now: Duration) {
        let Some(ops) = self.state.borrow_mut().take_ops() else {
            return;
        };

        self.throttle.borrow_mut().last_send = Some(now);

        let host = Rc::clone(&self.host.borrow());

        host.apply(ops, &[]);
    }

    pub(crate) fn find_create_pause(&self, now: Duration) -> Option<Duration> {
        Self::remaining_ms(
            self.throttle.borrow().last_create,
            now,
            Self::CREATE_INTERVAL_MS,
        )
    }

    pub(crate) fn restart_create(&self, now: Duration) {
        self.throttle.borrow_mut().last_create = Some(now);
    }

    /// The 65th add within one second waits for the oldest of the previous 64 and consumes its timestamp.
    pub(crate) fn take_widget_pause(&self, now: Duration) -> Option<Duration> {
        let mut throttle = self.throttle.borrow_mut();

        if throttle.widget_times.len() < Self::WIDGET_BURST {
            return None;
        }

        let oldest = throttle.widget_times.pop_front()?;
        let elapsed = now.as_millis().saturating_sub(oldest);

        (elapsed < Self::WIDGET_WINDOW_MS).then(|| Self::from_ms(Self::WIDGET_WINDOW_MS - elapsed))
    }

    pub(crate) fn record_widget(&self, now: Duration) {
        self.throttle
            .borrow_mut()
            .widget_times
            .push_back(now.as_millis());
    }

    pub(crate) fn can_poll(&self, now: Duration) -> bool {
        Self::remaining_ms(
            self.throttle.borrow().last_poll,
            now,
            Self::POLL_INTERVAL_MS,
        )
        .is_none()
    }

    pub(crate) fn restart_poll(&self, now: Duration) {
        self.throttle.borrow_mut().last_poll = Some(now);
    }
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
