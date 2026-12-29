//! The threads that work while the window keeps drawing.

use std::future::Future;

use tokio::{
    runtime::{Handle, Runtime},
    task::{spawn_blocking, JoinHandle},
};

/// The core needs the threads of Tokio, and the window has its own. Work for the core is therefore handed over here. Cheap to
/// share.
#[derive(Clone)]
pub struct Threads(Handle);

impl Threads {
    /// Starts them. They end with the app, so there is nothing to end them before.
    pub fn new() -> Result<Self, String> {
        let threads = Runtime::new().map_err(|why| format!("There are no threads: {why}"))?;
        let threads: &'static Runtime = Box::leak(Box::new(threads));
        Ok(Self(threads.handle().clone()))
    }

    /// The threads this code already runs on, for tests.
    pub fn current() -> Self {
        Self(Handle::current())
    }

    /// Starts work that nobody waits for.
    pub(crate) fn start<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> JoinHandle<T> {
        self.0.spawn(work)
    }

    /// Does work there, and waits for it.
    pub(crate) async fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<T, String> {
        self.start(work).await.map_err(|why| why.to_string())?
    }
}

/// Does work that blocks its thread, such as reading from the disk, and waits for it. Only for code that runs on
/// [`Threads`].
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    spawn_blocking(work).await.map_err(|why| why.to_string())?
}
