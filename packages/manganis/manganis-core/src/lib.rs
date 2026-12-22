/// Applies the shared derives and `const_serialize` configuration used by
/// manganis asset option types.
macro_rules! asset_options_derives {
    (
        $(#[$meta:meta])*
        $vis:vis $kind:ident $name:ident $body:tt
    ) => {
        #[derive(
            Debug,
            Eq,
            PartialEq,
            PartialOrd,
            Clone,
            Copy,
            Hash,
            SerializeConst,
            const_serialize::SerializeConst,
            serde::Serialize,
            serde::Deserialize,
        )]
        #[const_serialize(crate = const_serialize_08)]
        $(#[$meta])*
        $vis $kind $name $body
    };
}

mod folder;
pub use folder::*;

mod images;
pub use images::*;

mod options;
pub use options::*;

mod css;
pub use css::*;

mod js;
pub use js::*;

mod asset;
pub use asset::*;

mod css_module;
pub use css_module::*;

mod css_module_parser;
pub use css_module_parser::*;

mod ffi;
pub use ffi::*;
