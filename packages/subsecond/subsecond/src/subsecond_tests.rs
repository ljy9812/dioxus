use super::*;
#[cfg(target_env = "ohos")]
use std::ffi::c_void;

#[test]
fn subsecond_anchor_symbol_and_offset() {
    assert_eq!(anchor_symbol_for(true), b"__dioxus_subsecond_anchor");
    assert_eq!(anchor_symbol_for(false), b"main");
}

#[cfg(target_env = "ohos")]
#[test]
fn subsecond_anchor_offset_valid() {
    assert_eq!(anchor_offset(0x2000, 0x1000), Ok(0x1000));
    assert_eq!(anchor_offset(0x1000, 0x1000), Ok(0));
}

#[test]
fn subsecond_aslr_reference_selection() {
    assert_eq!(
        aslr_reference_with(
            true,
            || 0x2000,
            || panic!("main must not be queried on OHOS"),
        ),
        0x2000
    );
    assert_eq!(
        aslr_reference_with(
            false,
            || panic!("anchor must not be queried on non-OHOS"),
            || 0x1000,
        ),
        0x1000
    );
}

#[cfg(target_env = "ohos")]
#[test]
fn subsecond_anchor_offset_invalid() {
    let err = anchor_offset(0x1000, 0x2000).unwrap_err();
    assert_eq!(
        err,
        PatchError::InvalidAnchor {
            runtime: 0x1000,
            link_time: 0x2000,
        }
    );
    assert_eq!(
        err.to_string(),
        "Invalid patch anchor address: runtime 0x1000 < link-time 0x2000"
    );

    let zero_link_time = anchor_offset(0x1000, 0).unwrap_err();
    assert!(
        zero_link_time.to_string().contains("< link-time 0x0"),
        "unexpected error: {zero_link_time}"
    );
}

#[cfg(target_env = "ohos")]
#[test]
fn subsecond_resolve_anchor_lookup_errors() {
    let missing = resolve_anchor_with(b"__dioxus_subsecond_anchor", || {
        Err("missing symbol".to_string())
    })
    .unwrap_err();
    assert_eq!(
        missing,
        PatchError::AnchorLookup {
            symbol: "__dioxus_subsecond_anchor".to_string(),
            reason: "missing symbol".to_string(),
        }
    );
    assert_eq!(
        missing.to_string(),
        "Failed to resolve anchor symbol '__dioxus_subsecond_anchor': missing symbol"
    );

    let no_pointer = resolve_anchor_with(b"__dioxus_subsecond_anchor", || {
        Err("symbol handle has no raw pointer".to_string())
    })
    .unwrap_err();
    assert_eq!(
        no_pointer,
        PatchError::AnchorLookup {
            symbol: "__dioxus_subsecond_anchor".to_string(),
            reason: "symbol handle has no raw pointer".to_string(),
        }
    );

    let pointer = 0x2000usize as *const c_void;
    let resolved = resolve_anchor_with(b"__dioxus_subsecond_anchor", || Ok(pointer))
        .expect("lookup should succeed");
    assert_eq!(resolved, pointer);
}

/// UT for `anchor_offset` rejecting zero and regressed anchors.
/// # Brief: zero link-time and runtime < link-time map to InvalidAnchor; valid offsets succeed.
#[cfg(target_env = "ohos")]
#[test]
fn ut_anchor_offset_rejects_zero_and_regressed_anchor() {
    assert!(matches!(
        anchor_offset(0, 0),
        Err(PatchError::InvalidAnchor {
            runtime: 0,
            link_time: 0
        })
    ));
    assert!(matches!(
        anchor_offset(1, 2),
        Err(PatchError::InvalidAnchor {
            runtime: 1,
            link_time: 2
        })
    ));
    assert_eq!(anchor_offset(10, 4), Ok(6));
}

/// UT for `resolve_anchor_with` mapping lookup failures to AnchorLookup.
/// # Brief: lookup error reason and symbol are preserved in the PatchError.
#[cfg(target_env = "ohos")]
#[test]
fn ut_resolve_anchor_with_maps_lookup_error() {
    let err = resolve_anchor_with(b"main", || Err("missing".to_string())).unwrap_err();
    assert_eq!(
        err,
        PatchError::AnchorLookup {
            symbol: "main".to_string(),
            reason: "missing".to_string(),
        }
    );
}

/// UT source guard for the OHOS anchor symbol wiring and upstream non-OHOS path.
/// # Brief: production exports `OHOS_ANCHOR_SYMBOL`/`__dioxus_subsecond_anchor`, OHOS uses
/// `runtime_anchor_address`, and non-OHOS restores the upstream `MAIN_PTR` lookup.
#[test]
fn ut_ohos_anchor_guard() {
    let source = include_str!("lib.rs").replace("\r\n", "\n");
    let production = source
        .split("#[cfg(test)]")
        .next()
        .expect("production segment");
    assert!(production.contains("OHOS_ANCHOR_SYMBOL"));
    assert!(production.contains("__dioxus_subsecond_anchor"));
    let start = production
        .find("pub fn aslr_reference()")
        .expect("aslr_reference present");
    let rest = &production[start..];
    let end = rest.find("\n}").expect("aslr_reference ends");
    let body = &rest[..end];
    assert!(
        body.contains("runtime_anchor_address"),
        "OHOS aslr_reference must use the anchor: {body}"
    );
    assert!(
        body.contains("MAIN_PTR"),
        "non-OHOS aslr_reference must restore upstream MAIN_PTR: {body}"
    );
    assert!(
        body.contains("libc::dlsym"),
        "non-OHOS aslr_reference must restore upstream dlsym: {body}"
    );
    for needle in [
        "#[cfg(target_env = \"ohos\")]\n    #[error(\"Failed to resolve anchor symbol",
        "#[cfg(target_env = \"ohos\")]\n    #[error(\"Invalid patch anchor address",
    ] {
        assert!(
            production.contains(needle),
            "OHOS-only PatchError variant gate missing: {needle}"
        );
    }
}

/// UT source guard for the OHOS hot-patch platform-limit documentation.
/// # Brief: production docs record the triple gate (aarch64) and the pending device verification.
#[test]
fn ut_ohos_hot_patch_limit_doc() {
    let source = include_str!("lib.rs").replace("\r\n", "\n");
    let production = source
        .split("#[cfg(test)]")
        .next()
        .expect("production segment");
    let docs: String = production
        .lines()
        .filter(|line| line.trim_start().starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        docs.contains("hot-patch"),
        "docs:
{docs}"
    );
    assert!(
        docs.contains("aarch64"),
        "docs:
{docs}"
    );
    assert!(
        docs.contains("待真机验证") || docs.contains("pending device"),
        "docs:
{docs}"
    );
}

#[test]
fn subsecond_host_aslr_reference_resolves() {
    let reference = aslr_reference();
    assert_eq!(reference, aslr_reference());
}
