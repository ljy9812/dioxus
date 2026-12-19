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
        .find("mod __ffi_ohos")
        .expect("expected __ffi_ohos module");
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

#[test]
fn ohos_ffi_rejects_invalid_types_and_names() {
    let arg_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo, value: i32) -> String;
        }
    });
    assert!(
        arg_err.contains("Unsupported ArkTS argument type"),
        "unexpected error: {arg_err}"
    );

    let ret_err = error_text(quote! {
        #[manganis::ffi("/src/ohos")]
        extern "ArkTS" {
            pub type Echo;
            pub fn echo(this: &Echo) -> bool;
        }
    });
    assert!(
        ret_err.contains("Unsupported ArkTS return type"),
        "unexpected error: {ret_err}"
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
