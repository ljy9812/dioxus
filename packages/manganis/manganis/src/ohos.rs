//! OpenHarmony FFI runtime support for `#[manganis::ffi]` generated code.
//!
//! The desktop OpenHarmony runtime installs an asynchronous invoker through
//! [`set_invoker`]. Generated methods call [`invoke_plugin_method`] and must
//! `.await` the returned future. Callers must not synchronously wait for the
//! returned future on the N-API main thread, because the bridge callback is
//! delivered through that same main thread and waiting there would deadlock.

use manganis_core::OhosPluginMetadata;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

/// Type-erased asynchronous invoker used by generated ArkTS FFI methods.
///
/// The invoker receives the plugin name, method name, and a JSON-encoded string
/// array of arguments, and returns a future producing the string result.
pub type FfiInvoker = dyn Fn(
        &str,
        &str,
        &str,
    ) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>>
    + Send
    + Sync;

static INVOKER: RwLock<Option<Arc<FfiInvoker>>> = RwLock::new(None);

fn not_available_error() -> String {
    "manganis OHOS FFI invoker is not available; call `install_ohos_ffi_invoker` from the desktop runtime".to_string()
}

/// Install or replace the global OHOS FFI invoker.
///
/// The slot is refreshable so that rebuilding the OpenHarmony ability installs
/// a fresh invoker bound to the new ability handle.
pub fn set_invoker(invoker: Arc<FfiInvoker>) {
    *INVOKER.write().unwrap_or_else(|err| err.into_inner()) = Some(invoker);
}

/// Remove the global OHOS FFI invoker.
pub fn clear_invoker() {
    *INVOKER.write().unwrap_or_else(|err| err.into_inner()) = None;
}

/// Returns whether an OHOS FFI invoker is currently installed.
pub fn is_available() -> bool {
    INVOKER
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .is_some()
}

/// Synchronously checks that an OHOS FFI invoker is installed.
pub fn ensure_available() -> Result<(), String> {
    if is_available() {
        Ok(())
    } else {
        Err(not_available_error())
    }
}

/// Invoke an ArkTS plugin method asynchronously.
///
/// The returned future must be awaited. It never blocks the calling thread
/// internally. If no invoker is installed the future resolves to an error
/// containing `not available`.
pub async fn invoke_plugin_method(
    plugin: &str,
    method: &str,
    args: &[String],
) -> Result<String, String> {
    let invoker = INVOKER
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    let Some(invoker) = invoker else {
        return Err(not_available_error());
    };
    let args_json = json_string_array(args);
    invoker(plugin, method, &args_json).await
}

/// Escape a string for embedding in a JSON string literal.
///
/// Quotes, backslashes, newlines, tabs, carriage returns, backspace, form feed,
/// and other control characters below `0x20` are escaped. Non-ASCII characters
/// are preserved verbatim.
pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u");
                out.push_str(&format!("{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Serialize arguments as a JSON array of strings.
pub fn json_string_array(args: &[String]) -> String {
    let mut out = String::from("[");
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_escape(arg));
        out.push('"');
    }
    out.push(']');
    out
}

/// Link-section metadata serialization for generated OHOS FFI plugins.
pub mod metadata {
    use manganis_core::OhosPluginMetadata;

    /// Fixed-size buffer matching the CLI 4096-byte metadata format.
    pub type OhosPluginMetadataBuffer = crate::macro_helpers::const_serialize::ConstVec<u8, 4096>;

    /// Serialize OHOS plugin metadata into a padded 4096-byte buffer.
    pub const fn serialize_ohos_plugin_metadata(
        meta: &OhosPluginMetadata,
    ) -> OhosPluginMetadataBuffer {
        crate::macro_helpers::serialize_symbol_data(&manganis_core::SymbolData::OhosPlugin(*meta))
    }
}

#[cfg(test)]
mod tests;
