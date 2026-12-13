//! Adapters that need nothing but the standard library, so that they are tested on
//! Linux too. Those that need Windows live in the `zas` crate.

mod commands;
mod files;
mod folders;
mod process;
mod rates;
mod snippets;

pub use commands::load_commands;
pub use files::StdFiles;
pub use folders::{expand_env, find_git_folders};
pub use process::StdExecutor;
pub use rates::{is_fresh as rates_are_fresh, RateCache};
pub use snippets::{
    ensure_snippets_file, load_snippets, parse_snippets, SnippetSet, EXAMPLE as SNIPPETS_EXAMPLE,
};
