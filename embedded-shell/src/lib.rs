use core::fmt::Write;
use edline::{Terminal, Event, Output};
use embedded_keycode as keycode;
use heapless::String;

mod command;
pub use command::{Command, Commands};

pub async fn task<const N: usize>(mut terminal: Terminal<'_, impl Output>,
    mut key_reader: impl keycode::ReadKey, commands: &mut Commands<N>)
{
    let mut sbuf_line: heapless::String<128> = heapless::String::new();
    let mut sbuf_completion: heapless::String<128> = heapless::String::new();
    let mut sbuf = String::<128>::new();
    terminal.begin().await;
    terminal.set_prompt("> ");
    let mut index_command = usize::MAX;
    loop {
        let key = terminal.read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key { break; }
            match terminal.process_key(key).await {
                Event::Entered => {
                    terminal.read_result_str(&mut sbuf_line).ok();
                    sbuf.clear();
                    write!(sbuf, "Result: {}\r\n", sbuf_line).ok();
                    terminal.print(&sbuf).await;
                }
                Event::ReqCompletionFirst => {
                    index_command = usize::MAX;
                    terminal.read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = commands.find_next(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            terminal.fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::ReqCompletionPrev => {
                    terminal.read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = commands.find_prev(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            terminal.fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::ReqCompletionNext => {
                    terminal.read_completion_hint_str(&mut sbuf_line).ok();
                    if let Some(command) = commands.find_next(&sbuf_line, &mut index_command) {
                        if let Ok(completion) = core::str::from_utf8(&command.name.as_bytes()[sbuf_line.len()..]) {
                            terminal.fulfill_completion(&completion).await;
                        }
                    }
                }
                Event::None => {}
            }
        }
    }
}
