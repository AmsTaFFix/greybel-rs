use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greybel_io::{CensorMode, GuiEventReport, GuiHost, GuiInbox, GuiOp};
use greybel_io_web::protocol::client::ApplyGuiOps;
use greyhack_script_window::{
    Appearance, Censor, ScheduleDriver, ScriptWindow, WindowEventClock, WindowHost, WindowSchedule,
};
use tokio::sync::Notify;
use typecast_binary::Binary;
use typecast_core::Codec as _;

use super::page_file::PageFile;
use super::page_server::{PageFeed, WindowPageServer};
use crate::command::UiCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    Browser,
    Off,
}

pub struct CliWindowHost {
    this: Weak<Self>,
    mode: Cell<WindowMode>,
    core: RefCell<WindowHost>,
    start: Instant,
    inbox: Rc<GuiInbox>,
    feed: Rc<PageFeed>,
    server: RefCell<Option<WindowPageServer>>,
    driver: Option<RefCell<ScheduleDriver>>,
    tracker: RefCell<WindowTracker>,
    reports: RefCell<Vec<(u64, GuiEventReport)>>,
    has_notice: Cell<bool>,
    is_complete: Cell<bool>,
    wake: Notify,
    has_pump: Cell<bool>,
}

#[derive(Default)]
struct WindowTracker {
    open: Option<(u32, usize)>,
    creation_count: usize,
    show_order: Vec<usize>,
}

enum Transition {
    Show { index: usize },
    Close { index: usize },
}

impl CliWindowHost {
    const NO_BROWSER_VARIABLE: &str = "GREYBEL_NO_BROWSER";
    const STREAM_LIMIT: Duration = Duration::from_secs(1);

