use alloc::boxed::Box;
use core::{future::Future, pin::Pin};
use heapless::Vec;
use edline::Output;

pub struct Command<T: Output> {
    pub name: &'static str,
    pub description: &'static str,
    pub execute: Box<dyn for<'env, 'terminal> FnMut(
        &'env mut crate::Env<'terminal, T>,
    ) -> Pin<Box<dyn Future<Output = ()> + 'env>>>,
}

pub struct Commands<const N: usize, T: Output> {
    commands: Vec<Command<T>, N>,
}

impl<const N: usize, T: Output> Commands<N, T> {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    /// Adds a command. The callable may capture owned `'static` state and is invoked mutably.
    /// Its future may borrow the environment, but not the callable's captured state.
    pub fn add<F>(
        &mut self,
        name: &'static str,
        description: &'static str,
        execute: F,
    )
    where
        F: 'static + for<'env, 'terminal> FnMut(
            &'env mut crate::Env<'terminal, T>,
        ) -> Pin<Box<dyn Future<Output = ()> + 'env>>,
    {
        let command = Command {
            name,
            description,
            execute: Box::new(execute),
        };
        let index = self.commands.iter().position(|existing| existing.name > name)
            .unwrap_or(self.commands.len());
        let _ = self.commands.insert(index, command);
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

#[cfg(test)]
mod tests {
    use super::Commands;
    use alloc::{boxed::Box, sync::Arc};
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
        let mut env = crate::Env::new(terminal);
        let observed = Arc::new(AtomicUsize::new(0));
        let captured = Arc::clone(&observed);
        let mut count = 0;
        let mut commands = Commands::<1, _>::new();
        commands.add("count", "", move |env| {
            count += 1;
            captured.store(count, Ordering::SeqCst);
            Box::pin(async move { env.print("count\n").await })
        });

        assert!(commands.get_by_name_mut("missing").is_none());
        for expected in 1..=2 {
            let command = commands.get_by_name_mut("count").unwrap();
            let mut future = (command.execute)(&mut env);
            let mut context = Context::from_waker(Waker::noop());
            assert!(matches!(future.as_mut().poll(&mut context), Poll::Ready(())));
            assert_eq!(observed.load(Ordering::SeqCst), expected);
        }
    }

    #[test]
    fn add_accepts_function_pointers() {
        fn execute<'env>(
            _env: &'env mut crate::Env<'_, DummyOutput>,
        ) -> core::pin::Pin<Box<dyn core::future::Future<Output = ()> + 'env>> {
            Box::pin(async {})
        }

        let mut commands = Commands::<1, DummyOutput>::new();
        commands.add("plain", "", execute);
        assert!(commands.get_by_name_mut("plain").is_some());
    }

    #[test]
    fn add_inserts_commands_in_name_order() {
        let mut commands = Commands::<3, DummyOutput>::new();
        commands.add("zeta", "", |_| Box::pin(async {}));
        commands.add("alpha", "", |_| Box::pin(async {}));
        commands.add("beta", "", |_| Box::pin(async {}));

        let names: Vec<_, 3> = commands.iter().map(|command| command.name).collect();
        assert_eq!(names.as_slice(), ["alpha", "beta", "zeta"]);
    }

    #[test]
    fn get_by_name_returns_first_match_and_none_for_missing_name() {
        let mut commands = Commands::<2, DummyOutput>::new();
        commands.add("alpha", "first", |_| Box::pin(async {}));
        commands.add("alpha", "second", |_| Box::pin(async {}));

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
        let mut commands = Commands::<3, DummyOutput>::new();
        commands.add("alpha", "", |_| Box::pin(async {}));
        commands.add("beta", "", |_| Box::pin(async {}));
        commands.add("gamma", "", |_| Box::pin(async {}));

        let mut next_index = 2;
        assert_eq!(
            commands.find_next("alp", &mut next_index).map(|command| command.name),
            Some("alpha")
        );
        assert_eq!(next_index, 1);
        assert_eq!(
            commands.find_next("a", &mut next_index).map(|command| command.name),
            Some("alpha")
        );
        assert_eq!(next_index, 1);
        assert_eq!(
            commands.find_next("be", &mut next_index).map(|command| command.name),
            Some("beta")
        );
        assert_eq!(next_index, 2);

        let mut prev_index = 0;
        assert_eq!(
            commands.find_prev("gam", &mut prev_index).map(|command| command.name),
            Some("gamma")
        );
        assert_eq!(prev_index, 1);
        assert_eq!(
            commands.find_prev("b", &mut prev_index).map(|command| command.name),
            Some("beta")
        );
        assert_eq!(prev_index, 0);
    }

    #[test]
    fn find_next_stops_after_one_cycle_without_a_match() {
        let mut commands = Commands::<2, DummyOutput>::new();
        commands.add("alpha", "", |_| Box::pin(async {}));
        commands.add("beta", "", |_| Box::pin(async {}));

        let mut index = 1;
        assert!(commands.find_next("missing", &mut index).is_none());
        assert_eq!(index, 1);
    }
}
