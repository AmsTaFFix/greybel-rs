use std::cell::RefCell;
use std::future::Future;

use futures_channel::oneshot;
use js_sys::{Array, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{EventTarget, MessageEvent};

const MESSAGE_KEY: &str = "greybelLaunch";

/// What the web daemon starts a worker with: `{ greybelLaunch: { task, arguments } }`, posted before its ports.
/// Without a daemon, as in tests, the host posts no task.
pub struct WorkerLaunch {
    pub task: Option<u64>,
    pub arguments: Vec<String>,
}

impl WorkerLaunch {
    /// Call during module initialization, before the host's first message arrives. The launch resumes the future
    /// before the worker receives the ports, so install the ports' `WorkerBootstrap` right after it.
    pub fn accept() -> impl Future<Output = Self> {
        let (sender, receiver) = oneshot::channel();
        let sender = RefCell::new(Some(sender));
        let scope: EventTarget = js_sys::global().unchecked_into();
        let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let Ok(launch) = Reflect::get(&event.data(), &JsValue::from_str(MESSAGE_KEY)) else {
                return;
            };

            if !launch.is_object() {
                return;
            }

            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(Self::read(&launch));
            }
        });
        let _ =
            scope.add_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

        async move {
            let launch = receiver.await.unwrap_or(Self {
                task: None,
                arguments: Vec::new(),
            });
            let _ = scope
                .remove_event_listener_with_callback("message", listener.as_ref().unchecked_ref());

            launch
        }
    }

    fn read(launch: &JsValue) -> Self {
        let field = |name: &str| Reflect::get(launch, &JsValue::from_str(name)).ok();

        Self {
            task: field("task")
                .and_then(|task| task.as_f64())
                .map(Self::to_task),
            arguments: field("arguments")
                .filter(Array::is_array)
                .map(|arguments| {
                    Array::from(&arguments)
                        .iter()
                        .filter_map(|argument| argument.as_string())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "task ids are integers below 2^53"
    )]
    fn to_task(task: f64) -> u64 {
        task as u64
    }
}
