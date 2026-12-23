//! ArkTS (`extern "ArkTS"`) code generation for the `#[manganis::ffi]` macro.

use super::{FfiBridgeParser, ForeignFunctionDecl, ForeignType, ForeignTypeDecl};
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use std::collections::HashSet;

#[cfg(test)]
use super::FfiAttribute;
#[cfg(test)]
use syn::parse::{Parse, ParseStream};
#[cfg(test)]
use syn::spanned::Spanned;
#[cfg(test)]
use syn::{ItemForeignMod, Meta};

fn is_valid_plugin_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn plugin_name_for(types: &[ForeignTypeDecl]) -> syn::Result<String> {
    let Some(first) = types.first() else {
        return Ok("plugin".to_string());
    };
    let lower = first.name.to_string().to_lowercase();
    if !is_valid_plugin_name(&lower) {
        return Err(syn::Error::new(
            first.name.span(),
            format!("Invalid ArkTS plugin name: {lower}"),
        ));
    }
    Ok(lower)
}

fn is_scalar(ty: &ForeignType) -> bool {
    matches!(
        ty,
        ForeignType::Bool
            | ForeignType::I8
            | ForeignType::I16
            | ForeignType::I32
            | ForeignType::I64
            | ForeignType::U8
            | ForeignType::U16
            | ForeignType::U32
            | ForeignType::U64
            | ForeignType::F32
            | ForeignType::F64
    )
}

fn is_option_inner(ty: &ForeignType) -> bool {
    is_scalar(ty) || matches!(ty, ForeignType::String)
}

fn is_supported_argument(ty: &ForeignType) -> bool {
    is_scalar(ty)
        || matches!(ty, ForeignType::String | ForeignType::StrRef)
        || matches!(ty, ForeignType::Option(inner) if is_option_inner(inner))
}

fn is_supported_return_value(ty: &ForeignType) -> bool {
    matches!(ty, ForeignType::Unit | ForeignType::String)
        || is_scalar(ty)
        || matches!(ty, ForeignType::Option(inner) if is_option_inner(inner))
}

fn is_supported_return(ty: &ForeignType) -> bool {
    match ty {
        ForeignType::Result(ok, err) => {
            matches!(err.as_ref(), ForeignType::String) && is_supported_return_value(ok)
        }
        other => is_supported_return_value(other),
    }
}

fn validate_function(
    func: &ForeignFunctionDecl,
    declared_types: &HashSet<String>,
) -> syn::Result<()> {
    if let Some(receiver) = &func.receiver {
        let receiver_name = receiver.to_string();
        if !declared_types.contains(&receiver_name) {
            return Err(syn::Error::new(
                receiver.span(),
                format!("Unknown receiver type: {receiver_name}"),
            ));
        }
    }
    for arg in &func.args {
        if !is_supported_argument(&arg.ty) {
            return Err(syn::Error::new(
                arg.name.span(),
                format!("Unsupported ArkTS argument type: {}", arg.ty.to_rust_type()),
            ));
        }
    }
    if !is_supported_return(&func.return_type) {
        return Err(syn::Error::new(
            func.name.span(),
            format!(
                "Unsupported ArkTS return type: {}",
                func.return_type.to_rust_type()
            ),
        ));
    }
    Ok(())
}

fn argument_type_tokens(ty: &ForeignType) -> TokenStream2 {
    ty.to_rust_type()
}

fn return_type_tokens(ty: &ForeignType) -> TokenStream2 {
    match ty {
        ForeignType::Unit => quote! { () },
        ForeignType::Result(ok, _) => ok.to_rust_type(),
        other => other.to_rust_type(),
    }
}

