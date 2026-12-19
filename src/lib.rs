//! pyWhat in Rust: identify anything, such as email addresses, IP addresses, API keys,
//! cryptocurrency wallets and CTF flags.
//!
//! The regexes are pyWhat's own `pywhat/Data/regex.json`, embedded at compile time, so the
//! Rust crate and the Python package find the same things.
//!
//! ```
//! use pywhat::Identifier;
//!
//! // Like `Identifier()` in Python: rarity 0.1 to 1, regexes with their boundaries
//! let identifier = Identifier::default();
//! let found = identifier.identify("thm{this_is_a_flag}");
//! assert_eq!(found[0].regex.name, "TryHackMe Flag Format");
//!
//! // What the whole text is (lemmeknow's `identify`)
//! let found = identifier.identify_whole("bee@skerritt.blog");
//! assert_eq!(found[0].regex.name, "Email Address");
//! ```

mod bitcoin;
mod charclass;
#[cfg(all(feature = "cli", not(target_arch = "wasm32")))]
pub mod cli;
pub mod data;
pub mod engine;
#[cfg(feature = "files")]
pub mod files;
pub mod filter;
mod gate;
pub mod identify;
pub mod json;
pub mod processors;
pub mod ranking;
pub mod unicode;
pub mod validators;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use bitcoin::is_bitcoin_address;
pub use data::{regexes, tags, RegexEntry, CHARSET_ONLY};
pub use engine::{EngineKind, MatchError};
#[cfg(feature = "files")]
pub use files::{
    Found, Identified, InputOptions, Progress, ProgressFn, SearchInputs, StopFn, Unreadable,
};
pub use filter::{split_tags, Filter, InvalidTag};
pub use identify::{compile_all, engine_of, Extension, Identifier, Match};
pub use processors::{default_processors, Processor};
pub use ranking::{Key, Top};
