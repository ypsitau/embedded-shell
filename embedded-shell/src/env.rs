use crate::Args;
use edline::{Terminal, Output};



pub struct Env<'a, T: Output> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<T>,
    sbuf_line: alloc::string::String,
}

impl<'a, T: Output> Env<'a, T> {
    /// Creates an environment that owns the command list.
    pub fn new(terminal: Terminal<'a, T>, commands: crate::Commands<T>) -> Self {
        let mut sbuf_line = alloc::string::String::new();
        sbuf_line.reserve(128);
        Self {
            terminal,
            commands,
            sbuf_line,
        }
    }

    pub fn terminal(&mut self) -> &mut Terminal<'a, T> {
        &mut self.terminal
    }

    /// Returns the registered commands, including the currently executing command.
    pub fn commands(&self) -> &crate::Commands<T> {
        &self.commands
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

    pub fn args_and_terminal(&mut self) -> (Args<'_>, &mut Terminal<'a, T>) {
        (Args::new(&self.sbuf_line), &mut self.terminal)
    }

    pub fn commands_and_terminal(&mut self) -> (&crate::Commands<T>, &mut Terminal<'a, T>) {
        (&self.commands, &mut self.terminal)
    }

    pub(crate) fn read_result_line(&mut self) {
        self.terminal.read_result_str_alloc(&mut self.sbuf_line);
    }

    pub(crate) fn read_completion_hint(&mut self) {
        self.terminal.read_completion_hint_str_alloc(&mut self.sbuf_line);
    }

    pub async fn req_completion_first(&mut self, index_command: &mut usize) {
        *index_command = usize::MAX;
        self.req_completion_next(index_command).await;
    }

    pub async fn req_completion_next(&mut self, index_command: &mut usize) {
        self.read_completion_hint();
        if let Some(command) = self.commands().find_next(self.line(), index_command) {
            if let Ok(completion) =
                core::str::from_utf8(&command.name.as_bytes()[self.line().len()..]) {
                self.terminal().fulfill_completion(completion).await;
            }
        }
    }

    pub async fn req_completion_prev(&mut self, index_command: &mut usize) {
        self.read_completion_hint();
        if let Some(command) = self.commands().find_prev(self.line(), index_command) {
            if let Ok(completion) =
                core::str::from_utf8(&command.name.as_bytes()[self.line().len()..]) {
                self.terminal().fulfill_completion(completion).await;
            }
        }
    }

    pub(crate) async fn execute_command(&mut self) {
        self.read_result_line();
        let mut args = Args::new(&self.sbuf_line);
        let command_name = args.next().unwrap_or("");
        if let Some(command) = self.commands.get_by_name(command_name) {
            command.executor().borrow_mut().call(self).await;
        } else {
            self.terminal.print("Command not found: ").await;
            self.terminal.print(command_name).await;
            self.terminal.print("\n").await;
        }
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}

#[cfg(test)]
mod tests {
    use alloc::{rc::Rc, vec};
    use core::{cell::Cell, future::Future, task::{Context, Poll, Waker}};

    #[test]
    fn arguments_and_terminal_can_be_used_together() {
        let mut line_buf = [0; 128];
        let mut history_buf = [0; 256];
        let mut output_buf = [0; 4096];
        let terminal = edline::with_console(
            edline::tag::CharAttrMonoColorDeco,
            &mut line_buf,
            &mut history_buf,
            &mut output_buf[..],
            edline::ConsoleConfig::default(),
        );
        let mut env = super::Env::new(terminal, crate::Commands::new());
        env.line_mut().push_str("alpha beta");
        let future = async {
            let (mut args, terminal) = env.args_and_terminal();
            let first = args.next().unwrap();
            terminal.print(first).await;
            let second = args.next().unwrap();
            terminal.print(second).await;
            assert_eq!(args.next(), None);
        };
        let mut future = core::pin::pin!(future);
        assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
    }

    #[test]
    fn line_buffer_tracks_completion_and_entered_command() {
        let mut line_buf = [0; 128];
        let mut history_buf = [0; 256];
        let mut output_buf = [0; 4096];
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
        commands.add("alpha", "", async move |env| {
            assert_eq!(env.line(), "alpha");
            observed.set(observed.get() + 1);
        });
        let mut env = super::Env::new(terminal, commands);
        let future = async {
            env.terminal().begin().await;
            env.terminal().process_key(edline::serkey::Key::CookedChar('a')).await;
            env.terminal().process_key(edline::serkey::Key::CookedChar('l')).await;
            assert!(matches!(
                env.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::I)).await,
                edline::Event::ReqCompletionFirst
            ));
            env.read_completion_hint();
            assert_eq!(env.line(), "al");
            env.terminal().fulfill_completion("pha").await;
            assert!(matches!(
                env.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::J)).await,
                edline::Event::Entered
            ));
            env.read_result_line();
            assert_eq!(env.line(), "alpha");
            env.execute_command().await;
        };
        let mut future = core::pin::pin!(future);
        assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        assert_eq!(executions.get(), 1);
    }

    #[test]
    fn long_utf8_completion_and_command_use_heap_buffer() {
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
        commands.add(NAME, "", async move |env| {
            assert_eq!(env.line(), NAME);
            observed.set(observed.get() + 1);
        });
        let mut env = super::Env::new(terminal, commands);
        let future = async {
            env.terminal().begin().await;
            let hint = NAME.strip_suffix('\u{1f63a}').unwrap();
            assert!(hint.len() > 128);
            for character in hint.chars() {
                env.terminal().process_key(edline::serkey::Key::CookedChar(character)).await;
            }
            assert!(matches!(
                env.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::I)).await,
                edline::Event::ReqCompletionFirst
            ));
            env.line_mut().push_str("stale");
            env.read_completion_hint();
            assert_eq!(env.line(), hint);
            env.terminal().fulfill_completion("\u{1f63a}").await;
            assert!(matches!(
                env.terminal().process_key(edline::serkey::Key::CookedCtrl(edline::serkey::Ctrl::J)).await,
                edline::Event::Entered
            ));
            env.read_result_line();
            assert_eq!(env.line(), NAME);
            env.execute_command().await;
        };
        let mut future = core::pin::pin!(future);
        assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        assert_eq!(executions.get(), 1);
    }
}
