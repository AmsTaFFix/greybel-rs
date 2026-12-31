#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::ptr;

use super::input::InputDispatch;
use super::outbox::Outbox;
use super::request_guard::RequestGuard;
use super::ultralight::text::{OwnedString, read};
#[allow(clippy::wildcard_imports)]
use super::ultralight::types::*;
use super::ultralight::{Functions, Ultralight};
use crate::protocol::renderer::{
    Command, Console, Cursor, Load, LoadFailure, LoadStage, LogLevel, MessageLevel,
};

thread_local! {
    /// Views by the address of their bootstrap's `send` function.
    static SEND_FUNCTIONS: RefCell<HashMap<usize, u32>> = RefCell::new(HashMap::new());
}

/// A view and its load state. Ultralight's callbacks receive a shared pointer to it, so the state is in cells.
pub struct Page {
    pub id: u32,
    pub view: UlView,
    bootstrap: Option<CString>,
    is_bootstrap_complete: Cell<bool>,
    is_dom_ready: Cell<bool>,
    script_queue: RefCell<Vec<String>>,
    send_function: Cell<usize>,
}

impl Page {
    pub const BASE_URL: &str = "file:///asset/";

    pub fn new(id: u32, view: UlView, bootstrap: &str) -> Self {
        let bootstrap = (!bootstrap.trim().is_empty()).then(|| CString::new(bootstrap));
        let bootstrap = match bootstrap {
            Some(Ok(bootstrap)) => Some(bootstrap),
            Some(Err(_)) => {
                Outbox::log(
                    LogLevel::Error,
                    format!("view {id}: the bootstrap contains a NUL character"),
                );

                None
            }
            None => None,
        };

        Self {
            id,
            view,
            bootstrap,
            is_bootstrap_complete: Cell::new(false),
            is_dom_ready: Cell::new(false),
            script_queue: RefCell::new(Vec::new()),
            send_function: Cell::new(0),
        }
    }

    /// Registers the callbacks; `self` must outlive the view.
    pub fn listen(&self, functions: &Functions) {
        let data = ptr::from_ref(self).cast_mut().cast::<c_void>();
        let view = self.view;

        // SAFETY: the callbacks match Ultralight's signatures and `data` is valid until the view is destroyed.
        unsafe {
            (functions.view_set_change_cursor_callback)(view, report_cursor, data, None);
            (functions.view_set_add_console_message_callback)(
                view,
                report_console_message,
                data,
                None,
            );
            (functions.view_set_begin_loading_callback)(view, guard_load_begin, data, None);
            (functions.view_set_finish_loading_callback)(view, report_load_finish, data, None);
            (functions.view_set_fail_loading_callback)(view, report_load_failure, data, None);
            (functions.view_set_window_object_ready_callback)(view, run_bootstrap, data, None);
            (functions.view_set_dom_ready_callback)(view, run_script_queue, data, None);
            (functions.view_set_create_child_view_callback)(view, refuse_child_view, data, None);
            (functions.view_set_download_request_callback)(view, refuse_download, data, None);
        }
    }

    pub fn load_html(&self, functions: &Functions, html: &str) {
        self.is_dom_ready.set(false);
        self.is_bootstrap_complete.set(false);

        let html = OwnedString::new(functions, &RequestGuard::protect(html));
        let url = OwnedString::new(functions, Self::BASE_URL);

        // SAFETY: the view and strings are valid.
        unsafe { (functions.view_load_html_with_params)(self.view, html.handle, url.handle, false) }
    }

    pub fn evaluate_script(&self, functions: &Functions, script: String) {
        if self.is_dom_ready.get() {
            self.run_script(functions, &script);
        } else {
            self.script_queue.borrow_mut().push(script);
        }
    }

    pub fn destroy(&self, functions: &Functions) {
        self.unregister_send_function();

        // SAFETY: the view is destroyed once, by its owner.
        unsafe { (functions.destroy_view)(self.view) }
    }

    fn run_script(&self, functions: &Functions, script: &str) {
        let script = OwnedString::new(functions, script);
        let mut exception: UlString = ptr::null_mut();

        // SAFETY: the view owns the returned strings.
        unsafe { (functions.view_evaluate_script)(self.view, script.handle, &raw mut exception) };

        let exception = read(functions, exception);

        if !exception.is_empty() {
            Outbox::log(
                LogLevel::Error,
                format!("view {}: script failed: {exception}", self.id),
            );
        }
    }

