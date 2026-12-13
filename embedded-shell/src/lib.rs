#![no_std]

extern crate alloc;

pub use edline;
pub use edline::serkey as serkey;
pub use edline::keycode as keycode;

pub use const_args::{Args, ArgParser, ArgSpecBuilder, ArgSpec};

pub mod command;
pub use command::{Command, Commands};

mod context;
pub use context::Context;

mod shell;
pub use shell::Shell;
