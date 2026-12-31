use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rmcp::model::{CallToolResponse, ContentBlock};
use serde_json::{Map, Value};
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::Instant;

/// Runs measured in-game calls one at a time: Grey Hack runs every program on one interpreter thread, so overlapping
/// runs distort each other's timings.
#[derive(Clone, Default)]
pub struct GameQueue {
    lock: Rc<Mutex<()>>,
    last_contact: Rc<RefCell<Option<GameContact>>>,
}

struct GameContact {
    time: Instant,
    tool: String,
}

pub struct GameTurn<'a> {
    _guard: MutexGuard<'a, ()>,
    queue: &'a GameQueue,
    tool: String,
    wait_time: Duration,
}

impl GameQueue {
    const SERIAL_TOOLS: [&str; 3] = ["run", "benchmark", "run_tests"];
    const UNREACHABLE_HOOK: &str = "Grey Hack's message hook doesn't respond on port";
    const WAIT_NOTICE_THRESHOLD: Duration = Duration::from_millis(50);

    pub fn requires_queue(tool: &str, arguments: Option<&Map<String, Value>>) -> bool {
        Self::SERIAL_TOOLS.contains(&tool)
            && arguments.and_then(|arguments| arguments.get("in_game")) == Some(&Value::Bool(true))
    }

    pub async fn enter(&self, tool: &str) -> GameTurn<'_> {
        let start = Instant::now();
        let guard = self.lock.lock().await;

        GameTurn {
            _guard: guard,
            queue: self,
            tool: tool.to_owned(),
            wait_time: start.elapsed(),
        }
    }
}

impl GameTurn<'_> {
    pub fn complete(&self, response: &mut CallToolResponse) {
        let CallToolResponse::Complete(result) = response else {
            return;
        };
        let is_unreachable = result.content.iter().any(|content| {
            content
                .as_text()
                .is_some_and(|text| text.text.contains(GameQueue::UNREACHABLE_HOOK))
        });

        if self.wait_time >= GameQueue::WAIT_NOTICE_THRESHOLD {
            result.content.push(ContentBlock::text(format!(
                "Waited {:.1} s for an earlier in-game call to finish: in-game runs take turns so their timings \
                 don't overlap.",
                self.wait_time.as_secs_f64()
            )));
        }

        if !is_unreachable {
            *self.queue.last_contact.borrow_mut() = Some(GameContact {
                time: Instant::now(),
                tool: self.tool.clone(),
            });

            return;
        }

        if let Some(contact) = self.queue.last_contact.borrow().as_ref() {
            let elapsed = contact.time.elapsed().as_secs();

            result.content.push(ContentBlock::text(format!(
                "The message hook last responded to this server {} min {} s ago, for `{}`, and stopped responding since: \
                 Grey Hack was closed, stopped or crashed after that call. Grey Hack's player.log ends with its last \
                 messages; a game killed by a signal logs nothing.",
                elapsed / 60,
                elapsed % 60,
                contact.tool
            )));
        }
    }
}
