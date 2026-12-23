//! External URL handling shared by desktop platforms: open a URL with the
//! system handler and, on OpenHarmony, reveal a directory in the file manager.
//!
//! Validation mirrors the `ohos.url` bridge plugin so bad input fails on the
//! caller side before any system intent is started. OHOS routes opening through
//! the URL bridge plugin; other platforms use the `webbrowser` crate.

use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

/// Validates that `url` is an absolute URL with a scheme and no whitespace.
///
/// The scheme must start with an ASCII letter and contain only letters,
/// digits, `+`, `-`, or `.`.
pub fn validate_url(url: &str) -> Result<(), String> {
    let Some((scheme, remainder)) = url.split_once(':') else {
        return Err(
            "url must be an absolute URL with a scheme (e.g. https://... or mailto:...)".into(),
        );
    };
    let scheme = scheme.trim();
    let mut chars = scheme.chars();
    let valid_scheme = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid_scheme {
        return Err(
            "URL scheme must start with a letter and contain only letters, digits, '+', '-' or '.'"
                .into(),
        );
    }
    if remainder.is_empty() {
        return Err("url must contain a non-empty URI value".into());
    }
    if url.chars().any(char::is_whitespace) {
        return Err("url must not contain whitespace".into());
    }
    Ok(())
}

/// Validates an absolute reveal path for the file manager.
///
/// The path must be non-empty, contain no NUL or ASCII control characters,
/// start with `/`, and contain no `..` path component.
pub fn validate_reveal_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("path must not be empty".into());
    }
    // ASCII control characters include NUL (`\0`).
    if path.chars().any(|c| c.is_ascii_control()) {
        return Err("path must not contain control characters".into());
    }
    if !path.starts_with('/') {
        return Err("path must be an absolute path starting with '/'".into());
    }
    if path.split('/').any(|component| component == "..") {
        return Err("path must not contain '..' components".into());
    }
    Ok(())
}

