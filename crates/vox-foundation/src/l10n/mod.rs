//! Shared zero-new-edge localization module for `vox-cli`, `vox-compiler`, and `vox-lsp`.

pub mod catalog;
pub mod format;
pub mod resolve;

pub use catalog::{Namespace, lookup, lookup_from_map};
pub use format::{format_message, format_plural, t};
pub use resolve::{Locale, LocaleEnvContext, current_locale_from_env, resolve_locale};
