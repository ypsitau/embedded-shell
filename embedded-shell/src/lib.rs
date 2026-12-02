use core::fmt::Write;
use edline::{Terminal, Event, Output};
use embedded_keycode as keycode;
use heapless::{String, Vec};

pub struct Command {
    name: &'static str,
    description: &'static str,
    execute: fn(),
}

pub struct Commands<const N: usize> {
    commands: Vec<Command, N>,
}

impl<const N: usize> Commands<N> {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }
    pub fn add(&mut self, name: &'static str, description: &'static str, execute: fn())  {
        let command = Command { name, description, execute };
        self.commands.push(command);
    }
}

pub async fn task<const N: usize>(mut terminal: Terminal<'_, impl Output>,
    mut key_reader: impl keycode::ReadKey, commands: &mut Commands<N>)
{
    let mut sbuf_result: heapless::String<128> = heapless::String::new();
    let mut sbuf_completion: heapless::String<128> = heapless::String::new();
    let mut sbuf = String::<128>::new();
    let mut cnt_completition = 0;
    terminal.begin().await;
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
                    cnt_completition = 0;
                    sbuf_completion.clear();
                    write!(sbuf_completion, "{}", cnt_completition).ok();
                    terminal.fulfill_completion(&sbuf_completion).await;
                }
                Event::ReqCompletionPrev => {
                    cnt_completition -= 1;
                    sbuf_completion.clear();
                    write!(sbuf_completion, "{}", cnt_completition).ok();
                    terminal.fulfill_completion(&sbuf_completion).await;
                }
                Event::ReqCompletionNext => {
                    cnt_completition += 1;
                    sbuf_completion.clear();
                    write!(sbuf_completion, "{}", cnt_completition).ok();
                    terminal.fulfill_completion(&sbuf_completion).await;
                }
                Event::None => {}
            }
        }
    }
}