/// Opens `url` with the platform's default URL handler.
///
/// The URL is validated before dispatch. On OpenHarmony the URL bridge plugin
/// handles the request; on other desktop platforms `webbrowser` is used.
pub async fn open_url(url: impl Into<String>) -> anyhow::Result<()> {
    let url = url.into();
    validate_url(&url).map_err(anyhow::Error::msg)?;

    #[cfg(target_env = "ohos")]
    {
        imp::open_validated_url(url).await
    }
    #[cfg(not(target_env = "ohos"))]
    {
        webbrowser::open(&url)
            .map(|_| ())
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

/// Validates `url` and starts opening it without blocking the caller.
///
/// Returns a [`DetachedUrlTask`] that resolves to the open result. Invalid
/// URLs return `Err` synchronously before any platform dispatch. On
/// OpenHarmony the validated URL is handed to a named background thread
/// (`dioxus-open-url`) that drives the bridge future with
/// `futures::executor::block_on`. On other desktop platforms
/// `webbrowser::open` runs synchronously and the returned task is already
/// completed.
pub fn open_url_detached(url: impl Into<String>) -> Result<DetachedUrlTask, String> {
    let url = url.into();
    validate_url(&url)?;

    #[cfg(target_env = "ohos")]
    {
        Ok(DetachedUrlTask::spawn(move || {
            futures::executor::block_on(imp::open_validated_url(url))
                .map_err(|error| error.to_string())
        }))
    }
    #[cfg(not(target_env = "ohos"))]
    {
        Ok(DetachedUrlTask::completed(
            webbrowser::open(&url)
                .map(|_| ())
                .map_err(|error| error.to_string()),
        ))
    }
}

/// Handle to a detached URL open request.
///
/// Resolves to the result reported by the background open task. Dropping the
/// handle does not cancel a task that has already started.
pub struct DetachedUrlTask {
    receiver: futures_channel::oneshot::Receiver<Result<(), String>>,
}

impl Future for DetachedUrlTask {
    type Output = Result<(), String>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        match Pin::new(&mut self.receiver).poll(cx) {
            Poll::Ready(Ok(result)) => Poll::Ready(result),
            Poll::Ready(Err(_)) => Poll::Ready(Err("URL open task was canceled".into())),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl DetachedUrlTask {
    /// Waits for the detached task to finish and returns its result.
    pub async fn wait(self) -> Result<(), String> {
        self.await
    }

    /// Creates a task that is already resolved with `result`.
    pub(crate) fn completed(result: Result<(), String>) -> Self {
        let (tx, rx) = futures_channel::oneshot::channel();
        if tx.send(result).is_err() {
            tracing::debug!("detached URL task receiver dropped before completion");
        }
        Self { receiver: rx }
    }

    /// Spawns `f` on the named `dioxus-open-url` thread and returns its handle.
    ///
    /// Only compiled for OHOS production (where `open_url_detached` spawns the
    /// bridge future on a thread) and host tests.
    #[cfg(any(test, target_env = "ohos"))]
    pub(crate) fn spawn_with_handle<F>(f: F) -> Result<(Self, std::thread::JoinHandle<()>), String>
    where
        F: FnOnce() -> Result<(), String> + Send + 'static,
    {
        let (tx, rx) = futures_channel::oneshot::channel();
        let handle = std::thread::Builder::new()
            .name("dioxus-open-url".into())
            .spawn(move || {
                let result = f();
                if let Err(err) = &result {
                    tracing::error!("failed to open URL: {err}");
                }
                if tx.send(result).is_err() {
                    tracing::debug!("URL task receiver dropped before completion");
                }
            })
            .map_err(|err| format!("failed to spawn URL thread: {err}"))?;
        Ok((Self { receiver: rx }, handle))
    }

    /// Spawns `f` and drops the join handle; spawn failures resolve to `Err`.
    ///
    /// Only compiled for OHOS production (`open_url_detached` uses it) and host
    /// tests; other desktop targets open URLs synchronously in `completed`.
    #[cfg(any(test, target_env = "ohos"))]
    pub(crate) fn spawn<F>(f: F) -> Self
    where
        F: FnOnce() -> Result<(), String> + Send + 'static,
    {
        match Self::spawn_with_handle(f) {
            Ok((task, _handle)) => task,
            Err(err) => Self::completed(Err(err)),
        }
    }
}

#[cfg(target_env = "ohos")]
pub use imp::reveal_in_dir;

#[cfg(target_env = "ohos")]
mod imp {
    use super::validate_reveal_path;
    use openharmony_ability_plugin_files::FilesExt;
    use openharmony_ability_plugin_url::UrlExt;

    fn app() -> anyhow::Result<openharmony_ability::OpenHarmonyApp> {
        crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))
    }

    /// Opens `url` through the URL bridge plugin.
    ///
    /// Callers MUST have validated `url` already.
    pub(super) async fn open_validated_url(url: String) -> anyhow::Result<()> {
        app()?
            .open_url(url)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Opens `path` (an absolute real directory path) in the file manager.
    pub async fn reveal_in_dir(path: impl Into<String>) -> anyhow::Result<()> {
        let path = path.into();
        validate_reveal_path(&path).map_err(anyhow::Error::msg)?;
        app()?
            .reveal_in_dir(path)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;

    /// UT for valid URL schemes.
    /// # Brief: http/https/mailto/custom scheme URLs with a host or path pass validation.
    #[test]
    fn ut_absolute_urls_pass_validation() {
        for url in [
            "https://example.com",
            "mailto:a@b",
            "myapp://open/path",
            "http+unix://x",
        ] {
            assert_eq!(validate_url(url), Ok(()), "{url}");
        }
    }

    /// UT for URLs missing a scheme.
    /// # Brief: empty strings, bare hosts and a scheme without payload are rejected.
    #[test]
    fn ut_url_without_scheme_is_rejected() {
        for url in ["", "example.com", "https:"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    /// UT for URLs containing whitespace.
    /// # Brief: embedded and leading whitespace are rejected.
    #[test]
    fn ut_url_with_whitespace_is_rejected() {
        for url in ["https://exa mple.com", " https://x"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    /// UT for empty reveal paths.
    /// # Brief: empty/blank paths are rejected while an absolute storage path passes.
    #[test]
    fn ut_empty_reveal_path_is_rejected() {
        assert!(validate_reveal_path("").is_err());
        assert!(validate_reveal_path("   ").is_err());
        assert_eq!(
            validate_reveal_path("/storage/Users/currentUser/Documents"),
            Ok(())
        );
    }

    /// UT for unsafe reveal path components.
    /// # Brief: relative paths, parent traversal, control characters and trailing newlines are rejected; dotted hidden names pass.
    #[test]
    fn ut_reveal_path_rejects_control_chars_relative_and_parent_components() {
        for path in [
            "relative/dir",
            "storage/dir",
            "/a/../b",
            "/..",
            "/storage/\0dir",
            "/storage/\u{1}dir",
            "/storage/dir\n",
        ] {
            assert!(validate_reveal_path(path).is_err(), "{path:?}");
        }
        assert_eq!(
            validate_reveal_path("/storage/Users/currentUser/Documents/..hidden"),
            Ok(())
        );
    }

    /// UT for detached URL opening validation.
    /// # Brief: invalid URLs are rejected synchronously before any dispatch.
    #[test]
    fn ut_open_url_detached_rejects_invalid_url_before_dispatch() {
        for url in [
            "",
            "example.com",
            "https:",
            "https://exa mple.com",
            " https://x",
        ] {
            assert!(open_url_detached(url).is_err(), "{url}");
        }
    }

    /// UT for `DetachedUrlTask::completed`.
    /// # Brief: completed tasks resolve to their stored result through both `wait` and polling.
    #[test]
    fn ut_detached_url_task_completed_ok_and_err() {
        let task = DetachedUrlTask::completed(Ok(()));
        assert_eq!(task.now_or_never(), Some(Ok(())));

        let task = DetachedUrlTask::completed(Err("boom".to_string()));
        assert_eq!(task.wait().now_or_never(), Some(Err("boom".to_string())));
    }

    /// UT for `DetachedUrlTask::spawn_with_handle` and `spawn`.
    /// # Brief: spawned tasks run on the named thread and report their result.
    #[test]
    fn ut_detached_url_task_spawn_reports_result() {
        let (name_tx, name_rx) = std::sync::mpsc::channel();
        let (task, handle) = DetachedUrlTask::spawn_with_handle(move || {
            let _ = name_tx.send(std::thread::current().name().map(str::to_string));
            Ok(())
        })
        .expect("spawn_with_handle should start a thread");
        handle.join().expect("spawned thread should join");
        assert_eq!(
            name_rx
                .recv()
                .expect("thread name should be sent")
                .as_deref(),
            Some("dioxus-open-url")
        );
        assert_eq!(task.now_or_never(), Some(Ok(())));

        let (task, handle) = DetachedUrlTask::spawn_with_handle(|| Err("boom".to_string()))
            .expect("spawn_with_handle should start a thread");
        handle.join().expect("spawned thread should join");
        assert_eq!(task.now_or_never(), Some(Err("boom".to_string())));

        let mut task = DetachedUrlTask::spawn(|| Ok(()));
        let result = loop {
            if let Some(result) = (&mut task).now_or_never() {
                break result;
            }
            std::thread::yield_now();
        };
        assert_eq!(result, Ok(()));
    }

    /// UT for a canceled detached URL task.
    /// # Brief: dropping the sender resolves the task to a cancellation error.
    #[test]
    fn ut_detached_url_task_canceled_is_err() {
        let (tx, rx) = futures_channel::oneshot::channel();
        drop(tx);
        let task = DetachedUrlTask { receiver: rx };
        let result = task
            .now_or_never()
            .expect("canceled task should resolve immediately");
        let err = result.expect_err("canceled task should be an error");
        assert!(err.contains("canceled"), "unexpected error: {err}");
    }

    /// Source assertion for `DetachedUrlTask::spawn` and `spawn_with_handle` gating.
    /// # Brief: production contains no `allow(dead_code)`; the spawn helpers are compiled only
    /// for OHOS production and host tests via `#[cfg(any(test, target_env = "ohos"))]`.
    #[test]
    fn ut_url_spawn_exact_cfg_source() {
        let production = include_str!("url.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("allow(dead_code)"), "production: {production}");
        assert!(!production.contains("#[allow("), "production: {production}");
        let spawn = production
            .find("pub(crate) fn spawn<F>(f: F) -> Self")
            .expect("spawn present");
        let spawn_header = &production[spawn.saturating_sub(300)..spawn];
        assert!(
            spawn_header.contains("#[cfg(any(test, target_env = \"ohos\"))]"),
            "spawn header: {spawn_header}"
        );
        let spawn_with_handle = production
            .find("pub(crate) fn spawn_with_handle<F>(f: F)")
            .expect("spawn_with_handle present");
        let handle_header = &production[spawn_with_handle.saturating_sub(400)..spawn_with_handle];
        assert!(
            handle_header.contains("#[cfg(any(test, target_env = \"ohos\"))]"),
            "spawn_with_handle header: {handle_header}"
        );
        let ohos_branch = production
            .find("#[cfg(target_env = \"ohos\")]\n    {\n        Ok(DetachedUrlTask::spawn(")
            .expect("OHOS production call to spawn present");
        assert!(ohos_branch > 0);
    }
}
