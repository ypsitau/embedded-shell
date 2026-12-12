use alloc::{boxed::Box, rc::Rc, vec::Vec};
use core::{cell::RefCell, future::Future, pin::Pin};
use edline::Output;

pub struct Command<T: Output> {
    pub name: &'static str,
    pub description: &'static str,
    execute: Rc<RefCell<dyn CommandExecute<T>>>,
}

pub(crate) trait CommandExecute<T: Output> {
    fn call<'context, 'terminal>(
        &'context mut self,
        context: &'context mut crate::Context<'terminal, T>,
        args: crate::Args<'context>,
    ) -> Pin<Box<dyn Future<Output = ()> + 'context>>;
}

impl<T: Output, F> CommandExecute<T> for F
where
    F: for<'context, 'terminal> AsyncFnMut(&'context mut crate::Context<'terminal, T>, crate::Args<'context>),
{
    fn call<'context, 'terminal>(
        &'context mut self,
        context: &'context mut crate::Context<'terminal, T>,
        args: crate::Args<'context>,
    ) -> Pin<Box<dyn Future<Output = ()> + 'context>> {
        Box::pin(self(context, args))
    }
}

impl<T: Output> Command<T> {
    pub(crate) fn executor(&self) -> Rc<RefCell<dyn CommandExecute<T>>> {
        Rc::clone(&self.execute)
    }

    /// Runs the command with the given context and command-line arguments.
    pub async fn execute(&mut self, context: &mut crate::Context<'_, T>, args: crate::Args<'_>) {
        self.execute.borrow_mut().call(context, args).await;
    }
}

/// A heap-backed, name-sorted collection of commands with no fixed capacity.
pub struct Commands<T: Output> {
    commands: Vec<Command<T>>,
}

impl<T: Output> Commands<T> {
    pub fn new() -> Self {
        let mut commands = Vec::new();
        commands.reserve(16); // Reserve some initial capacity to reduce reallocations
        Self {
            commands,
        }
    }

    /// Adds an async command that may capture and mutate owned `'static` state.
    /// Arguments include the command name as their first item.
    ///
    /// ```
    /// let mut commands = embedded_shell::Commands::<edline::DummyOutput>::new();
    /// let mut count = 0;
    /// commands.add("count", "", async move |context, _args| {
    ///     count += 1;
    ///     context.print(&format!("Count: {count}\n")).await;
    /// });
    /// ```
    pub fn add<F>(
        &mut self,
        name: &'static str,
        description: &'static str,
        execute: F,
    )
    where
        F: 'static + for<'context, 'terminal> AsyncFnMut(&'context mut crate::Context<'terminal, T>, crate::Args<'context>),
    {
        let command = Command {
            name,
            description,
            execute: Rc::new(RefCell::new(execute)),
        };
        let index = self.commands.iter().position(|existing| existing.name > name)
            .unwrap_or(self.commands.len());
        self.commands.insert(index, command);
    }

    pub fn iter(&self) -> core::slice::Iter<'_, Command<T>> {
        self.commands.iter()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Returns the maximum command name length in Unicode scalar values, or 0 if empty.
    pub fn max_name_len(&self) -> usize {
        self.commands.iter().map(|command| command.name.chars().count()).max().unwrap_or(0)
    }

    pub fn get(&self, index: usize) -> Option<&Command<T>> {
        self.commands.get(index)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&Command<T>> {
        let index = self.commands.partition_point(|command| command.name < name);
        self.commands.get(index).filter(|command| command.name == name)
    }

    pub fn get_by_name_mut(&mut self, name: &str) -> Option<&mut Command<T>> {
        let index = self.commands.partition_point(|command| command.name < name);
        self.commands.get_mut(index).filter(|command| command.name == name)
    }

    /// Searches forward after `index`, wrapping around. On success, updates `index`
    /// to the matching command's index. Use `usize::MAX` to start at the beginning.
    /// When no match is found, the resulting index is unspecified.
    pub fn find_next(&self, name_part: &str, index: &mut usize) -> Option<&Command<T>> {
        let len = self.commands.len();
        if len == 0 { return None; }
        *index = if *index != usize::MAX && *index + 1 < len { *index + 1 } else { 0 };
        for _ in 0..len {
            let command = &self.commands[*index];
            if command.name.starts_with(name_part) { return Some(command); }
            *index = if *index + 1 < len { *index + 1 } else { 0 };
        }
        None
    }

    /// Searches backward before `index`, wrapping around. On success, updates `index`
    /// to the matching command's index. Use `usize::MAX` to start at the end.
    /// When no match is found, the resulting index is unspecified.
    pub fn find_prev(&self, name_part: &str, index: &mut usize) -> Option<&Command<T>> {
        let len = self.commands.len();
        if len == 0 { return None; }
        *index = if *index == usize::MAX || *index == 0 { len - 1 } else { *index - 1 };
        for _ in 0..len {
            let command = &self.commands[*index];
            if command.name.starts_with(name_part) { return Some(command); }
            *index = if *index == 0 { len - 1 } else { *index - 1 };
        }
        None
    }
}

