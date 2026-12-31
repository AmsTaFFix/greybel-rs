mod composite;
mod report;

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

pub use composite::WindowComposite;
use greybel_io::{CensorMode, GuiEventReport, GuiHost, GuiInbox, GuiOp};
use greyhack_script_window::{
    Appearance, Censor, Refusal, ScheduleDriver, ScriptWindow, WindowAction, WindowHost,
};
pub use report::{WindowEventRecord, WindowReport};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// All timestamps are milliseconds since program start.
pub struct WindowPage {
    state: RefCell<PageState>,
    inbox: Rc<GuiInbox>,
    start: Cell<Option<Instant>>,
    wake: Notify,
}

struct PageState {
    host: WindowHost,
    driver: ScheduleDriver,
    reports: Vec<(u64, GuiEventReport)>,
    errors: Vec<(u64, String)>,
    timeline: Vec<(u64, Option<ScriptWindow>)>,
    is_game: bool,
}

pub struct WindowDriverTask(JoinHandle<()>);

impl WindowPage {
    const TIMELINE_LIMIT: usize = 4000;

    pub fn new(driver: ScheduleDriver, is_game: bool) -> Rc<Self> {
        Rc::new(Self {
            state: RefCell::new(PageState {
                host: WindowHost::new(Appearance::game(), Censor::default()),
                driver,
                reports: Vec::new(),
                errors: Vec::new(),
                timeline: Vec::new(),
                is_game,
            }),
            inbox: Rc::new(GuiInbox::default()),
            start: Cell::new(None),
            wake: Notify::new(),
        })
    }

    pub fn start(&self) {
        if self.start.get().is_none() {
            self.start.set(Some(Instant::now()));
        }

        self.wake.notify_one();
    }

    /// Grey Hack spaces window events 200 ms apart.
    pub fn spawn_driver(self: &Rc<Self>) -> WindowDriverTask {
        let page = Rc::clone(self);

        WindowDriverTask(tokio::task::spawn_local(async move {
            loop {
                let due = page.find_next_due();

                match (page.start.get(), due) {
                    (Some(start), Some(due)) => {
                        tokio::select! {
                            () = tokio::time::sleep_until(start + Duration::from_millis(due)) => {}
                            () = page.wake.notified() => {}
                        }
                    }
                    _ => page.wake.notified().await,
                }

                page.pump();
            }
        }))
    }

    /// `text` returns `None` before the first output.
    pub fn observe_output(&self, text: impl FnOnce() -> Option<String>) {
        let now = self.now();
        let mut state = self.state.borrow_mut();

        if state.driver.is_empty() {
            return;
        }

        state.driver.observe_output(text().as_deref(), now);
        drop(state);
        self.wake.notify_one();
    }

    pub fn observe_scene(&self) {
        let now = self.now();

        self.state.borrow_mut().driver.observe_scene(now);
        self.wake.notify_one();
    }

    pub fn perform(&self, action: &WindowAction) -> Result<(), Refusal> {
        let now = self.now();
        let result = {
            let mut state = self.state.borrow_mut();

            state.host.advance(now);

            let result = state.host.perform(action);

            state.record_window(now);

            result
        };

        self.pump();

        result
    }

    pub fn create_report(&self) -> Option<WindowReport> {
        let state = self.state.borrow();

        if state.host.history().next().is_none() && state.driver.is_empty() {
            return None;
        }

        Some(WindowReport::new(
            state.host.history().cloned().collect(),
            state.reports.clone(),
            &state.errors,
            state.driver.format(),
            state.timeline.clone(),
            state.is_game,
        ))
    }

    fn now(&self) -> u64 {
        self.start.get().map_or(0, |start| {
            u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
        })
    }

    fn find_next_due(&self) -> Option<u64> {
        let state = self.state.borrow();

        [state.driver.next_due(), state.host.next_event_time()]
            .into_iter()
            .flatten()
            .min()
    }

    fn pump(&self) {
        if self.start.get().is_none() {
            return;
        }

        let now = self.now();
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let has_action = state.driver.perform_due(&mut state.host, now);

        self.send_events(state, now, has_action);
    }

    fn send_events(&self, state: &mut PageState, now: u64, has_change: bool) {
        let events = state.host.update(now);

        for event in &events {
            self.inbox.push(event.to_protocol());
        }

        if has_change || !events.is_empty() {
            state.record_window(now);
        }
    }
}

impl PageState {
    fn record_window(&mut self, now: u64) {
        let window = self
            .host
            .window()
            .filter(|window| window.is_visible())
            .cloned();

        if self.timeline.len() >= WindowPage::TIMELINE_LIMIT {
            self.timeline.remove(0);
        }

        self.timeline.push((now, window));
    }
}

impl GuiHost for WindowPage {
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]) {
        let now = self.now();

        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;

            if let Err(error) =
                state
                    .host
                    .apply_protocol(&ops, (!censor.is_empty()).then_some(censor), now)
            {
                state.errors.push((now, error.to_string()));
            }

            state.driver.observe(&state.host);
            state.record_window(now);
        }

        self.wake.notify_one();
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }

    fn read_events(&self, count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        let now = self.now();
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let has_action = state.driver.read(&mut state.host, count, now);

        self.send_events(state, now, has_action);

        Box::pin(std::future::ready(()))
    }

    fn report(&self, report: GuiEventReport) {
        let now = self.now();

        self.state.borrow_mut().reports.push((now, report));
    }
}

impl Drop for WindowDriverTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}