    /// Calls the bootstrap's function with a new `send` function, which is no property of the page's objects.
    fn bootstrap(&self, functions: &Functions) {
        self.unregister_send_function();
        self.is_bootstrap_complete.set(true);

        let Some(bootstrap) = &self.bootstrap else {
            return;
        };

        // SAFETY: the context stays locked while it is used; every created string is released.
        unsafe {
            let context = (functions.view_lock_js_context)(self.view);
            let name = (functions.js_string_create_with_utf8_c_string)(c"send".as_ptr());
            let send = (functions.js_object_make_function_with_callback)(
                context,
                name,
                call_send_function,
            );

            (functions.js_string_release)(name);
            self.send_function.set(send as usize);
            SEND_FUNCTIONS.with_borrow_mut(|table| table.insert(send as usize, self.id));

            let script = (functions.js_string_create_with_utf8_c_string)(bootstrap.as_ptr());
            let mut exception: JsValueRef = ptr::null();
            let value = (functions.js_evaluate_script)(
                context,
                script,
                ptr::null_mut(),
                ptr::null_mut(),
                1,
                &raw mut exception,
            );

            (functions.js_string_release)(script);

            if exception.is_null() && !value.is_null() {
                let function = (functions.js_value_to_object)(context, value, &raw mut exception);

                if function.is_null() || !(functions.js_object_is_function)(context, function) {
                    Outbox::log(
                        LogLevel::Error,
                        format!("view {}: the bootstrap is no function", self.id),
                    );
                } else {
                    let arguments = [send.cast_const()];

                    (functions.js_object_call_as_function)(
                        context,
                        function,
                        ptr::null_mut(),
                        arguments.len(),
                        arguments.as_ptr(),
                        &raw mut exception,
                    );
                }
            }

            if !exception.is_null() {
                let message = read_js_value(functions, context, exception);

                Outbox::log(
                    LogLevel::Error,
                    format!("view {}: the bootstrap failed: {message}", self.id),
                );
            }

            (functions.view_unlock_js_context)(self.view);
        }
    }

    fn unregister_send_function(&self) {
        let function = self.send_function.replace(0);

        if function != 0 {
            SEND_FUNCTIONS.with_borrow_mut(|table| table.remove(&function));
        }
    }

    /// WebKit creates the window object, which runs the bootstrap, on the first script; `void 0` creates it for pages
    /// without scripts.
    fn flush_script_queue(&self, functions: &Functions) {
        self.is_dom_ready.set(true);

        if !self.is_bootstrap_complete.get() && self.bootstrap.is_some() {
            self.run_script(functions, "void 0");
        }

        let scripts = self.script_queue.take();

        for script in scripts {
            self.run_script(functions, &script);
        }
    }

    fn push_load(&self, stage: LoadStage, url: String, failure: Option<LoadFailure>) {
        Outbox::push(Load {
            view: self.id,
            stage,
            url: url.into(),
            failure,
        });
    }
}

/// # Safety
/// `data` is the page [`Page::listen`] registered.
unsafe fn page<'a>(data: *mut c_void) -> &'a Page {
    // SAFETY: guaranteed by the caller.
    unsafe { &*data.cast::<Page>() }
}

unsafe extern "C" fn report_cursor(data: *mut c_void, _view: UlView, cursor: i32) {
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    Outbox::push(Cursor {
        view: page.id,
        cursor,
    });
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn report_console_message(
    data: *mut c_void,
    _view: UlView,
    _source: u32,
    level: u32,
    message: UlString,
    line: u32,
    column: u32,
    source_id: UlString,
) {
    let Some(functions) = Ultralight::functions() else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };
    let level = match level {
        0 => MessageLevel::Log,
        1 => MessageLevel::Warning,
        2 => MessageLevel::Error,
        3 => MessageLevel::Debug,
        _ => MessageLevel::Information,
    };

    Outbox::push(Console {
        view: page.id,
        level,
        message: read(functions, message).into(),
        source: read(functions, source_id).into(),
        line,
        column,
    });
}

