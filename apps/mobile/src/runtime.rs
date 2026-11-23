//! 共享异步运行时：为网络刷新、Clash API 调用与 age 备份加解密提供后台线程池。

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Builder, Runtime};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("lanpath-mobile-bg")
            .enable_all()
            .build()
            .expect("mobile tokio runtime")
    })
}

/// 在后台 tokio 运行时执行异步任务，并通过 NSH `spawn` 把结果安全回传引擎线程。
pub fn run_async<T, Fut, Done>(future: Fut, on_done: Done)
where
    T: Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
    Done: FnOnce(T) + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    runtime().spawn(async move {
        let value = future.await;
        let _ = tx.send(value);
    });
    nsh_core::prelude::spawn(async move {
        if let Ok(value) = rx.await {
            on_done(value);
        }
    });
}
