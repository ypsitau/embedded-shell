use crate::args::Args;

enum ArgType {
    Flag,
    Value,
}

pub struct ArgSpec {
    pub name: &'static str,
    arg_type: ArgType,
    description: &'static str,
    long: &'static str,
    short: &'static str,
}

impl ArgSpec {
    pub const fn new_flag(name: &'static str) -> Self {
        Self {
            name,
            arg_type: ArgType::Flag,
            description: "",
            long: "",
            short: "",
        }
    }

    pub const fn new_value(name: &'static str) -> Self {
        Self {
            name,
            arg_type: ArgType::Value,
            description: "",
            long: "",
            short: "",
        }
    }

    pub const fn description(mut self, description: &'static str) -> Self {
        self.description = description;
        self
    }

    pub const fn long(mut self, long: &'static str) -> Self {
        self.long = long;
        self
    }

    pub const fn short(mut self, short: &'static str) -> Self {
        self.short = short;
        self
    }

    const fn is_positional(&self) -> bool {
        matches!(self.arg_type, ArgType::Value) && self.long.is_empty() && self.short.is_empty()
    }

    const fn needs_value(&self) -> bool {
        matches!(self.arg_type, ArgType::Value)
    }
}

pub struct ArgParser {
    arg_specs: &'static [ArgSpec],
}

impl ArgParser {
    pub fn new(arg_specs: &'static [ArgSpec]) -> Self {
        Self { arg_specs }
    }

    pub fn parse<'a>(&self, args: Args<'a>, mut func: impl FnMut(&ArgSpec, &'a str)) {
        enum State {
            Initial,
            Value,
        }
        let mut value = None;
        let mut state = State::Initial;
        let mut arg_spec = None;
        let mut i_arg_spec = usize::MAX;
        for arg in args {
            match state {
                State::Initial => {
                    if arg.starts_with("--") {
                        let arg = &arg[2..];
                        let mut long_name = arg;
                        if let Some((first, second)) = arg.split_once('=') {
                            long_name = first;
                            value = Some(second);
                        } else {
                            value = None;
                        }
                        arg_spec = self
                            .arg_specs
                            .iter()
                            .find(|arg_spec| arg_spec.long == long_name);
                        if let Some(arg_spec) = arg_spec {
                            if arg_spec.needs_value() {
                                if let Some(value) = value {
                                    func(arg_spec, value);
                                } else {
                                    state = State::Value;
                                }
                            } else if value.is_none() {
                                func(arg_spec, "");
                            } else {
                                // error: unexpected value for an argument that does not need a value
                            }
                        } else {
                            // error: unknown argument
                        }
                    } else if arg.starts_with("-") {
                        let arg = &arg[1..];
                        let short_name = arg;
                        arg_spec = self
                            .arg_specs
                            .iter()
                            .find(|arg_spec| arg_spec.short == short_name);
                        if let Some(arg_spec) = arg_spec {
                            if arg_spec.needs_value() {
                                state = State::Value;
                            } else {
                                func(arg_spec, "");
                            }
                        } else {
                            // error: unknown argument
                        }
                    } else if let Some(arg_spec) = self.next_positional_arg_spec(&mut i_arg_spec) {
                        func(arg_spec, arg);
                    } else {
                        // error: unexpected positional argument
                    }
                }
                State::Value => {
                    if let Some(value) = value.take() {
                        if let Some(arg_spec) = arg_spec {
                            func(arg_spec, value);
                        }
                    }
                    state = State::Initial;
                }
            }
        }
        if self.next_positional_arg_spec(&mut i_arg_spec).is_some() {
            // error: missing positional argument
        }
    }

    fn next_positional_arg_spec(&self, i_arg_spec: &mut usize) -> Option<&ArgSpec> {
        *i_arg_spec = if *i_arg_spec == usize::MAX {
            0
        } else {
            *i_arg_spec + 1
        };
        while *i_arg_spec < self.arg_specs.len() {
            let arg_spec = &self.arg_specs[*i_arg_spec];
            if arg_spec.is_positional() {
                return Some(arg_spec);
            }
            *i_arg_spec += 1;
        }
        None
    }
}
