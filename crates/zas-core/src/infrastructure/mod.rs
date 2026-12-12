//! Adapters that need nothing but the standard library, so that they are tested on
//! Linux too. Those that need Windows live in the `zas` crate.

mod commands;
mod files;
mod folders;
mod process;

pub use commands::load_commands;
pub use files::StdFiles;
pub use folders::{expand_env, find_git_folders};
pub use process::StdExecutor;