fn generate_function(
    plugin_name: &str,
    func: &ForeignFunctionDecl,
    is_method: bool,
) -> TokenStream2 {
    let name = &func.name;
    let plugin_lit = syn::LitStr::new(plugin_name, Span::call_site());
    let method_lit = syn::LitStr::new(&name.to_string(), Span::call_site());

    let mut params = Vec::new();
    if is_method {
        params.push(quote! { &self });
    }
    for arg in &func.args {
        let arg_name = &arg.name;
        let arg_ty = argument_type_tokens(&arg.ty);
        params.push(quote! { #arg_name: #arg_ty });
    }

    let arg_exprs = func.args.iter().map(|arg| {
        let arg_name = &arg.name;
        if matches!(arg.ty, ForeignType::StrRef) {
            quote! { manganis::ohos::OhosFfiEncode::encode_ohos_ffi(#arg_name) }
        } else {
            quote! { manganis::ohos::OhosFfiEncode::encode_ohos_ffi(&#arg_name) }
        }
    });
    let args_init = quote! {
        let args: Vec<String> = vec![#(#arg_exprs),*];
    };

    let ret_ty = return_type_tokens(&func.return_type);
    let body = match &func.return_type {
        ForeignType::Unit => quote! {
            invoke_plugin_method(#plugin_lit, #method_lit, &args).await?;
            Ok(())
        },
        _ => quote! {
            let raw = invoke_plugin_method(#plugin_lit, #method_lit, &args).await?;
            manganis::ohos::OhosFfiDecode::decode_ohos_ffi(&raw)
        },
    };

    quote! {
        pub async fn #name(#(#params),*) -> Result<#ret_ty, String> {
            #args_init
            #body
        }
    }
}

fn generate_metadata(parser: &FfiBridgeParser, plugin_name: &str) -> TokenStream2 {
    let source_path_lit = syn::LitStr::new(&parser.source_path, Span::call_site());
    let plugin_name_lit = syn::LitStr::new(plugin_name, Span::call_site());

    let plugin_hash = plugin_hash(parser, plugin_name);

    let link_section = crate::linker::generate_link_section_inner(
        quote! { __OHOS_PLUGIN_METADATA },
        &plugin_hash,
        "__ASSETS__",
        quote! { manganis::ohos::metadata::serialize_ohos_plugin_metadata },
        quote! { manganis::macro_helpers::copy_bytes },
        quote! { manganis::ohos::metadata::OhosPluginMetadataBuffer },
    );

    // `source_path` keeps its leading `/`, so the concatenation below can contain
    // a doubled slash (for example `/project//src`). The path is informational
    // metadata only and both POSIX and Windows tolerate the doubled separator, so
    // the simple `concat!` is kept instead of normalizing at compile time.
    quote! {
        const __OHOS_PLUGIN_METADATA: manganis::ohos::OhosPluginMetadata =
            manganis::ohos::OhosPluginMetadata::new(
                #plugin_name_lit,
                concat!(env!("CARGO_MANIFEST_DIR"), "/", #source_path_lit)
            );

        #link_section
    }
}

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        // Wrapping is the FNV-1a specification for the 64-bit multiply step.
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

/// Deterministic 64-bit FNV-1a hash for a plugin declaration.
///
/// The hash covers length-prefixed `source_path` and `plugin_name` fields (each encoded as an
/// 8-byte little-endian length followed by its UTF-8 bytes). This deterministic hash is stable
/// across Rust releases and hosts, is not cryptographic, and collisions surface as duplicate
/// module or symbol compile errors.
pub(crate) fn plugin_hash_for(source_path: &str, plugin_name: &str) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    for field in [source_path, plugin_name] {
        let len = u64::try_from(field.len()).unwrap_or(u64::MAX);
        hash = fnv1a_update(hash, &len.to_le_bytes());
        hash = fnv1a_update(hash, field.as_bytes());
    }
    format!("{hash:016x}")
}

/// Deterministic 16-char lowercase hex hash for a plugin declaration.
pub(crate) fn plugin_hash(parser: &FfiBridgeParser, plugin_name: &str) -> String {
    plugin_hash_for(&parser.source_path, plugin_name)
}

/// Builds a module identifier unique to this plugin declaration and source path.
pub(crate) fn module_ident(
    prefix: &str,
    parser: &FfiBridgeParser,
    plugin_name: &str,
) -> syn::Ident {
    let hash = plugin_hash(parser, plugin_name);
    syn::Ident::new(&format!("{prefix}_{hash}"), Span::call_site())
}

/// Validate an ArkTS parser result and generate the OHOS-gated code.
pub(crate) fn generate_ohos(parser: &FfiBridgeParser) -> syn::Result<TokenStream2> {
    let plugin_name = plugin_name_for(&parser.types)?;
    let declared_types: HashSet<String> =
        parser.types.iter().map(|ty| ty.name.to_string()).collect();
    for func in &parser.functions {
        validate_function(func, &declared_types)?;
    }

    let mut methods: Vec<Vec<TokenStream2>> = vec![Vec::new(); parser.types.len()];
    let mut top_level = Vec::new();
    for func in &parser.functions {
        if let Some(receiver) = &func.receiver {
            if let Some(index) = parser.types.iter().position(|ty| ty.name == *receiver) {
                methods[index].push(generate_function(&plugin_name, func, true));
            }
        } else {
            top_level.push(generate_function(&plugin_name, func, false));
        }
    }

    let mut type_items = Vec::new();
    for (index, ty) in parser.types.iter().enumerate() {
        let name = &ty.name;
        let type_methods = &methods[index];
        type_items.push(quote! {
            pub struct #name;

            impl #name {
                pub fn new() -> Result<Self, String> {
                    manganis::ohos::ensure_available()?;
                    Ok(Self)
                }

                #(#type_methods)*
            }
        });
    }

    let metadata = generate_metadata(parser, &plugin_name);
    // Hygiene: the generated module carries a fixed allow list because it imports
    // `invoke_plugin_method` even when no function is emitted, generates metadata
    // items for every declared type, and mirrors ArkTS camelCase identifiers.
    let module_body = quote! {
        #![allow(unused_imports, dead_code, non_snake_case)]
        use manganis::ohos::invoke_plugin_method;

        #(#type_items)*

        #(#top_level)*

        #metadata
    };

    let module = module_ident("__ffi_ohos", parser, &plugin_name);
    Ok(quote! {
        #[cfg(target_env = "ohos")]
        mod #module {
            #module_body
        }

        #[cfg(target_env = "ohos")]
        pub use #module::*;
    })
}

#[cfg(test)]
struct ArktsInput {
    attr: FfiAttribute,
    item: ItemForeignMod,
}

#[cfg(test)]
impl Parse for ArktsInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(syn::Attribute::parse_outer)?;
        let ffi_attr = attrs
            .into_iter()
            .rev()
            .find(|attr| {
                attr.path()
                    .segments
                    .last()
                    .map(|segment| segment.ident == "ffi")
                    .unwrap_or(false)
            })
            .ok_or_else(|| {
                syn::Error::new(
                    Span::call_site(),
                    "missing #[manganis::ffi(\"...\")] attribute",
                )
            })?;
        let Meta::List(list) = ffi_attr.meta else {
            return Err(syn::Error::new(
                ffi_attr.span(),
                "expected #[manganis::ffi(\"...\")]",
            ));
        };
        let attr = syn::parse2::<FfiAttribute>(list.tokens)?;
        let item: ItemForeignMod = input.parse()?;
        Ok(Self { attr, item })
    }
}

/// Internal helper used by tests to parse a full attribute + ArkTS block and generate code.
#[cfg(test)]
pub(crate) fn parse_arkts_and_generate(tokens: TokenStream2) -> syn::Result<TokenStream2> {
    let input = syn::parse2::<ArktsInput>(tokens)?;
    let parser = FfiBridgeParser::parse_with_attr(input.attr, input.item)?;
    if parser.abi != super::ForeignAbi::ArkTs {
        return Err(syn::Error::new(Span::call_site(), "Expected 'ArkTS' ABI"));
    }
    generate_ohos(&parser)
}
