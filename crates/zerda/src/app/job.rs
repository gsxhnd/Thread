use cpui::Waker;
use tokio::{runtime::Runtime, sync::oneshot, task::AbortHandle};
pub(super) struct Job<T> {
    result: oneshot::Receiver<T>,
    abort: AbortHandle,
}

impl<T: Send + 'static> Job<T> {
    pub(super) fn start(
        runtime: &Runtime,
        waker: Waker,
        future: impl Future<Output = T> + Send + 'static,
    ) -> Self {
        let (tx, result) = oneshot::channel();
        let handle = runtime.spawn(async move {
            let _ = tx.send(future.await);
            waker.wake();
        });
        Self {
            result,
            abort: handle.abort_handle(),
        }
    }
    pub(super) fn take(slot: &mut Option<Self>) -> Option<Result<T, String>> {
        let result = match slot.as_mut()?.result.try_recv() {
            Err(oneshot::error::TryRecvError::Empty) => return None,
            Err(_) => Err("后台任务意外结束".into()),
            Ok(x) => Ok(x),
        };
        *slot = None;
        Some(result)
    }
}
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.abort.abort();
    }
}
