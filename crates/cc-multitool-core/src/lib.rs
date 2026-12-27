//! What cc-multitool can install, and how it puts it on a computer.
//!
//! - [`catalog`]: the preferences, skills, commands and profiles that are part of the program
//! - [`prefs`]: the same, together with what lies in `~/.claude/claude.d`
//! - [`claudemd`]: the links in CLAUDE.md, which say what is switched on
//! - [`settings`]: hooks and settings in `settings.json`
//! - [`system`]: what is installed now; [`install`]: how to get from there to what is wanted
//! - [`hooks`]: what the program does when Claude Code calls it

pub mod account;
pub mod backup;
pub mod catalog;
pub mod claudemd;
pub mod config;
pub mod details;
pub mod doctor;
pub mod files;
pub mod guess;
pub mod header;
pub mod hooks;
pub mod install;
pub mod items;
pub mod manifest;
pub mod paths;
pub mod plugins;
pub mod prefs;
pub mod profile;
pub mod prompts;
pub mod settings;
pub mod shell;
pub mod statusline;
pub mod system;
pub mod tools;
pub mod usage;

/// The version of this program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
