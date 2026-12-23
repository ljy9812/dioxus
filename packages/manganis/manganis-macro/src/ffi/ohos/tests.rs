use super::ohos::parse_arkts_and_generate;
use proc_macro2::TokenStream;
use quote::quote;

fn generated(tokens: TokenStream) -> String {
    match parse_arkts_and_generate(tokens) {
        Ok(output) => output.to_string(),
        Err(err) => panic!("unexpected macro error: {err}"),
    }
}

fn error_text(tokens: TokenStream) -> String {
    match parse_arkts_and_generate(tokens) {
        Ok(output) => panic!("expected error, got: {output}"),
        Err(err) => err.to_string(),
    }
}

fn closing_brace_after(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    let mut seen_open = false;
    for (offset, byte) in bytes[start..].iter().enumerate() {
        match byte {
            b'{' => {
                depth += 1;
                seen_open = true;
            }
            b'}' => {
                depth -= 1;
                if seen_open && depth == 0 {
                    return start + offset;
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced braces in generated tokens");
}

#[test]
fn ohos_ffi_macro_only_ohos_cfg() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
            pub fn ping() -> String;
        }
    });
    assert_eq!(output.matches("cfg (target_env = \"ohos\")").count(), 2);
    assert!(!output.contains("target_os = \"android\""));
    assert!(!output.contains("jni"));
    assert!(!output.contains("objc2"));
}

#[test]
fn ohos_ffi_macro_no_host_code_tokens() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let mod_start = output
        .find("mod __ffi_ohos_")
        .expect("expected __ffi_ohos_ module");
    let before_mod = &output[..mod_start];
    assert!(!before_mod.contains("invoke_plugin_method"));
    assert!(!before_mod.contains("ensure_available"));
    assert!(output.contains("invoke_plugin_method"));
    assert!(output.contains("ensure_available"));
    assert!(!output.contains("block_on"));
}

#[test]
fn ohos_ffi_rejects_non_arkts_abi() {
    let err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "Rust" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    assert!(err.contains("'ArkTS'"), "unexpected error: {err}");
}

#[test]
fn ohos_ffi_generates_async_methods() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
            pub fn ping() -> String;
        }
    });
    assert!(output.contains("pub struct Echo"));
    assert!(output.contains("ensure_available"));
    assert!(output
        .contains("pub async fn echo (& self , message : & str) -> Result < String , String >"));
    assert!(output.contains("invoke_plugin_method (\"echo\" , \"echo\" , & args) . await"));
    assert!(output.contains("pub async fn ping () -> Result < String , String >"));
    assert!(output.contains("invoke_plugin_method (\"echo\" , \"ping\" , & args) . await"));

    let impl_start = output.find("impl Echo {").expect("expected impl Echo");
    let impl_end = closing_brace_after(&output, impl_start);
    let ping_start = output
        .find("pub async fn ping ()")
        .expect("expected top-level ping");
    assert!(ping_start > impl_end, "ping must not be inside impl Echo");
}

#[test]
fn ohos_ffi_generates_unit_return_method() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn reset(this: &Echo);
        }
    });
    assert!(output.contains("pub async fn reset (& self) -> Result < () , String >"));
    assert!(
        output.contains("invoke_plugin_method (\"echo\" , \"reset\" , & args) . await ? ; Ok (())")
    );
}

#[test]
fn ohos_ffi_generates_metadata_link_section() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let expected_meta = "const __OHOS_PLUGIN_METADATA : manganis :: ohos :: OhosPluginMetadata = manganis :: ohos :: OhosPluginMetadata :: new (\"echo\" , concat ! (env ! (\"CARGO_MANIFEST_DIR\") , \"/\" , \"/src/ohos\"))";
    assert!(
        output.contains(expected_meta),
        "missing metadata const in output: {output}"
    );
    assert!(output.contains("serialize_ohos_plugin_metadata"));
    assert!(output.contains("__LINK_SECTION"));
    let marker = "__ASSETS__";
    let start = output.find(marker).expect("expected __ASSETS__ symbol");
    let hash: String = output[start + marker.len()..].chars().take(16).collect();
    assert_eq!(hash.len(), 16, "expected 16-char hash, got {hash:?}");
    assert!(
        hash.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "unexpected hash: {hash}"
    );
}

