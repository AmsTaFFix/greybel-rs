use std::future::Future;
use std::io;

use tokio::runtime::Runtime;
use tokio::task::LocalSet;

pub struct CommandRuntime {
    runtime: Runtime,
    local_set: LocalSet,
}

impl CommandRuntime {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
            local_set: LocalSet::new(),
        })
    }

    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.local_set.block_on(&self.runtime, future)
    }
}
