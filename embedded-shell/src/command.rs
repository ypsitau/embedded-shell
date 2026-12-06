use alloc::{boxed::Box, rc::Rc, vec::Vec};
use core::{cell::RefCell, future::Future, pin::Pin};
use edline::Output;

pub struct Command<T: Output, const NBYTES_LINE: usize> {
    pub name: &'static str,
    pub description: &'static str,
    execute: Rc<RefCell<dyn CommandExecute<T, NBYTES_LINE>>>,
}

pub(crate) trait CommandExecute<T: Output, const NBYTES_LINE: usize> {
    fn call<'env, 'terminal>(
        &'env mut self,
        env: &'env mut crate::Env<'terminal, T, NBYTES_LINE>,
    ) -> Pin<Box<dyn Future<Output = ()> + 'env>>;
}

impl<T: Output, F, const NBYTES_LINE: usize> CommandExecute<T, NBYTES_LINE> for F
where
    F: for<'env, 'terminal> AsyncFnMut(&'env mut crate::Env<'terminal, T, NBYTES_LINE>),
{
    fn call<'env, 'terminal>(
        &'env mut self,
        env: &'env mut crate::Env<'terminal, T, NBYTES_LINE>,
    ) -> Pin<Box<dyn Future<Output = ()> + 'env>> {
        Box::pin(self(env))
    }
}

impl<T: Output, const NBYTES_LINE: usize> Command<T, NBYTES_LINE> {
    pub(crate) fn executor(&self) -> Rc<RefCell<dyn CommandExecute<T, NBYTES_LINE>>> {
        Rc::clone(&self.execute)
    }

    /// Runs the command with the given environment.
    pub async fn execute(&mut self, env: &mut crate::Env<'_, T, NBYTES_LINE>) {
        self.execute.borrow_mut().call(env).await;
    }
}

/// A heap-backed, name-sorted collection of commands with no fixed capacity.
/// `NBYTES_LINE` is the byte capacity of the environment's line buffer.
pub struct Commands<T: Output, const NBYTES_LINE: usize> {
    commands: Vec<Command<T, NBYTES_LINE>>,
}

impl<T: Output, const NBYTES_LINE: usize> Commands<T, NBYTES_LINE> {
    pub fn new() -> Self {
        let mut commands = Vec::new();
        commands.reserve(16); // Reserve some initial capacity to reduce reallocations
        Self {
            commands,
        }
    }

    /// Adds an async command that may capture and mutate owned `'static` state.
    ///
    /// ```
    /// let mut commands = embedded_shell::Commands::<edline::DummyOutput, 128>::new();
    /// let mut count = 0;
    /// commands.add("count", "", async move |env| {
    ///     count += 1;
    ///     env.print(&format!("Count: {count}\n")).await;
    /// });
    /// ```
    pub fn add<F>(
        &mut self,
        name: &'static str,
        description: &'static str,
        execute: F,
    )
    where
        F: 'static + for<'env, 'terminal> AsyncFnMut(&'env mut crate::Env<'terminal, T, NBYTES_LINE>),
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

    pub fn iter(&self) -> core::slice::Iter<'_, Command<T, NBYTES_LINE>> {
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