/// UT for scalar and `Option` argument generation.
/// # Brief: primitive, string and option arguments generate async FFI methods with encode calls.
#[test]
fn ut_ohos_ffi_supports_scalar_and_option_args() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(
                this: &Echo,
                flag: bool,
                count: i32,
                total: u64,
                ratio: f64,
                text: String,
                label: &str,
                maybe_num: Option<i32>,
                maybe_text: Option<String>,
            ) -> String;
        }
    });
    assert!(
        output.contains(
            "pub async fn echo (& self , flag : bool , count : i32 , total : u64 , ratio : f64 , text : String , label : & str , maybe_num : Option < i32 > , maybe_text : Option < String >) -> Result < String , String >"
        ),
        "unexpected output: {output}"
    );
    assert!(output.contains("manganis :: ohos :: OhosFfiEncode :: encode_ohos_ffi (& flag)"));
    assert!(output.contains("manganis :: ohos :: OhosFfiEncode :: encode_ohos_ffi (& maybe_text)"));
    assert!(output.contains("manganis :: ohos :: OhosFfiEncode :: encode_ohos_ffi (label)"));
}

/// UT for scalar, `Option` and `Result` return generation.
/// # Brief: supported return types map to `Result<T, String>` and decode the raw reply.
#[test]
fn ut_ohos_ffi_supports_scalar_option_and_result_returns() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn count() -> i32;
            pub fn ratio() -> f64;
            pub fn flag() -> bool;
            pub fn maybe() -> Option<String>;
            pub fn maybe_count() -> Option<u32>;
            pub fn fallible() -> Result<i32, String>;
            pub fn fallible_maybe() -> Result<Option<String>, String>;
        }
    });
    assert!(output.contains("pub async fn count () -> Result < i32 , String >"));
    assert!(output.contains("pub async fn ratio () -> Result < f64 , String >"));
    assert!(output.contains("pub async fn flag () -> Result < bool , String >"));
    assert!(output.contains("pub async fn maybe () -> Result < Option < String > , String >"));
    assert!(output.contains("pub async fn maybe_count () -> Result < Option < u32 > , String >"));
    assert!(output.contains("pub async fn fallible () -> Result < i32 , String >"));
    assert!(
        output.contains("pub async fn fallible_maybe () -> Result < Option < String > , String >")
    );
    assert!(output
        .contains("let raw = invoke_plugin_method (\"echo\" , \"fallible\" , & args) . await ? ;"));
    assert!(output.contains("manganis :: ohos :: OhosFfiDecode :: decode_ohos_ffi (& raw)"));
}

/// UT for invalid type, receiver and plugin name diagnostics.
/// # Brief: unsupported arguments, returns, receivers and names produce descriptive errors.
#[test]
fn ut_ohos_ffi_rejects_invalid_types_and_names() {
    let vec_arg_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, value: Vec<u8>) -> String;
        }
    });
    assert!(
        vec_arg_err.contains("Unsupported ArkTS argument type: Vec"),
        "unexpected error: {vec_arg_err}"
    );

    let option_str_ref_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, value: Option<&str>) -> String;
        }
    });
    assert!(
        option_str_ref_err.contains("Unsupported ArkTS argument type: Option < & str >"),
        "unexpected error: {option_str_ref_err}"
    );

    let str_ref_ret_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo) -> &str;
        }
    });
    assert!(
        str_ref_ret_err.contains("Unsupported ArkTS return type: & str"),
        "unexpected error: {str_ref_ret_err}"
    );

    let bad_result_err_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo) -> Result<i32, i64>;
        }
    });
    assert!(
        bad_result_err_err.contains("Unsupported ArkTS return type: Result < i32 , i64 >"),
        "unexpected error: {bad_result_err_err}"
    );

    let receiver_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Unknown) -> String;
        }
    });
    assert!(
        receiver_err.contains("Unknown receiver type: Unknown"),
        "unexpected error: {receiver_err}"
    );

    let bad_underscore = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type _Echo;
        }
    });
    assert!(
        bad_underscore.contains("Invalid ArkTS plugin name"),
        "unexpected error: {bad_underscore}"
    );

    let bad_unicode = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Café;
        }
    });
    assert!(
        bad_unicode.contains("Invalid ArkTS plugin name"),
        "unexpected error: {bad_unicode}"
    );
}

