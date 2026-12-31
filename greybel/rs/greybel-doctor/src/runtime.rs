use std::future::Future;

/// Runs the async clients of the daemon and the message hook for the doctor's blocking checks and fixes; callers on
/// an async runtime call the doctor from a blocking task.
pub struct LocalRuntime;

impl LocalRuntime {
    pub fn block_on<T>(future: impl Future<Output = T>) -> T {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        tokio::task::LocalSet::new().block_on(&runtime, future)
    }
}
