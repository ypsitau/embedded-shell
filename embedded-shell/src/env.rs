use edline::{Terminal, Output};

pub struct Env<'a, T: Output> {
    terminal: Terminal<'a, T>,
    commands: crate::Commands<T>,
    sbuf_line: alloc::string::String,
}

pub struct Args<'a> {
    line: &'a str,
    ibyte_cur: usize,
}

impl<'a> Args<'a> {
    pub fn new(line: &'a str) -> Self {
        Self { line, ibyte_cur: 0 }
    }
}

impl<'a> Iterator for Args<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        #[derive(Clone, Copy)]
        enum State {
            Unquoted,
            Quoted,
            AfterQuoted,
        }
        let line = self.line;
        let mut state = State::Unquoted;
        let mut pick_outer = false;
        let mut ibyte_start_outer = 0;
        while self.ibyte_cur < line.len() {
            let ch = line[self.ibyte_cur..].chars().next().unwrap();
            if ch == '"' {
                state = State::Quoted;
                ibyte_start_outer = self.ibyte_cur;
                self.ibyte_cur += ch.len_utf8();
                break;
            }
            if !ch.is_whitespace() { break; }
            self.ibyte_cur += ch.len_utf8();
        }
        if self.ibyte_cur == line.len() { return None; }
        let ibyte_start_inner = self.ibyte_cur;
        let mut ibyte_quote_end = 0;
        while self.ibyte_cur < line.len() {
            let ch = line[self.ibyte_cur..].chars().next().unwrap();
            let ibyte_next = self.ibyte_cur + ch.len_utf8();
            match state {
                State::Unquoted => match ch {
                    '"' => {
                        state = State::Quoted;
                    }
                    ch if ch.is_whitespace() => {
                        let rtn = if pick_outer {
                            &line[ibyte_start_outer..self.ibyte_cur]
                        } else {
                            &line[ibyte_start_inner..self.ibyte_cur]
                        };
                        self.ibyte_cur = ibyte_next;
                        return Some(rtn);
                    }
                    _ => {}
                },
                State::Quoted => {
                    if ch == '"' {
                        ibyte_quote_end = self.ibyte_cur;
                        state = State::AfterQuoted;
                    }
                },
                State::AfterQuoted => match ch {
                    ch if ch.is_whitespace() => {
                        let rtn = if pick_outer {
                            &line[ibyte_start_outer..self.ibyte_cur]
                        } else {
                            &line[ibyte_start_inner..ibyte_quote_end]
                        };
                        self.ibyte_cur = ibyte_next;
                        return Some(rtn);
                    }
                    _ => {
                        pick_outer = true;
                    }
                },
            }
            self.ibyte_cur = ibyte_next;
        }
        match state {
            State::AfterQuoted => {
                let rtn = if pick_outer {
                    &line[ibyte_start_outer..self.ibyte_cur]
                } else {
                    &line[ibyte_start_inner..ibyte_quote_end]
                };
                return Some(rtn);
            }
            _ => {}
        }
        Some(&line[ibyte_start_inner..self.ibyte_cur])
    }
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

    pub(crate) fn read_result_line(&mut self) {
        self.terminal.read_result_str_alloc(&mut self.sbuf_line);
    }

    pub(crate) fn read_completion_hint(&mut self) {
        self.terminal
            .read_completion_hint_str_alloc(&mut self.sbuf_line);
    }

    pub(crate) async fn execute_command(&mut self) {
        // Keep the callable separate from the borrowed command list during execution.
        if let Some(execute) = self
            .commands
            .get_by_name(&self.sbuf_line)
            .map(|command| command.executor())
        {
            execute.borrow_mut().call(self).await;
        }
    }

    pub async fn print(&mut self, s: &str) {
        self.terminal.print(s).await;
    }
}

#[cfg(test)]
mod args_tests {
    use super::Args;

    #[test]
    fn iterator_splits_whitespace_and_groups_double_quoted_fields() {
        let line = r#"  echo "hello world" "" pre"fix suffix"post  "#;
        let mut args = Args::new(line);
        assert_eq!(args.next().as_deref(), Some("echo"));
        assert_eq!(args.next().as_deref(), Some(r#""hello world""#));
        assert_eq!(args.next().as_deref(), Some(r#""""#));
        assert_eq!(
            args.next().as_deref(),
            Some(r#"pre"fix suffix"post"#)
        );
        assert_eq!(args.next(), None);
        assert_eq!(args.next(), None);
    }

    #[test]
    fn iterator_returns_borrowed_fields_and_treats_unclosed_quotes_as_quoted() {
        let line = r#"first "second third"#;
        let mut args = Args::new(line);
        let first = args.next().unwrap();
        let second = args.next().unwrap();

        assert_eq!(first, "first");
        assert_eq!(second, r#""second third"#);
        assert_eq!(args.next(), None);
    }
}

#[cfg(test)]
mod tests {
    use alloc::{rc::Rc, vec};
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
