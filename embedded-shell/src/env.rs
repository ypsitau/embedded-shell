use edline::{Terminal, Output};

pub struct Env<'a, T: Output> {
    terminal: Terminal<'a, T>,
}

impl<'a, T: Output> Env<'a, T> {
    pub fn new(terminal: Terminal<'a, T>) -> Self {
        Self { terminal }
    }

    pub fn terminal(&mut self) -> &mut Terminal<'a, T> {
        &mut self.terminal
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}
