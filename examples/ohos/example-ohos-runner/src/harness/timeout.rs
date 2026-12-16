//! `tokio::time` is not usable here: the OHOS launch path does not create a
//! tokio runtime, so `Handle::current()` panics inside a Dioxus future.
//! `futures-timer` only needs a std thread and works without a runtime.

use std::future::Future;
use std::time::Duration;

use futures_timer::Delay;
use futures_util::future::{select, Either};

/// Returns `None` when `duration` elapses before `future` finishes.
pub async fn with_timeout<F: Future>(duration: Duration, future: F) -> Option<F::Output> {
    let mut future = Box::pin(future);
    let mut delay = Box::pin(Delay::new(duration));
    match select(future.as_mut(), delay.as_mut()).await {
        Either::Left((output, _)) => Some(output),
        Either::Right(_) => None,
    }
}

/// Minimal executor for tests: the OHOS launch path has no runtime to block
/// on, and the tests must not depend on tokio either. Shared with the
/// `harness` tests that need to drive `run()` to completion.
#[cfg(test)]
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn wake(_: *const ()) {}
    fn wake_by_ref(_: *const ()) {}
    fn drop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);

    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Poll;

    #[test]
    fn completes_before_timeout() {
        let output = block_on(with_timeout(
            Duration::from_secs(5),
            std::future::ready(42u32),
        ));
        assert_eq!(output, Some(42));
    }

    #[test]
    fn times_out_a_pending_future() {
        let pending = std::future::poll_fn(|_cx| Poll::<()>::Pending);
        let output = block_on(with_timeout(Duration::from_millis(20), pending));
        assert!(output.is_none());
    }
}
