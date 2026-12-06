#![no_std]

extern crate alloc;

use edline::{Terminal, Event, Output};
use embedded_keycode as keycode;

mod command;
pub use command::{Command, Commands};

mod env;
pub use env::Env;

/// Runs the shell, taking ownership of its command list.
pub async fn task<const N: usize, T: Output>(terminal: Terminal<'_, T>,
    mut key_reader: impl keycode::ReadKey, commands: Commands<N, T>)
{
    let mut sbuf_line: heapless::String<128> = heapless::String::new();
    let mut env = Env::new(terminal, commands);
    env.terminal().begin().await;
    env.terminal().set_prompt("> ");
    let mut index_command = usize::MAX;
    loop {
        let key = env.terminal().read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key { break; }
            match env.terminal().process_key(key).await {
                Event::Entered => {
                    env.terminal().read_result_str(&mut sbuf_line).ok();
                    env.execute_command(&sbuf_line).await;
                }
                Event::ReqCompletionFirst => {
                    index_command = usize::MAX;
                    env.terminal().read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = env.commands().find_next(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::ReqCompletionPrev => {
                    env.terminal().read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = env.commands().find_prev(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }   
                Event::ReqCompletionNext => {
                    env.terminal().read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = env.commands().find_next(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            env.terminal().fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::None => {}
            }
        }
    }
}