#[cfg(feature = "dummy_commands")]
pub fn add_dummy_commands<T: Output>(commands: &mut Commands<T>) {
    use core::fmt::Write;
    let mut n = 0;
    commands.add("args", "show command line arguments", async |context, args| {
        context.print("Command line arguments:\n").await;
        for (n, arg) in args.enumerate() {
            context.print(&alloc::format!("arg#{} {}\n", n, arg)).await;
        }
    });
    commands.add("example", "An example command", async |context, _args| {
        context.print("Example command executed\n").await;
    });
    commands.add("closure", "count up captured variable in closure", async move |context, _args| {
        n += 1;
        let mut sbuf = heapless::String::<64>::new();
        write!(sbuf, "closure command executed {} times\n", n).unwrap();
        context.print(sbuf.as_str()).await;
    });
    commands.add("closure-another", "count up captured variable in closure", async move |context, _args| {
        n += 1;
        let mut sbuf = heapless::String::<64>::new();
        write!(sbuf, "closure-another command executed {} times\n", n).unwrap();
        context.print(sbuf.as_str()).await;
    });
    commands.add("cd", "change directory", async |context, _args| {
        context.print("Change directory command executed\n").await;
    });
    commands.add("dir", "list directory contents", async |context, _args| {
        context.print("List directory contents command executed\n").await;
    });
    commands.add("help", "show help", async |context, _args| {
        context.print("Available commands:\n").await;
        let (terminal, commands) = context.terminal_and_commands();
        let width = commands.max_name_len();
        for command in commands.iter() {
            terminal.print(&alloc::format!("{:<width$} {}\n", command.name, command.description)).await;
        }
    });
    commands.add("clear", "clear the screen", async |context, _args| {
        context.print("Clear screen command executed\n").await;
    });
    commands.add("echo", "print arguments", async |context, _args| {
        context.print("Print arguments command executed\n").await;
    });
    commands.add("pwd", "show current directory", async |context, _args| {
        context.print("Show current directory command executed\n").await;
    });
    commands.add("cat", "display a file", async |context, _args| {
        context.print("Display file command executed\n").await;
    });
    commands.add("mkdir", "create a directory", async |context, _args| {
        context.print("Create directory command executed\n").await;
    });
    commands.add("exit", "exit the shell", async |context, _args| {
        context.print("Exit shell command executed\n").await;
    });
}

#[cfg(test)]
mod tests {
    use super::Commands;
    use alloc::sync::Arc;
    use core::{sync::atomic::{AtomicUsize, Ordering}, task::{Context, Poll, Waker}};
    use heapless::Vec;
    use edline::DummyOutput;

