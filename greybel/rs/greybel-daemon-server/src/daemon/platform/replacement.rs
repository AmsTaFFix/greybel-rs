use std::path::PathBuf;

use futures_util::future::LocalBoxFuture;

use crate::protocol::host::UpdateFailure;

pub trait DaemonReplacement {
    fn resolve<'a>(
        &'a self,
        version: Option<&'a str>,
        requirement: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<UpdateTarget, UpdateFailure>>;

    fn replace<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> LocalBoxFuture<'a, Result<u32, UpdateFailure>>;
}

#[derive(Debug, Clone)]
pub struct UpdateTarget {
    pub version: String,
    pub program: PathBuf,
}