    pub fn get(&self, index: usize) -> Option<&Command<T, NBYTES_LINE>> {
        self.commands.get(index)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&Command<T, NBYTES_LINE>> {
        let index = self.commands.partition_point(|command| command.name < name);
        self.commands.get(index).filter(|command| command.name == name)
    }

    pub fn get_by_name_mut(&mut self, name: &str) -> Option<&mut Command<T, NBYTES_LINE>> {
        let index = self.commands.partition_point(|command| command.name < name);
        self.commands.get_mut(index).filter(|command| command.name == name)
    }

    /// Searches forward after `index`, wrapping around. On success, updates `index`
    /// to the matching command's index. Use `usize::MAX` to start at the beginning.
    /// When no match is found, the resulting index is unspecified.
    pub fn find_next(&self, name_part: &str, index: &mut usize) -> Option<&Command<T, NBYTES_LINE>> {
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
    pub fn find_prev(&self, name_part: &str, index: &mut usize) -> Option<&Command<T, NBYTES_LINE>> {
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
        let mut commands = Commands::<_, 32>::new();
        commands.add("alpha", "other", async |_| {});
        commands.add("cancel", "", async move |_| {
            attempts += 1;
            cancel_observed.store(attempts, Ordering::SeqCst);
            if attempts == 1 {
                core::future::pending::<()>().await;
            }
        });
        commands.add("count", "", async move |env| {
            assert_eq!(env.commands().len(), 3);
            assert_eq!(env.commands().get_by_name("count").unwrap().name, "count");
            assert_eq!(env.commands().get_by_name("alpha").unwrap().description, "other");
            env.print("count\n").await;
            count += 1;
            captured.store(count, Ordering::SeqCst);
        });

        let mut env = crate::Env::new(terminal, commands);
        assert!(env.commands().get_by_name("missing").is_none());
        env.line_mut().push_str("count").unwrap();
        for expected in 1..=2 {
            let mut future = core::pin::pin!(env.execute_command());
            let mut context = Context::from_waker(Waker::noop());
            assert_eq!(observed.load(Ordering::SeqCst), expected - 1);
            assert!(matches!(future.as_mut().poll(&mut context), Poll::Ready(())));
            assert_eq!(observed.load(Ordering::SeqCst), expected);
        }
        env.line_mut().clear();
        env.line_mut().push_str("cancel").unwrap();
        {
            let mut future = core::pin::pin!(env.execute_command());
            assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Pending));
        }
        {
            let mut future = core::pin::pin!(env.execute_command());
            assert!(matches!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(())));
        }
        assert_eq!(cancelled.load(Ordering::SeqCst), 2);
        assert_eq!(Arc::strong_count(&observed), 2);
        drop(env);
        assert_eq!(Arc::strong_count(&observed), 1);
    }

    #[test]
    fn add_accepts_async_functions() {
        async fn execute(_env: &mut crate::Env<'_, DummyOutput, 128>) {}

        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("plain", "", execute);
        assert!(commands.get_by_name_mut("plain").is_some());
    }

    #[test]
    fn add_inserts_commands_in_name_order() {
        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("zeta", "", async |_| {});
        commands.add("alpha", "", async |_| {});
        commands.add("beta", "", async |_| {});

        let names: Vec<_, 3> = commands.iter().map(|command| command.name).collect();
        assert_eq!(names.as_slice(), ["alpha", "beta", "zeta"]);
    }

    #[test]
    fn max_name_len_counts_characters_and_handles_empty_commands() {
        let mut commands = Commands::<DummyOutput, 128>::new();
        assert_eq!(commands.max_name_len(), 0);
        commands.add("abcd", "", async |_| {});
        commands.add("a\u{732b}\u{72ac}", "", async |_| {});
        assert_eq!(commands.max_name_len(), 4);
        commands.add("\u{732b}\u{72ac}abc", "", async |_| {});
        assert_eq!(commands.max_name_len(), 5);
    }

    #[test]
    fn commands_grow_beyond_the_previous_fixed_capacity() {
        let mut commands = Commands::<DummyOutput, 128>::new();
        for i in 0..64 {
            let name = if i % 2 == 0 { "zeta" } else { "alpha" };
            commands.add(name, "", async |_| {});
        }

        assert_eq!(commands.len(), 64);
        assert!(commands.iter().take(32).all(|command| command.name == "alpha"));
        assert!(commands.iter().skip(32).all(|command| command.name == "zeta"));
        assert!(commands.get_by_name("alpha").is_some());
        assert!(commands.get_by_name("zeta").is_some());
    }

    #[test]
    fn get_by_name_returns_first_match_and_none_for_missing_name() {
        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("alpha", "first", async |_| {});
        commands.add("alpha", "second", async |_| {});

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
        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("alpha", "", async |_| {});
        commands.add("beta", "", async |_| {});
        commands.add("gamma", "", async |_| {});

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
        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("alpha", "", async |_| {});
        commands.add("beta", "", async |_| {});

        let mut index = 1;
        assert!(commands.find_next("missing", &mut index).is_none());
        assert!(commands.find_prev("missing", &mut index).is_none());
    }

    #[test]
    fn find_next_and_prev_cycle_through_matching_indices() {
        let mut commands = Commands::<DummyOutput, 128>::new();
        commands.add("alpha", "", async |_| {});
        commands.add("alpine", "", async |_| {});
        commands.add("beta", "", async |_| {});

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