/// UT for nested and unsupported type diagnostics.
/// # Brief: nested `Option`/`Result` types are rejected with descriptive errors.
#[test]
fn ut_ohos_ffi_rejects_nested_and_unsupported_types() {
    let nested_option_arg_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, value: Option<Option<i32>>) -> String;
        }
    });
    assert!(
        nested_option_arg_err.contains("Unsupported ArkTS argument type"),
        "unexpected error: {nested_option_arg_err}"
    );

    let nested_option_ret_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo) -> Option<Option<i32>>;
        }
    });
    assert!(
        nested_option_ret_err.contains("Unsupported ArkTS return type"),
        "unexpected error: {nested_option_ret_err}"
    );

    let nested_result_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo) -> Result<Result<i32, String>, String>;
        }
    });
    assert!(
        nested_result_err.contains("Unsupported ArkTS return type"),
        "unexpected error: {nested_result_err}"
    );
}

#[test]
fn ohos_ffi_module_name_is_unique_per_plugin() {
    let echo = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let ping = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Ping;
            pub fn ping() -> String;
        }
    });
    let other_path = generated(quote! {
        #[manganis::ffi("/src/other")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let echo_again = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let module_name = |output: &str| -> String {
        let start = output
            .find("mod __ffi_ohos_")
            .expect("expected __ffi_ohos_ module");
        output[start + 4..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    let echo_mod = module_name(&echo);
    let ping_mod = module_name(&ping);
    let other_path_mod = module_name(&other_path);
    assert!(echo_mod.starts_with("__ffi_ohos_"));
    assert_eq!(echo_mod, module_name(&echo_again));
    assert_ne!(echo_mod, ping_mod);
    assert_ne!(echo_mod, other_path_mod);
    assert_ne!(ping_mod, other_path_mod);
}

#[test]
fn ut_ffi_module_ident_uses_same_hash_as_metadata() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let mod_start = output
        .find("mod __ffi_ohos_")
        .expect("expected __ffi_ohos_ module");
    let module_name: String = output[mod_start + 4..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let module_hash = module_name
        .strip_prefix("__ffi_ohos_")
        .expect("module prefix");
    let marker = "__ASSETS__";
    let start = output.find(marker).expect("expected __ASSETS__ symbol");
    let metadata_hash: String = output[start + marker.len()..].chars().take(16).collect();
    assert_eq!(module_hash, metadata_hash);
}

/// UT for the `#[manganis::ffi]` macro documentation guard.
/// # Brief: the ArkTS docs in `lib.rs` describe the supported types and non-OHOS behavior.
#[test]
fn ohos_ffi_doc_matches_arkts_implementation() {
    let source = include_str!("../../lib.rs");
    let production = source
        .split("#[cfg(test)]")
        .next()
        .expect("production segment");
    for needle in [
        "Arguments accept scalar types",
        "Result<Ok, String>",
        "on other targets no items are generated",
        "unit structs with `new() -> Result<Self, String>`",
    ] {
        assert!(
            production.contains(needle),
            "missing documented phrase: {needle}"
        );
    }
    for stale in [
        "Arguments accept `String` and `&str`",
        "on other targets it is a no-op",
        "`Option<T>` where T is supported",
    ] {
        assert!(
            !production.contains(stale),
            "stale documented phrase present: {stale}"
        );
    }
}

/// UT for every ArkTS type listed in the macro documentation.
/// # Brief: all 16 documented argument types and 12 documented return types generate async wrappers.
#[test]
fn ohos_ffi_documented_types_generate() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn all_args(
                this: &Echo,
                a_bool: bool,
                a_i8: i8,
                a_i16: i16,
                a_i32: i32,
                a_i64: i64,
                a_u8: u8,
                a_u16: u16,
                a_u32: u32,
                a_u64: u64,
                a_f32: f32,
                a_f64: f64,
                a_string: String,
                a_str: &str,
                a_opt_bool: Option<bool>,
                a_opt_i32: Option<i32>,
                a_opt_string: Option<String>,
            ) -> String;
            pub fn ret_unit() -> ();
            pub fn ret_bool() -> bool;
            pub fn ret_i32() -> i32;
            pub fn ret_u64() -> u64;
            pub fn ret_f64() -> f64;
            pub fn ret_string() -> String;
            pub fn ret_opt_i32() -> Option<i32>;
            pub fn ret_opt_string() -> Option<String>;
            pub fn ret_res_i32() -> Result<i32, String>;
            pub fn ret_res_unit() -> Result<(), String>;
            pub fn ret_res_opt_string() -> Result<Option<String>, String>;
            pub fn ret_res_string() -> Result<String, String>;
        }
    });
    assert!(output.contains("pub async fn all_args"));
    assert!(output.contains("Result < String , String >"));
    assert!(output.contains("manganis :: ohos :: OhosFfiEncode :: encode_ohos_ffi"));
    assert!(output.contains("manganis :: ohos :: OhosFfiDecode :: decode_ohos_ffi"));
    for expected in [
        "pub async fn ret_unit () -> Result < () , String >",
        "pub async fn ret_bool () -> Result < bool , String >",
        "pub async fn ret_i32 () -> Result < i32 , String >",
        "pub async fn ret_u64 () -> Result < u64 , String >",
        "pub async fn ret_f64 () -> Result < f64 , String >",
        "pub async fn ret_string () -> Result < String , String >",
        "pub async fn ret_opt_i32 () -> Result < Option < i32 > , String >",
        "pub async fn ret_opt_string () -> Result < Option < String > , String >",
        "pub async fn ret_res_i32 () -> Result < i32 , String >",
        "pub async fn ret_res_unit () -> Result < () , String >",
        "pub async fn ret_res_opt_string () -> Result < Option < String > , String >",
        "pub async fn ret_res_string () -> Result < String , String >",
    ] {
        assert!(output.contains(expected), "missing signature: {expected}");
    }
}

