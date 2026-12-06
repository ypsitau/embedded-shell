#![no_std]

extern crate alloc;

use edline::{Terminal, Event, Output};
use embedded_keycode as keycode;

mod command;
pub use command::{Command, Commands};

mod env;
pub use env::Env;

/// Runs the shell, taking ownership of its command list.
///
/// `NBYTES_LINE` is the line buffer's capacity in bytes. It must accommodate any
/// line or completion hint produced by the terminal; edline may panic if it does not.
pub async fn task<T: Output, const NBYTES_LINE: usize>(terminal: Terminal<'_, T>,
    mut key_reader: impl keycode::ReadKey, commands: Commands<T, NBYTES_LINE>)
{
    let mut env = Env::<T, NBYTES_LINE>::new(terminal, commands);
    env.terminal().begin().await;
    env.terminal().set_prompt("> ");
    let mut index_command = usize::MAX;
    loop {
        let key = env.terminal().read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key { break; }
            match env.terminal().process_key(key).await {
                Event::Entered => {
                    env.read_result_line().ok();
                    env.execute_command().await;
                }
                Event::ReqCompletionFirst => {
                    index_command = usize::MAX;
                    env.read_completion_hint().ok();
                    if let Some(command) = env.commands().find_next(env.line(), &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[env.line().len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::ReqCompletionPrev => {
                    env.read_completion_hint().ok();
                    if let Some(command) = env.commands().find_prev(env.line(), &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[env.line().len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }   
                Event::ReqCompletionNext => {
                    env.read_completion_hint().ok();
                    if let Some(command) = env.commands().find_next(env.line(), &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[env.line().len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::None => {}
            }
        }
    }
}
