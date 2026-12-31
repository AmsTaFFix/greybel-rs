use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{EventTarget, MessageEvent};

const MESSAGE: &str = "message";

/// The browser discards messages that reach a worker without a listener.
pub(crate) struct MessageQueue {
    scope: EventTarget,
    messages: Rc<RefCell<Vec<MessageEvent>>>,
    listener: Closure<dyn Fn(MessageEvent)>,
}

impl MessageQueue {
    pub(crate) fn listen() -> Self {
        let scope: EventTarget = js_sys::global().unchecked_into();
        let messages: Rc<RefCell<Vec<MessageEvent>>> = Rc::default();
        let listener = Closure::<dyn Fn(MessageEvent)>::new({
            let messages = Rc::clone(&messages);

            move |message| messages.borrow_mut().push(message)
        });
        let _ = scope.add_event_listener_with_callback(MESSAGE, listener.as_ref().unchecked_ref());

        Self {
            scope,
            messages,
            listener,
        }
    }

    pub(crate) fn replay(self) {
        let _ = self
            .scope
            .remove_event_listener_with_callback(MESSAGE, self.listener.as_ref().unchecked_ref());

        for message in self.messages.take() {
            let _ = self.scope.dispatch_event(&message);
        }
    }
}
