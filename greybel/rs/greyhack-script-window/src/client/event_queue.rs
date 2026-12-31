use std::collections::VecDeque;

use serde::Serialize;

use crate::model::GuiEventType;

/// `ScriptWindow.pendingEvents`: the events the widgets raised that wait for `Update` to send them, one per 200 ms.
#[derive(Debug, Clone, Default)]
pub struct EventQueue {
    queue: VecDeque<(String, GuiEventType)>,
    last_entry: Option<(String, GuiEventType)>,
    last_send_time: Option<u64>,
    log: Vec<PageEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageEvent {
    /// Milliseconds on the page's clock.
    pub time: u64,
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: GuiEventType,
    pub outcome: PageOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PageOutcome {
    #[serde(rename = "queued")]
    Queue,
    #[serde(rename = "sent")]
    Send { time: u64 },
    /// Equal to the last queued event while the queue wasn't empty.
    Duplicate,
    /// 16 events were queued.
    Full,
    /// The window closed with the event still queued.
    #[serde(rename = "cleared")]
    Clear,
}

impl EventQueue {
    pub const CAPACITY: usize = 16;
    /// `ScriptWindow.MinEventInterval`.
    pub const MIN_INTERVAL: u64 = 200;

    /// `SendEvent`.
    pub(crate) fn push(&mut self, id: &str, kind: GuiEventType, time: u64) {
        let item = (id.to_owned(), kind);
        let outcome = if !self.queue.is_empty() && self.last_entry.as_ref() == Some(&item) {
            PageOutcome::Duplicate
        } else if self.queue.len() >= Self::CAPACITY {
            PageOutcome::Full
        } else {
            self.last_entry = Some(item.clone());
            self.queue.push_back(item);

            PageOutcome::Queue
        };

        self.log.push(PageEvent {
            time,
            id: Some(id.to_owned()),
            kind,
            outcome,
        });
    }

    /// `Update`'s send: the oldest event once 200 ms have passed since the previous send.
    pub(crate) fn take_due(&mut self, time: u64) -> Option<(String, GuiEventType)> {
        if self
            .last_send_time
            .is_some_and(|last| time.saturating_sub(last) < Self::MIN_INTERVAL)
        {
            return None;
        }

        let item = self.queue.pop_front()?;

        self.mark_send(Some(&item.0), item.1, time);

        Some(item)
    }

    #[must_use]
    pub fn next_due(&self) -> Option<u64> {
        if self.queue.is_empty() {
            return None;
        }

        Some(
            self.last_send_time
                .map_or(0, |last| last + Self::MIN_INTERVAL),
        )
    }

    /// `CloseTaskBar`: the queue is cleared and `close` is sent at once.
    pub(crate) fn close(&mut self, time: u64) {
        self.queue.clear();
        for event in &mut self.log {
            if event.outcome == PageOutcome::Queue {
                event.outcome = PageOutcome::Clear;
            }
        }

        self.log.push(PageEvent {
            time,
            id: None,
            kind: GuiEventType::Close,
            outcome: PageOutcome::Send { time },
        });
        self.last_send_time = Some(time);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, GuiEventType)> {
        self.queue.iter().map(|(id, kind)| (id.as_str(), *kind))
    }

    #[must_use]
    pub fn log(&self) -> &[PageEvent] {
        &self.log
    }

    fn mark_send(&mut self, id: Option<&str>, kind: GuiEventType, time: u64) {
        self.last_send_time = Some(time);

        if let Some(event) = self.log.iter_mut().find(|event| {
            event.outcome == PageOutcome::Queue && event.id.as_deref() == id && event.kind == kind
        }) {
            event.outcome = PageOutcome::Send { time };
        }
    }
}
