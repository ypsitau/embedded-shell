use core::fmt::Write;
use edline::{Terminal, Event, Output};
use embedded_keycode as keycode;
use heapless::String;

mod command;
pub use command::{Command, Commands};

pub async fn task<const N: usize>(mut terminal: Terminal<'_, impl Output>,
    mut key_reader: impl keycode::ReadKey, commands: &mut Commands<N>)
{
    let mut sbuf_result: heapless::String<128> = heapless::String::new();
    let mut sbuf_completion: heapless::String<128> = heapless::String::new();
    let mut sbuf = String::<128>::new();
    terminal.begin().await;
    let mut index_command = 0;
    loop {
        let key = terminal.read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key { break; }
            match terminal.process_key(key).await {
                Event::Entered => {
                    terminal.read_result_str(&mut sbuf_result).ok();
                    sbuf.clear();
                    write!(sbuf, "Result: {}\r\n", sbuf_result).ok();
                    terminal.print(&sbuf).await;
                }
                Event::ReqCompletionFirst => {
                    index_command = 0;
                    terminal.read_completion_hint_str(&mut sbuf_result).ok();
                    if let Some(command) = commands.find_next(&sbuf_result, &mut index_command) {
                        sbuf_completion.clear();
                        write!(sbuf_completion, "{}", command.name).ok();
                        terminal.fulfill_completion(&sbuf_completion).await;
                    }
                }
                Event::ReqCompletionPrev => {
                    terminal.read_completion_hint_str(&mut sbuf_result).ok();
                    if let Some(command) = commands.find_prev(&sbuf_result, &mut index_command) {
                        sbuf_completion.clear();
                        write!(sbuf_completion, "{}", command.name).ok();
                        terminal.fulfill_completion(&sbuf_completion).await;
                    }
                }
                Event::ReqCompletionNext => {
                    terminal.read_completion_hint_str(&mut sbuf_result).ok();
                    if let Some(command) = commands.find_next(&sbuf_result, &mut index_command) {
                        sbuf_completion.clear();
                        write!(sbuf_completion, "{}", command.name).ok();
                        terminal.fulfill_completion(&sbuf_completion).await;
                    }
                }
                Event::None => {}
            }
        }
    }
}
