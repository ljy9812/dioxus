//! OpenHarmony FFI runtime support for `#[manganis::ffi]` generated code.
//!
//! The desktop OpenHarmony runtime installs an asynchronous invoker through
//! [`set_invoker`]. Generated methods call [`invoke_plugin_method`] and must
//! `.await` the returned future. Callers must not synchronously wait for the
//! returned future on the N-API main thread, because the bridge callback is
//! delivered through that same main thread and waiting there would deadlock.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

pub use manganis_core::OhosPluginMetadata;

/// Type-erased asynchronous invoker used by generated ArkTS FFI methods.
///
/// The invoker receives the plugin name, method name, and a JSON-encoded string
/// array of arguments, and returns a future producing the string result.
pub type FfiInvoker = dyn Fn(&str, &str, &str) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>>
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

/// Encode a value as a single string for the OpenHarmony FFI wire protocol.
pub trait OhosFfiEncode {
    /// Encode `self` as the wire string passed to an ArkTS plugin method.
    fn encode_ohos_ffi(&self) -> String;
}

/// Encode the inner value of an `Option` for the OpenHarmony FFI wire protocol.
pub trait OhosFfiOptionEncode {
    /// Encode the inner value of `Some(..)` as a wire string.
    fn encode_ohos_ffi_option(&self) -> String;
}

/// Decode a value from a single string returned by an ArkTS plugin method.
pub trait OhosFfiDecode: Sized {
    /// Decode a value from `raw`.
    fn decode_ohos_ffi(raw: &str) -> Result<Self, String>;
}

/// Decode the inner value of an `Option` from an OpenHarmony FFI wire string.
pub trait OhosFfiOptionDecode: Sized {
    /// Decode the inner value of `Some(..)` from `raw`.
    fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String>;
}

macro_rules! impl_ohos_ffi_integer {
    ($($ty:ty),* $(,)?) => {
        $(
            impl OhosFfiEncode for $ty {
                fn encode_ohos_ffi(&self) -> String {
                    self.to_string()
                }
            }

            impl OhosFfiOptionEncode for $ty {
                fn encode_ohos_ffi_option(&self) -> String {
                    self.to_string()
                }
            }

            impl OhosFfiDecode for $ty {
                fn decode_ohos_ffi(raw: &str) -> Result<Self, String> {
                    raw.parse::<$ty>()
                        .map_err(|err| format!("invalid {}: {err}", stringify!($ty)))
                }
            }

            impl OhosFfiOptionDecode for $ty {
                fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String> {
                    Self::decode_ohos_ffi(raw)
                }
            }
        )*
    };
}

impl_ohos_ffi_integer!(i8, i16, i32, i64, u8, u16, u32, u64);

macro_rules! impl_ohos_ffi_float {
    ($($ty:ty),* $(,)?) => {
        $(
            impl OhosFfiEncode for $ty {
                fn encode_ohos_ffi(&self) -> String {
                    if self.is_nan() {
                        "NaN".to_string()
                    } else if self.is_infinite() {
                        if self.is_sign_positive() {
                            "inf".to_string()
                        } else {
                            "-inf".to_string()
                        }
                    } else {
                        self.to_string()
                    }
                }
            }

            impl OhosFfiOptionEncode for $ty {
                fn encode_ohos_ffi_option(&self) -> String {
                    self.encode_ohos_ffi()
                }
            }

            impl OhosFfiDecode for $ty {
                fn decode_ohos_ffi(raw: &str) -> Result<Self, String> {
                    match raw {
                        "NaN" => Ok(<$ty>::NAN),
                        "inf" => Ok(<$ty>::INFINITY),
                        "-inf" => Ok(<$ty>::NEG_INFINITY),
                        _ => raw
                            .parse::<$ty>()
                            .map_err(|err| format!("invalid {}: {err}", stringify!($ty))),
                    }
                }
            }

            impl OhosFfiOptionDecode for $ty {
                fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String> {
                    Self::decode_ohos_ffi(raw)
                }
            }
        )*
    };
}

impl_ohos_ffi_float!(f32, f64);