unsafe extern "C" fn guard_load_begin(
    data: *mut c_void,
    view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = Ultralight::functions() else {
        return;
    };

    if !main_frame {
        return;
    }

    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };
    let url = read(functions, url);

    if !RequestGuard::allows_navigation(&url) {
        // SAFETY: the view is the caller.
        unsafe { (functions.view_stop)(view) };

        Outbox::log(
            LogLevel::Warning,
            format!("view {}: blocked navigation to {url}", page.id),
        );

        return;
    }

    page.is_bootstrap_complete.set(false);
    page.push_load(LoadStage::Begin, url, None);
}

unsafe extern "C" fn report_load_finish(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = Ultralight::functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.push_load(LoadStage::Finish, read(functions, url), None);
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn report_load_failure(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
    description: UlString,
    domain: UlString,
    code: i32,
) {
    let Some(functions) = Ultralight::functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.push_load(
        LoadStage::Failure,
        read(functions, url),
        Some(LoadFailure {
            code,
            description: read(functions, description),
            domain: read(functions, domain),
        }),
    );
}

unsafe extern "C" fn run_bootstrap(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = Ultralight::functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.bootstrap(functions);
    page.push_load(LoadStage::WindowObjectReady, read(functions, url), None);
}

unsafe extern "C" fn run_script_queue(
    data: *mut c_void,
    _view: UlView,
    _frame: u64,
    main_frame: bool,
    url: UlString,
) {
    let Some(functions) = Ultralight::functions().filter(|_| main_frame) else {
        return;
    };
    // SAFETY: `data` is the registered page.
    let page = unsafe { page(data) };

    page.flush_script_queue(functions);
    page.push_load(LoadStage::DomReady, read(functions, url), None);
}

unsafe extern "C" fn refuse_child_view(
    _data: *mut c_void,
    _view: UlView,
    _opener: UlString,
    _target: UlString,
    _popup: bool,
    _rectangle: UlIntRect,
) -> UlView {
    ptr::null_mut()
}

unsafe extern "C" fn refuse_download(
    _data: *mut c_void,
    _view: UlView,
    _id: u32,
    _url: UlString,
) -> bool {
    false
}

unsafe extern "C" fn call_send_function(
    context: JsContextRef,
    function: JsObjectRef,
    _this: JsObjectRef,
    argument_count: usize,
    arguments: *const JsValueRef,
    _exception: *mut JsValueRef,
) -> JsValueRef {
    let Some(functions) = Ultralight::functions() else {
        return ptr::null();
    };
    // SAFETY: the context is the caller's.
    let null = unsafe { (functions.js_value_make_null)(context) };

    if argument_count < 2 || arguments.is_null() {
        return null;
    }

    let Some(view) = SEND_FUNCTIONS.with_borrow(|table| table.get(&(function as usize)).copied())
    else {
        return null;
    };
    // SAFETY: JavaScriptCore passes `argument_count` arguments.
    let arguments = unsafe { std::slice::from_raw_parts(arguments, argument_count) };
    // SAFETY: the values belong to the caller's context.
    let text = |value| unsafe { read_js_value(functions, context, value) };

    Outbox::push(Command {
        view,
        name: text(arguments[0]).into(),
        argument: text(arguments[1]).into(),
        is_trusted: InputDispatch::is_active(),
    });

    null
}

/// # Safety
/// `value` belongs to `context`.
unsafe fn read_js_value(functions: &Functions, context: JsContextRef, value: JsValueRef) -> String {
    // SAFETY: guaranteed by the caller; the string is released after it is copied.
    unsafe {
        let string = (functions.js_value_to_string_copy)(context, value, ptr::null_mut());

        if string.is_null() {
            return String::new();
        }

        let mut buffer = vec![0_u8; (functions.js_string_get_maximum_utf8_c_string_size)(string)];
        let length = (functions.js_string_get_utf8_c_string)(
            string,
            buffer.as_mut_ptr().cast::<c_char>(),
            buffer.len(),
        );

        (functions.js_string_release)(string);
        buffer.truncate(length.saturating_sub(1));

        String::from_utf8_lossy(&buffer).into_owned()
    }
}
