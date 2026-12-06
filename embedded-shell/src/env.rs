use edline::{Terminal, Output};

pub struct Env<'a, const N: usize, T: Output> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<N, T>,
}

impl<'a, const N: usize, T: Output> Env<'a, N, T> {
    /// Creates an environment that owns the command list.
    pub fn new(terminal: Terminal<'a, T>, commands: crate::Commands<N, T>) -> Self {
        Self { terminal, commands }
    }

    pub fn terminal(&mut self) -> &mut Terminal<'a, T> {
        &mut self.terminal
    }

    /// Returns the registered commands, including the currently executing command.
    pub fn commands(&self) -> &crate::Commands<N, T> {
        &self.commands
    }

    pub(crate) async fn execute_command(&mut self, name: &str) {
        // Keep the callable separate from the borrowed command list during execution.
        if let Some(execute) = self.commands.get_by_name(name).map(|command| command.executor()) {
            execute.borrow_mut().call(self).await;
        }
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}
