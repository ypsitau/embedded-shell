use edline::{Output, Terminal};

pub struct Env<'a, T: Output> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<T>,
}

impl<'a, T: Output> Env<'a, T> {
    /// Creates an environment that owns the command list.
    pub fn new(terminal: Terminal<'a, T>, commands: crate::Commands<T>) -> Self {
        Self { terminal, commands }
    }

    pub fn terminal(&mut self) -> &mut Terminal<'a, T> {
        &mut self.terminal
    }

    /// Returns the registered commands, including the currently executing command.
    pub fn commands(&self) -> &crate::Commands<T> {
        &self.commands
    }

    pub fn commands_and_terminal(&mut self) -> (&crate::Commands<T>, &mut Terminal<'a, T>) {
        (&self.commands, &mut self.terminal)
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}
