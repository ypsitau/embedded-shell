use crate::{Args, Context};
use crate::{Commands, keycode, serkey};
use edline::Output;

/// Owns the context and the line buffer used for completion and execution.
pub struct Shell<'a, T: Output> {
    context: Context<'a, T>,
    sbuf_line: alloc::string::String,
}

impl<'a, T: Output> Shell<'a, T> {
    pub fn new(terminal: edline::Terminal<'a, T>, commands: Commands<T>) -> Self {
        Self {
            context: Context::new(terminal, commands),
            sbuf_line: alloc::string::String::with_capacity(128),
        }
    }

    pub async fn task(&mut self, mut key_reader: impl keycode::ReadKey) {
        self.context.terminal().begin().await;
        self.context.terminal().set_prompt("> ");
        let mut index_command = usize::MAX;
        loop {
            let key = self.context.terminal().read_key(&mut key_reader).await;
            if let Ok(key) = key {
                if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key {
                    break;
                }
                match self.context.terminal().process_key(key).await {
                    edline::Event::Entered => {
                        self.execute_command().await;
                    }
                    edline::Event::ReqCompletionFirst => {
                        self.req_completion_first(&mut index_command).await;
                    }
                    edline::Event::ReqCompletionPrev => {
                        self.req_completion_prev(&mut index_command).await;
                    }
                    edline::Event::ReqCompletionNext => {
                        self.req_completion_next(&mut index_command).await;
                    }
                    edline::Event::None => {}
                }
            }
        }
    }

    /// Returns the last entered line or completion hint read by the shell.
    pub fn line(&self) -> &str {
        &self.sbuf_line
    }

    pub fn line_mut(&mut self) -> &mut alloc::string::String {
        &mut self.sbuf_line
    }

    pub fn args(&self) -> Args<'_> {
        Args::new(&self.sbuf_line)
    }

    pub(crate) fn read_result_line(&mut self) {
        self.context.terminal().read_result_str_alloc(&mut self.sbuf_line);
    }

    pub(crate) fn read_completion_hint(&mut self) {
        self.context.terminal().read_completion_hint_str_alloc(&mut self.sbuf_line);
    }

    pub async fn req_completion_first(&mut self, index_command: &mut usize) {
        *index_command = usize::MAX;
        self.req_completion_next(index_command).await;
    }

    pub async fn req_completion_next(&mut self, index_command: &mut usize) {
        self.read_completion_hint();
        if let Some(command) = self.context.commands().find_next(&self.sbuf_line, index_command) {
            if let Ok(completion) =
                core::str::from_utf8(&command.name.as_bytes()[self.sbuf_line.len()..]) {
                self.context.terminal().fulfill_completion(completion).await;
            }
        }
    }

    pub async fn req_completion_prev(&mut self, index_command: &mut usize) {
        self.read_completion_hint();
        if let Some(command) = self.context.commands().find_prev(&self.sbuf_line, index_command) {
            if let Ok(completion) =
                core::str::from_utf8(&command.name.as_bytes()[self.sbuf_line.len()..]) {
                self.context.terminal().fulfill_completion(completion).await;
            }
        }
    }

    pub(crate) async fn execute_command(&mut self) {
        self.read_result_line();
        let mut args = Args::new(&self.sbuf_line);
        let command_name = args.next().unwrap_or("");
        if let Some(command) = self.context.commands().get_by_name(command_name) {
            command.executor().borrow_mut().call(&mut self.context, Args::new(&self.sbuf_line)).await;
        } else {
            let terminal = self.context.terminal();
            terminal.print("Command not found: ").await;
            terminal.print(command_name).await;
            terminal.print("\n").await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Shell;
    use alloc::{rc::Rc, vec};
    use core::{cell::Cell, future::Future, task::{Context, Poll, Waker}};

    #[test]
    fn completion_and_command_use_long_utf8_line_and_pass_arguments() {
        const NAME: &str = concat!(
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
            "\u{732b}\u{1f63a}"
        );
        let mut line_buf = [0; 1024];
        let mut history_buf = [0; 2048];
        let mut output_buf = vec![0; 65536];
        let terminal = edline::with_console(
            edline::tag::CharAttrMonoColorDeco,
            &mut line_buf,
            &mut history_buf,
            &mut output_buf[..],
            edline::ConsoleConfig::default(),
        );
        let executions = Rc::new(Cell::new(0));
        let observed = Rc::clone(&executions);
        let mut commands = crate::Commands::new();
        commands.add(NAME, "", async move |context, mut args| {
            assert_eq!(context.commands().get_by_name(NAME).unwrap().name, NAME);
            assert_eq!(args.next(), Some(NAME));
            context.print("executed\n").await;
            assert_eq!(args.next(), Some("\"hello world\""));
            assert_eq!(args.next(), Some("\u{732b}"));
            assert_eq!(args.next(), None);
            observed.set(observed.get() + 1);
        });
        let mut shell = Shell::new(terminal, commands);
        let future = async {
            shell.context.terminal().begin().await;
            let hint = NAME.strip_suffix('\u{1f63a}').unwrap();
            assert!(hint.len() > 128);
            for character in hint.chars() {
                shell.context.terminal().process_key(edline::serkey::Key::CookedChar(character)).await;
            }
            assert!(matches!(
                shell.context.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::I)).await,
                edline::Event::ReqCompletionFirst
            ));
            shell.line_mut().push_str("stale");
            let mut index = usize::MAX;
            shell.req_completion_first(&mut index).await;
            assert_eq!(shell.line(), hint);
            for character in " \"hello world\" \u{732b}".chars() {
                shell.context.terminal().process_key(edline::serkey::Key::CookedChar(character)).await;
            }
            assert!(matches!(
                shell.context.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::J)).await,
                edline::Event::Entered
            ));
            shell.execute_command().await;
            assert_eq!(shell.line(), alloc::format!("{NAME} \"hello world\" \u{732b}"));
        };
        let mut future = core::pin::pin!(future);
        assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        assert_eq!(executions.get(), 1);
    }
}
