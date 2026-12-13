//#![no_std]

extern crate alloc;

pub use edline;
pub use edline::serkey as serkey;
pub use edline::keycode as keycode;

mod args;
pub use args::Args;

pub mod command;
pub use command::{Command, Commands};

mod context;
pub use context::Context;

mod shell;
pub use shell::Shell;

mod arg_parser;
pub use arg_parser::{ArgParser, ArgSpecBuilder, ArgSpec};