impl OhosFfiEncode for bool {
    fn encode_ohos_ffi(&self) -> String {
        if *self { "true" } else { "false" }.to_string()
    }
}

impl OhosFfiOptionEncode for bool {
    fn encode_ohos_ffi_option(&self) -> String {
        self.encode_ohos_ffi()
    }
}

impl OhosFfiDecode for bool {
    fn decode_ohos_ffi(raw: &str) -> Result<Self, String> {
        match raw {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("invalid bool: {raw}")),
        }
    }
}

impl OhosFfiOptionDecode for bool {
    fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String> {
        Self::decode_ohos_ffi(raw)
    }
}

impl OhosFfiEncode for String {
    fn encode_ohos_ffi(&self) -> String {
        self.clone()
    }
}

impl OhosFfiOptionEncode for String {
    fn encode_ohos_ffi_option(&self) -> String {
        format!("\"{}\"", json_escape(self))
    }
}

impl OhosFfiDecode for String {
    fn decode_ohos_ffi(raw: &str) -> Result<Self, String> {
        Ok(raw.to_string())
    }
}

impl OhosFfiOptionDecode for String {
    fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String> {
        let Some(inner) = raw
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        else {
            return Err(format!(
                "invalid JSON string: missing surrounding quotes: {raw}"
            ));
        };
        json_unescape(inner).map_err(|err| format!("invalid JSON string: {err}"))
    }
}

impl OhosFfiEncode for str {
    fn encode_ohos_ffi(&self) -> String {
        self.to_string()
    }
}

impl<T: OhosFfiOptionEncode> OhosFfiEncode for Option<T> {
    fn encode_ohos_ffi(&self) -> String {
        match self {
            None => "null".to_string(),
            Some(value) => value.encode_ohos_ffi_option(),
        }
    }
}

impl<T: OhosFfiOptionDecode> OhosFfiDecode for Option<T> {
    fn decode_ohos_ffi(raw: &str) -> Result<Self, String> {
        if raw == "null" {
            Ok(None)
        } else {
            T::decode_ohos_ffi_option(raw).map(Some)
        }
    }
}

impl OhosFfiDecode for () {
    fn decode_ohos_ffi(_raw: &str) -> Result<(), String> {
        Ok(())
    }
}

fn parse_hex4<I: Iterator<Item = char>>(chars: &mut I) -> Result<u32, String> {
    let mut value = 0u32;
    for _ in 0..4 {
        let Some(c) = chars.next() else {
            return Err("incomplete unicode escape".to_string());
        };
        let Some(digit) = c.to_digit(16) else {
            return Err(format!("invalid unicode escape digit: {c}"));
        };
        value = value * 16 + digit;
    }
    Ok(value)
}

/// Unescape the body of a JSON string (without the surrounding quotes).
///
/// Handles `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t` and `\uXXXX`,
/// including surrogate pairs. Invalid escapes, lone surrogates, unescaped
/// quotes and trailing backslashes return `Err`.
pub fn json_unescape(input: &str) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Err("unescaped quote in JSON string".to_string()),
            '\\' => {
                let Some(escape) = chars.next() else {
                    return Err("trailing backslash in JSON string".to_string());
                };
                match escape {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{08}'),
                    'f' => out.push('\u{0c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let code = parse_hex4(&mut chars)?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            let Some('\\') = chars.next() else {
                                return Err("lone high surrogate in JSON string".to_string());
                            };
                            let Some('u') = chars.next() else {
                                return Err("lone high surrogate in JSON string".to_string());
                            };
                            let low = parse_hex4(&mut chars)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low surrogate in JSON string".to_string());
                            }
                            let scalar = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                            let Some(ch) = char::from_u32(scalar) else {
                                return Err("invalid unicode scalar".to_string());
                            };
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err("lone low surrogate in JSON string".to_string());
                        } else {
                            let Some(ch) = char::from_u32(code) else {
                                return Err("invalid unicode scalar".to_string());
                            };
                            out.push(ch);
                        }
                    }
                    other => return Err(format!("unknown escape sequence: \\{other}")),
                }
            }
            c => out.push(c),
        }
    }
    Ok(out)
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