    pub fn new(mode: WindowMode, schedule: Option<WindowSchedule>) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            mode: Cell::new(mode),
            core: RefCell::new(WindowHost::new(Appearance::game(), Censor::default())),
            start: Instant::now(),
            inbox: Rc::default(),
            feed: Rc::default(),
            server: RefCell::default(),
            driver: schedule.map(|schedule| {
                RefCell::new(ScheduleDriver::new(&schedule, WindowEventClock::Window))
            }),
            tracker: RefCell::default(),
            reports: RefCell::default(),
            has_notice: Cell::new(false),
            is_complete: Cell::new(false),
            wake: Notify::new(),
            has_pump: Cell::new(false),
        })
    }

    pub async fn finish(&self) {
        self.is_complete.set(true);
        self.wake.notify_waiters();
        self.feed.end();
        self.feed.wait_for_streams(Self::STREAM_LIMIT).await;
        self.server.replace(None);

        if let Some(actions) = self
            .driver
            .as_ref()
            .and_then(|driver| driver.borrow().format())
        {
            eprintln!("{actions}");
        }
    }

    pub fn draw_last_window(&self) -> Option<Vec<u8>> {
        self.core
            .borrow()
            .history()
            .last()
            .map(|window| window.draw(1.0).encode_png())
    }

    pub fn write_screenshot(&self, file: &Path) -> std::io::Result<bool> {
        let Some(png) = self.draw_last_window() else {
            eprintln!(
                "The program showed no script window; {} wasn't written.",
                file.display()
            );

            return Ok(false);
        };

        std::fs::write(file, png)?;
        eprintln!("Saved the script window to {}.", file.display());

        Ok(true)
    }

    fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn track(&self, ops: &[GuiOp]) -> Vec<Transition> {
        let mut tracker = self.tracker.borrow_mut();
        let mut transitions = Vec::new();

        for op in ops {
            match op {
                GuiOp::CreateWindow { window, .. } => {
                    if let Some((_, index)) = tracker.open {
                        transitions.push(Transition::Close { index });
                    }

                    tracker.open = Some((*window, tracker.creation_count));
                    tracker.creation_count += 1;
                }
                GuiOp::ShowWindow { window } => {
                    let Some((open, index)) = tracker.open else {
                        continue;
                    };

                    if open != *window || tracker.show_order.contains(&index) {
                        continue;
                    }

                    tracker.show_order.push(index);
                    transitions.push(Transition::Show { index });
                }
                GuiOp::CloseWindow { window } => {
                    if let Some((open, index)) = tracker.open
                        && open == *window
                    {
                        tracker.open = None;
                        transitions.push(Transition::Close { index });
                    }
                }
                _ => {}
            }
        }

        transitions
    }

    fn report(&self, transitions: &[Transition]) {
        for transition in transitions {
            match (self.mode.get(), transition) {
                (WindowMode::Browser, Transition::Show { index, .. }) => self.open_page(*index),
                (WindowMode::Off, Transition::Show { index, .. }) => {
                    self.print_dump(*index);
                    self.print_notice();
                }
                (WindowMode::Off, Transition::Close { index }) => {
                    self.print_dump(*index);
                    self.print_program_events(*index);
                }
                (WindowMode::Browser, Transition::Close { .. }) => {}
            }
        }
    }

    fn with_window<T>(&self, index: usize, read: impl FnOnce(&ScriptWindow) -> T) -> Option<T> {
        self.core.borrow().history().nth(index).map(read)
    }

    fn print_dump(&self, index: usize) {
        if let Some(dump) = self.with_window(index, ScriptWindow::dump) {
            eprintln!("{}", dump.trim_end());
        }
    }

    /// Simulated runs report program events; Grey Hack does not.
    fn print_program_events(&self, index: usize) {
        let core = self.core.borrow();
        let windows: Vec<&ScriptWindow> = core.history().collect();
        let reports = self.reports.borrow();
        let events: Vec<String> = reports
            .iter()
            .filter(|(time, report)| {
                windows.iter().rposition(|window| {
                    i64::from(window.id()) == i64::from(report.window)
                        && window.creation_time() <= *time
                }) == Some(index)
            })
            .map(|(time, report)| format!("{} {}", ScriptWindow::seconds(*time), report.describe()))
            .collect();

        if !events.is_empty() {
            eprintln!("program events: {}", events.join(" · "));
        }
    }

    fn print_notice(&self) {
        if self.driver.is_some() || self.has_notice.replace(true) {
            return;
        }

        eprintln!(
            "With --gui off the window takes no events, so wait_event waits until Ctrl+C ends the program; --gui \
             browser shows the window, --gui-events plays scripted events."
        );
    }

    fn open_page(&self, index: usize) {
        let title = self
            .with_window(index, |window| window.title().to_owned())
            .unwrap_or_default();

        if !PageFile::is_embedded() {
            eprintln!(
                "This greybel was built without the script window page, so the window shows as with --gui off."
            );
            self.mode.set(WindowMode::Off);
            self.report(&[Transition::Show { index }]);

            return;
        }

        let is_new = self.server.borrow().is_none();

        if is_new {
            match WindowPageServer::start(Rc::clone(&self.feed), Rc::clone(&self.inbox)) {
                Ok(server) => {
                    self.server.replace(Some(server));
                }
                Err(error) => {
                    eprintln!(
                        "Can't serve the script window page ({error}), so the window shows as with --gui off."
                    );
                    self.mode.set(WindowMode::Off);
                    self.report(&[Transition::Show { index }]);

                    return;
                }
            }
        }

        let server = self.server.borrow();
        let Some(url) = server.as_ref().map(WindowPageServer::url) else {
            return;
        };

        eprintln!("Window {title:?}: {url}");

        if is_new
            && std::env::var_os(Self::NO_BROWSER_VARIABLE).is_none_or(|value| value.is_empty())
        {
            let _ = UiCommand::create_browser_command(url).spawn();
        }
    }

    fn encode(ops: &[GuiOp], censor: &[CensorMode]) -> Option<String> {
        let message = ApplyGuiOps {
            ops: Cow::Borrowed(ops),
            censor: (!censor.is_empty()).then_some(Cow::Borrowed(censor)),
        };

        Binary::to_bytes(&message)
            .ok()
            .map(|bytes| STANDARD.encode(bytes))
    }

    fn start_pump(&self) {
        if self.driver.is_none() || self.has_pump.replace(true) {
            return;
        }

        let Some(this) = self.this.upgrade() else {
            return;
        };

        tokio::task::spawn_local(async move {
            while !this.is_complete.get() {
                let wake_signal = this.wake.notified();
                let delay = this.play(this.now());

                tokio::select! {
                    () = wake_signal => {}
                    () = tokio::time::sleep(delay) => {}
                }
            }
        });
    }

    fn play(&self, now: u64) -> Duration {
        const IDLE: u64 = 1000;

        let Some(driver) = &self.driver else {
            return Duration::from_millis(IDLE);
        };
        let has_action = {
            let mut core = self.core.borrow_mut();

            driver.borrow_mut().perform_due(&mut core, now)
        };

        self.settle(has_action, now);

        let next = [
            Some(now + IDLE),
            driver.borrow().next_due(),
            self.core.borrow().next_event_time(),
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(now + IDLE)
        .max(now + 1);

        Duration::from_millis(next - now)
    }

    fn settle(&self, has_action: bool, now: u64) {
        if has_action {
            let former = {
                let mut tracker = self.tracker.borrow_mut();

                match tracker.open {
                    Some((_, index)) if self.core.borrow().window().is_none() => {
                        tracker.open = None;

                        Some(index)
                    }
                    _ => None,
                }
            };

            if let Some(index) = former {
                self.report(&[Transition::Close { index }]);
            }
        }

        self.deliver(now);
    }

    fn deliver(&self, now: u64) {
        let events = self.core.borrow_mut().update(now);

        for event in events {
            self.inbox.push(event.to_protocol());
        }
    }

    /// `at_wait` delivers scheduled events through the window's 200 ms spacing.
    async fn play_read(self: Rc<Self>, count: u32) {
        let Some(driver) = &self.driver else {
            return;
        };
        let now = self.now();
        let has_action = {
            let mut core = self.core.borrow_mut();

            driver.borrow_mut().read(&mut core, count, now)
        };

        self.settle(has_action, now);

        loop {
            let Some(due) = self.core.borrow().next_event_time() else {
                return;
            };

            tokio::time::sleep(Duration::from_millis(due.saturating_sub(self.now()).max(1))).await;
            self.deliver(self.now());
        }
    }
}

impl GuiHost for CliWindowHost {
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]) {
        let time = self.now();

        if let Some(message) = Self::encode(&ops, censor) {
            self.feed.push(message);
        }

        let protocol_censor = (!censor.is_empty()).then_some(censor);

        if let Err(error) = self
            .core
            .borrow_mut()
            .apply_protocol(&ops, protocol_censor, time)
        {
            eprintln!("The script window can't take the program's changes: {error}.");
        }

        let transitions = self.track(&ops);

        if let Some(driver) = &self.driver {
            driver.borrow_mut().observe(&self.core.borrow());
        }

        self.report(&transitions);
        self.start_pump();
        self.wake.notify_waiters();
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }

    fn report(&self, report: GuiEventReport) {
        self.reports.borrow_mut().push((self.now(), report));
    }

    fn read_events(&self, count: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        match self.this.upgrade() {
            Some(this) => Box::pin(this.play_read(count)),
            None => Box::pin(std::future::ready(())),
        }
    }
}
