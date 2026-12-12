use edline::{Output, Terminal};

pub struct Context<'a, T: Output> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<T>,
}

impl<'a, T: Output> Context<'a, T> {
    /// Creates a context that owns the command list.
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

    pub fn terminal_and_commands(&mut self) -> (&mut Terminal<'a, T>, &crate::Commands<T>) {
        (&mut self.terminal, &self.commands)
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}
