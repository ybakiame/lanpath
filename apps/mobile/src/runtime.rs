//! 共享异步运行时：为网络刷新、Clash API 调用与 age 备份加解密提供后台线程池。

use std::cell::RefCell;
use std::future::Future;
use std::sync::OnceLock;

use nsh_core::prelude::Owner;
use tokio::runtime::{Builder, Runtime};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

thread_local! {
    static ROOT_OWNER: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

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

/// 记录根组件 `Owner`，确保关闭弹层或切页时不会误取消应用级后台任务。
pub fn register_root_owner(owner: Owner) {
    ROOT_OWNER.with(|slot| *slot.borrow_mut() = Some(owner));
}

fn root_owner() -> Owner {
    ROOT_OWNER
        .with(|slot| slot.borrow().filter(Owner::is_live))
        .unwrap_or_else(Owner::detached)
}

/// 在后台 tokio 运行时执行异步任务，并在应用根 `Owner` 下把结果安全回传引擎线程。
/// 回调仅应读写根 `MobileState` 信号或全局 Toast。
pub fn run_async<T, Fut, Done>(future: Fut, on_done: Done)
where
    T: Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
    Done: FnOnce(T) + 'static,
{
    run_async_in(root_owner(), future, on_done);
}

/// 在指定页面级 `Owner` 下执行异步回调：避免 `when(...)` 子弹层关闭时误取消，
/// 同时在页面真正卸载时自动取消回调，避免写入已释放的页面局部信号。
pub fn run_async_in<T, Fut, Done>(owner: Owner, future: Fut, on_done: Done)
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
    owner.run(|| {
        nsh_core::prelude::spawn(async move {
            if let Ok(value) = rx.await {
                on_done(value);
            }
        });
    });
}
