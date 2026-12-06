use edline::{Terminal, Output};

pub struct Env<'a, T: Output, const NBYTES_LINE: usize> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<T, NBYTES_LINE>,
    sbuf_line: heapless::String<NBYTES_LINE>,
}

impl<'a, T: Output, const NBYTES_LINE: usize> Env<'a, T, NBYTES_LINE> {
    /// Creates an environment that owns the command list.
    pub fn new(terminal: Terminal<'a, T>, commands: crate::Commands<T, NBYTES_LINE>) -> Self {
        Self { terminal, commands, sbuf_line: heapless::String::new() }
    }

    pub fn terminal(&mut self) -> &mut Terminal<'a, T> {
        &mut self.terminal
    }

    /// Returns the registered commands, including the currently executing command.
    pub fn commands(&self) -> &crate::Commands<T, NBYTES_LINE> {
        &self.commands
    }

    /// Returns the last entered line or completion hint read by the shell.
    pub fn line(&self) -> &str {
        &self.sbuf_line
    }

    pub fn line_mut(&mut self) -> &mut heapless::String<NBYTES_LINE> {
        &mut self.sbuf_line
    }

    pub(crate) fn read_result_line(&mut self) -> Result<(), heapless::CapacityError> {
        self.terminal.read_result_str(&mut self.sbuf_line)
    }

    pub(crate) fn read_completion_hint(&mut self) -> Result<(), heapless::CapacityError> {
        self.terminal.read_completion_hint_str(&mut self.sbuf_line)
    }

    pub(crate) async fn execute_command(&mut self) {
        // Keep the callable separate from the borrowed command list during execution.
        if let Some(execute) = self.commands.get_by_name(&self.sbuf_line).map(|command| command.executor()) {
            execute.borrow_mut().call(self).await;
        }
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use core::{cell::Cell, future::Future, task::{Context, Poll, Waker}};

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
        let mut commands = crate::Commands::<_, 8>::new();
        commands.add("alpha", "", async move |env| {
            assert_eq!(env.line(), "alpha");
            observed.set(observed.get() + 1);
        });
        let mut env = super::Env::new(terminal, commands);
        assert_eq!(env.line_mut().capacity(), 8);
        assert!(env.line_mut().push_str("123456789").is_err());
        env.line_mut().clear();
        let future = async {
            env.terminal().begin().await;
            env.terminal().process_key(serkey::Key::CookedChar('a')).await;
            env.terminal().process_key(serkey::Key::CookedChar('l')).await;
            assert!(matches!(
                env.terminal().process_key(serkey::Key::CookedCtrl(serkey::Ctrl::I)).await,
                edline::Event::ReqCompletionFirst
            ));
            env.read_completion_hint().unwrap();
            assert_eq!(env.line(), "al");
            env.terminal().fulfill_completion("pha").await;
            assert!(matches!(
                env.terminal().process_key(serkey::Key::CookedCtrl(serkey::Ctrl::J)).await,
                edline::Event::Entered
            ));
            env.read_result_line().unwrap();
            assert_eq!(env.line(), "alpha");
            env.execute_command().await;
        };
        let mut future = core::pin::pin!(future);
        assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        assert_eq!(executions.get(), 1);
    }
}
