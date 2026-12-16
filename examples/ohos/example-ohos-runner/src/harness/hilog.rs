//! Device log markers. On OHOS results go to hilog (tag `DioxusRunner`) so a
//! host script can follow a run without pulling the report file; elsewhere
//! they go to stdout for local development.

#[cfg(target_env = "ohos")]
fn hilog() -> &'static ohos_hilog_binding::Hilog {
    use ohos_hilog_binding::{Hilog, LogOptions};
    use std::sync::OnceLock;

    static HILOG: OnceLock<Hilog> = OnceLock::new();
    HILOG.get_or_init(|| {
        let hilog = Hilog::new();
        hilog.with_options(LogOptions {
            domain: 0x0000,
            tag: "DioxusRunner",
        });
        hilog
    })
}

pub fn info(message: &str) {
    #[cfg(target_env = "ohos")]
    {
        // The binding passes the message as the printf format string.
        hilog().info(message.replace('%', "%%"));
    }
    #[cfg(not(target_env = "ohos"))]
    println!("[runner] {message}");
}

pub fn warn(message: &str) {
    #[cfg(target_env = "ohos")]
    {
        hilog().warn(message.replace('%', "%%"));
    }
    #[cfg(not(target_env = "ohos"))]
    println!("[runner:warn] {message}");
}

pub fn error(message: &str) {
    #[cfg(target_env = "ohos")]
    {
        hilog().error(message.replace('%', "%%"));
    }
    #[cfg(not(target_env = "ohos"))]
    println!("[runner:error] {message}");
}

#[cfg(test)]
mod tests {
    /// Host builds print instead of calling hilog; this only guards against a
    /// panic on either path (on OHOS these run in ohos-autotest).
    #[test]
    fn log_levels_do_not_panic() {
        super::info("info 100% literal");
        super::warn("warn 100% literal");
        super::error("error 100% literal");
    }
}
