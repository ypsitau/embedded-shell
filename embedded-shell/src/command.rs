use heapless::Vec;

pub struct Command {
    name: &'static str,
    description: &'static str,
    execute: fn(),
}

pub struct Commands<const N: usize> {
    commands: Vec<Command, N>,
}

impl<const N: usize> Commands<N> {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn add(&mut self, name: &'static str, description: &'static str, execute: fn()) {
        let command = Command {
            name,
            description,
            execute,
        };
        let index = self
            .commands
            .iter()
            .position(|existing| existing.name > name)
            .unwrap_or(self.commands.len());
        let _ = self.commands.insert(index, command);
    }

    pub fn iter(&self) -> core::slice::Iter<'_, Command> {
        self.commands.iter()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<&Command> {
        let index = self.commands.partition_point(|command| command.name < name);
        self.commands
            .get(index)
            .filter(|command| command.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::Commands;
    use heapless::Vec;

    #[test]
    fn add_inserts_commands_in_name_order() {
        let mut commands = Commands::<3>::new();
        commands.add("zeta", "", || {});
        commands.add("alpha", "", || {});
        commands.add("beta", "", || {});

        let names: Vec<_, 3> = commands.iter().map(|command| command.name).collect();
        assert_eq!(names.as_slice(), ["alpha", "beta", "zeta"]);
    }

    #[test]
    fn find_returns_first_match_and_none_for_missing_name() {
        let mut commands = Commands::<2>::new();
        commands.add("alpha", "first", || {});
        commands.add("alpha", "second", || {});

        assert_eq!(
            commands.find("alpha").map(|command| command.description),
            Some("first")
        );
        assert!(commands.find("missing").is_none());
    }
}