/// UT for every ArkTS type rejected by the macro documentation.
/// # Brief: unsupported arguments, returns, receivers and plugin names produce the documented errors.
#[test]
fn ohos_ffi_documented_rejections() {
    for (tokens, expected) in [
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo, value: Option<&str>) -> String;
                }
            },
            "Unsupported ArkTS argument type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo, value: Option<Option<i32>>) -> String;
                }
            },
            "Unsupported ArkTS argument type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo, other: &Echo) -> String;
                }
            },
            "Unsupported ArkTS argument type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo) -> &str;
                }
            },
            "Unsupported ArkTS return type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo) -> Result<i32, i64>;
                }
            },
            "Unsupported ArkTS return type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo) -> Result<i32, &str>;
                }
            },
            "Unsupported ArkTS return type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Echo) -> Result<Result<i32, String>, String>;
                }
            },
            "Unsupported ArkTS return type",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type Echo;
                    pub fn echo(this: &Unknown) -> String;
                }
            },
            "Unknown receiver type: Unknown",
        ),
        (
            quote! {
                #[manganis::ffi("/src/ohos")]
                extern "ArkTS" {
                    pub type _Foo;
                }
            },
            "Invalid ArkTS plugin name: _foo",
        ),
    ] {
        let err = error_text(tokens);
        assert!(err.contains(expected), "expected {expected:?}, got: {err}");
    }
}

