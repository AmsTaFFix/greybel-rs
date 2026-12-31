use std::cell::{Cell, RefCell};

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    static WRITE_OPERATION: Cell<Option<(u32, u64)>> = const { Cell::new(None) };
}

/// The bridge's input during its dispatch. Page handlers run synchronously within it, so commands sent in it are
/// trusted input. Clipboard reads and writes use only the text and Copy or Cut operation supplied with this input.
pub struct InputDispatch;

impl InputDispatch {
    pub fn run<T>(
        view: u32,
        clipboard: Option<String>,
        write_operation: Option<u64>,
        dispatch: impl FnOnce() -> T,
    ) -> T {
        ACTIVE.set(true);
        CLIPBOARD.set(clipboard);
        WRITE_OPERATION.set(write_operation.map(|operation| (view, operation)));

        let result = dispatch();

        ACTIVE.set(false);
        CLIPBOARD.set(None);
        WRITE_OPERATION.set(None);

        result
    }

    pub fn is_active() -> bool {
        ACTIVE.get()
    }

    pub fn clipboard() -> Option<String> {
        CLIPBOARD.with_borrow(Clone::clone)
    }

    pub fn clipboard_write() -> Option<(u32, u64)> {
        WRITE_OPERATION.get()
    }
}