    #[test]
    fn captured_state_is_preserved_across_executions() {
        let mut line_buf = [0; 32];
        let mut history_buf = [0; 64];
        let mut output_buf = [0; 128];
        let terminal = edline::with_console(
            edline::tag::CharAttrMonoColorDeco,
            &mut line_buf,
            &mut history_buf,
            &mut output_buf[..],
            edline::ConsoleConfig::default(),
        );
        let observed = Arc::new(AtomicUsize::new(0));
        let captured = Arc::clone(&observed);
        let mut count = 0;
        let cancelled = Arc::new(AtomicUsize::new(0));
        let cancel_observed = Arc::clone(&cancelled);
        let mut attempts = 0;
        let mut commands = Commands::<_>::new();
        commands.add("alpha", "other", async |_, _| {});
        commands.add("cancel", "", async move |_, _| {
            attempts += 1;
            cancel_observed.store(attempts, Ordering::SeqCst);
            if attempts == 1 {
                core::future::pending::<()>().await;
            }
        });
        commands.add("count", "", async move |context, _args| {
            assert_eq!(context.commands().len(), 3);
            assert_eq!(context.commands().get_by_name("count").unwrap().name, "count");
            assert_eq!(context.commands().get_by_name("alpha").unwrap().description, "other");
            context.print("count\n").await;
            count += 1;
            captured.store(count, Ordering::SeqCst);
        });

        let mut context = crate::Context::new(terminal, commands);
        assert!(context.commands().get_by_name("missing").is_none());
        let count_command = context.commands().get_by_name("count").unwrap().executor();
        for expected in 1..=2 {
            let mut future = core::pin::pin!(async {
                count_command.borrow_mut().call(&mut context, crate::Args::new("count")).await;
            });
            let mut context = Context::from_waker(Waker::noop());
            assert_eq!(observed.load(Ordering::SeqCst), expected - 1);
            assert!(matches!(future.as_mut().poll(&mut context), Poll::Ready(())));
            assert_eq!(observed.load(Ordering::SeqCst), expected);
        }
        let cancel_command = context.commands().get_by_name("cancel").unwrap().executor();
        {
            let mut future = core::pin::pin!(async {
                cancel_command.borrow_mut().call(&mut context, crate::Args::new("cancel")).await;
            });
            assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Pending));
        }
        {
            let mut future = core::pin::pin!(async {
                cancel_command.borrow_mut().call(&mut context, crate::Args::new("cancel")).await;
            });
            assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        }
        assert_eq!(cancelled.load(Ordering::SeqCst), 2);
        assert_eq!(Arc::strong_count(&observed), 2);
        drop(count_command);
        drop(cancel_command);
        drop(context);
        assert_eq!(Arc::strong_count(&observed), 1);
    }

    #[test]
    fn add_accepts_async_functions() {
        async fn execute(_context: &mut crate::Context<'_, DummyOutput>, _args: crate::Args<'_>) {}

        let mut commands = Commands::<DummyOutput>::new();
        commands.add("plain", "", execute);
        assert!(commands.get_by_name_mut("plain").is_some());
    }

    #[test]
    fn add_inserts_commands_in_name_order() {
        let mut commands = Commands::<DummyOutput>::new();
        commands.add("zeta", "", async |_, _| {});
        commands.add("alpha", "", async |_, _| {});
        commands.add("beta", "", async |_, _| {});

        let names: Vec<_, 3> = commands.iter().map(|command| command.name).collect();
        assert_eq!(names.as_slice(), ["alpha", "beta", "zeta"]);
    }

    #[test]
    fn max_name_len_counts_characters_and_handles_empty_commands() {
        let mut commands = Commands::<DummyOutput>::new();
        assert_eq!(commands.max_name_len(), 0);
        commands.add("abcd", "", async |_, _| {});
        commands.add("a\u{732b}\u{72ac}", "", async |_, _| {});
        assert_eq!(commands.max_name_len(), 4);
        commands.add("\u{732b}\u{72ac}abc", "", async |_, _| {});
        assert_eq!(commands.max_name_len(), 5);
    }

    #[test]
    fn commands_grow_beyond_the_previous_fixed_capacity() {
        let mut commands = Commands::<DummyOutput>::new();
        for i in 0..64 {
            let name = if i % 2 == 0 { "zeta" } else { "alpha" };
            commands.add(name, "", async |_, _| {});
        }

        assert_eq!(commands.len(), 64);
        assert!(commands.iter().take(32).all(|command| command.name == "alpha"));
        assert!(commands.iter().skip(32).all(|command| command.name == "zeta"));
        assert!(commands.get_by_name("alpha").is_some());
        assert!(commands.get_by_name("zeta").is_some());
    }

    #[test]
    fn get_by_name_returns_first_match_and_none_for_missing_name() {
        let mut commands = Commands::<DummyOutput>::new();
        commands.add("alpha", "first", async |_, _| {});
        commands.add("alpha", "second", async |_, _| {});

        assert_eq!(
            commands.get_by_name("alpha").map(|command| command.description),
            Some("first")
        );
        assert_eq!(
            commands.get_by_name_mut("alpha").map(|command| command.description),
            Some("first")
        );
        assert!(commands.get_by_name("missing").is_none());
    }

    #[test]
    fn find_next_and_prev_wrap_from_the_start_index() {
        let mut commands = Commands::<DummyOutput>::new();
        commands.add("alpha", "", async |_, _| {});
        commands.add("beta", "", async |_, _| {});
        commands.add("gamma", "", async |_, _| {});

        let mut next_index = 2;
        assert_eq!(
            commands.find_next("alp", &mut next_index).map(|command| command.name),
            Some("alpha")
        );
        assert_eq!(next_index, 0);
        assert_eq!(
            commands.find_next("a", &mut next_index).map(|command| command.name),
            Some("alpha")
        );
        assert_eq!(next_index, 0);
        assert_eq!(
            commands.find_next("be", &mut next_index).map(|command| command.name),
            Some("beta")
        );
        assert_eq!(next_index, 1);

        let mut prev_index = 0;
        assert_eq!(
            commands.find_prev("gam", &mut prev_index).map(|command| command.name),
            Some("gamma")
        );
        assert_eq!(prev_index, 2);
        assert_eq!(
            commands.find_prev("b", &mut prev_index).map(|command| command.name),
            Some("beta")
        );
        assert_eq!(prev_index, 1);
    }

    #[test]
    fn find_next_and_prev_return_none_without_a_match() {
        let mut commands = Commands::<DummyOutput>::new();
        commands.add("alpha", "", async |_, _| {});
        commands.add("beta", "", async |_, _| {});

        let mut index = 1;
        assert!(commands.find_next("missing", &mut index).is_none());
        assert!(commands.find_prev("missing", &mut index).is_none());
    }

    #[test]
    fn find_next_and_prev_cycle_through_matching_indices() {
        let mut commands = Commands::<DummyOutput>::new();
        commands.add("alpha", "", async |_, _| {});
        commands.add("alpine", "", async |_, _| {});
        commands.add("beta", "", async |_, _| {});

        let mut index = usize::MAX;
        for expected in [0, 1, 0] {
            assert!(commands.find_next("al", &mut index).is_some());
            assert_eq!(index, expected);
        }

        index = usize::MAX;
        for expected in [1, 0, 1] {
            assert!(commands.find_prev("al", &mut index).is_some());
            assert_eq!(index, expected);
        }
    }
}
