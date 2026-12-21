use std::{future::Future, sync::LazyLock};

use tokio::runtime::Runtime;

pub(crate) static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("nimble-desktop")
        .enable_all()
        .build()
        .expect("the desktop's runtime starts")
});

pub(crate) fn wait<F>(work: F) -> F::Output
where
    F: Future + Send,
    F::Output: Send,
{
    if tokio::runtime::Handle::try_current().is_err() {
        return RUNTIME.block_on(work);
    }
    std::thread::scope(|scope| {
        scope
            .spawn(|| RUNTIME.block_on(work))
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_zbus_runtime_does_not_hold_up_the_desktop() {
        let (done, finished) = std::sync::mpsc::channel();
        let tasks = 2 * std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::spawn(move || {
            zbus::block_on(async move {
                for _ in 0..tasks {
                    let done = done.clone();
                    tokio::spawn(async move {
                        wait(async {
                            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        });
                        let _ = done.send(());
                    });
                }
            });
        });
        for _ in 0..tasks {
            finished
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("the desktop's reply waited for a busy zbus worker");
        }
    }
}