/// UT for non-OHOS targets of the ArkTS macro.
/// # Brief: generated items are only the two OHOS-gated module and re-export items.
#[test]
fn ohos_ffi_non_ohos_generates_no_items() {
    let output = generated(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
        }
    });
    let trimmed = output.trim_start();
    assert!(
        trimmed.starts_with("# [cfg (target_env = \"ohos\")] mod __ffi_ohos_"),
        "unexpected leading tokens: {output}"
    );
    assert_eq!(output.matches("cfg (target_env = \"ohos\")").count(), 2);
    let mod_start = output
        .find("mod __ffi_ohos_")
        .expect("expected __ffi_ohos_ module");
    let before_mod = &output[..mod_start];
    assert!(!before_mod.contains("pub struct"));
    assert!(!before_mod.contains("pub async fn"));
    assert!(!before_mod.contains("invoke_plugin_method"));
    assert!(!before_mod.contains("ensure_available"));
    let pub_use = output
        .find("pub use __ffi_ohos_")
        .expect("expected pub use re-export");
    assert!(output[..pub_use].ends_with("# [cfg (target_env = \"ohos\")] "));
}

/// UT for fixed FNV-1a plugin hash vectors.
/// # Brief: documented (source_path, plugin_name) pairs map to the fixed 16-char hex values.
#[test]
fn ohos_plugin_hash_fixed_vectors() {
    use super::ohos::plugin_hash_for;
    for (source_path, plugin_name, expected) in [
        ("/src/ohos", "echo", "c1605a6cf503c1d6"),
        ("/src/ohos", "ping", "ee71791e52853d33"),
        ("/src/other", "echo", "b195014620ff34ea"),
        ("/src/ohos", "plugin", "b7a3d5495994c272"),
    ] {
        assert_eq!(
            plugin_hash_for(source_path, plugin_name),
            expected,
            "unexpected hash for ({source_path:?}, {plugin_name:?})"
        );
    }
}

/// UT for length-prefix encoding in the plugin hash.
/// # Brief: concatenation-ambiguous field pairs hash differently and the empty pair is fixed.
#[test]
fn ohos_plugin_hash_length_prefix_unambiguous() {
    use super::ohos::plugin_hash_for;
    let ab_c = plugin_hash_for("/src/ab", "c");
    let a_bc = plugin_hash_for("/src/a", "bc");
    assert_eq!(ab_c, "3d513fca1f6e5267");
    assert_eq!(a_bc, "82ce0542f26600ef");
    assert_ne!(ab_c, a_bc);
    assert_eq!(plugin_hash_for("", ""), "88201fb960ff6465");
}

/// UT for the plugin hash documentation and implementation guard.
/// # Brief: `ffi/ohos.rs` no longer uses DefaultHasher and documents the deterministic FNV-1a hash.
#[test]
fn ohos_plugin_hash_doc_and_no_default_hasher() {
    // `ohos.rs` uses `#[cfg(test)]` on conditional imports/test helpers instead of a trailing
    // `mod tests`, so `split("#[cfg(test)]").next()` would stop at the imports and drop the
    // production hash implementation. Stop at the test-only helper block instead.
    let source = include_str!("../ohos.rs").replace("\r\n", "\n");
    let production = source
        .split("#[cfg(test)]\nstruct ArktsInput")
        .next()
        .expect("production segment");
    assert!(
        !production.contains("DefaultHasher"),
        "DefaultHasher still present"
    );
    assert!(
        !production.contains("std::hash::Hash"),
        "std::hash::Hash still present"
    );
    for needle in ["FNV-1a", "deterministic", "not cryptographic"] {
        assert!(production.contains(needle), "missing doc phrase: {needle}");
    }
}

/// UT for hash sharing across platform module prefixes.
/// # Brief: OHOS, Android and Darwin module identifiers share the same hash suffix.
#[test]
fn ohos_plugin_hash_shared_across_platform_prefixes() {
    use super::ohos::module_ident;
    use super::{FfiAttribute, FfiBridgeParser};

    let attr: FfiAttribute = syn::parse_quote!("/src/ohos");
    let item: syn::ItemForeignMod = syn::parse_quote! {
        extern "ArkTS" {
            pub type Echo;
        }
    };
    let parser = FfiBridgeParser::parse_with_attr(attr, item).expect("parse ArkTS bridge");
    let ohos = module_ident("__ffi_ohos", &parser, "echo").to_string();
    let android = module_ident("__ffi_android", &parser, "echo").to_string();
    let darwin = module_ident("__ffi_darwin", &parser, "echo").to_string();
    let ohos_hash = ohos.strip_prefix("__ffi_ohos_").expect("ohos prefix");
    assert_eq!(
        ohos_hash,
        android
            .strip_prefix("__ffi_android_")
            .expect("android prefix")
    );
    assert_eq!(
        ohos_hash,
        darwin.strip_prefix("__ffi_darwin_").expect("darwin prefix")
    );
    assert_eq!(ohos_hash, "c1605a6cf503c1d6");
}

#[test]
fn arkts_abi_dispatches_to_ohos_generator() {
    use super::{FfiAttribute, FfiBridgeParser, ForeignAbi};

    let attr: FfiAttribute = syn::parse_quote!("/src/ohos");
    let item: syn::ItemForeignMod = syn::parse_quote! {
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, message: &str) -> String;
            pub fn ping() -> String;
        }
    };
    let parser = FfiBridgeParser::parse_with_attr(attr, item).expect("parse ArkTS bridge");
    assert_eq!(parser.abi, ForeignAbi::ArkTs);
    let output = parser.generate().to_string();
    assert!(output.contains("__ffi_ohos"), "unexpected output: {output}");
    assert!(output.contains("invoke_plugin_method"));
    assert!(!output.contains("block_on"));
}

/// UT source guard for the deterministic FNV-1a plugin hash implementation.
/// # Brief: `ffi/ohos.rs` production defines the FNV-1a offset/prime constants and
/// never uses `DefaultHasher`.
#[test]
fn ut_plugin_hash_source_guard() {
    let source = include_str!("../ohos.rs").replace("\r\n", "\n");
    let production = source
        .split("#[cfg(test)]\nstruct ArktsInput")
        .next()
        .expect("production segment");
    for needle in [
        "FNV1A_OFFSET_BASIS",
        "0xcbf29ce484222325",
        "FNV1A_PRIME",
        "0x100000001b3",
    ] {
        assert!(
            production.contains(needle),
            "missing FNV-1a constant: {needle}"
        );
    }
    assert!(
        !production.contains("DefaultHasher"),
        "DefaultHasher still present"
    );
}

/// UT source guard for the generated-module hygiene comments.
/// # Brief: `ffi/ohos.rs` production documents why the generated module allows
/// unused imports/dead code/non-snake-case and why the manifest path may contain a doubled slash.
#[test]
fn ut_generated_allow_and_path_doc() {
    let source = include_str!("../ohos.rs").replace("\r\n", "\n");
    let production = source
        .split("#[cfg(test)]\nstruct ArktsInput")
        .next()
        .expect("production segment");
    assert!(production.contains("allow(unused_imports, dead_code, non_snake_case)"));
    assert!(production.contains("Hygiene"), "missing hygiene rationale");
    assert!(production.contains("CARGO_MANIFEST_DIR"));
    assert!(
        production.contains("doubled slash"),
        "missing doubled-slash rationale"
    );
}
