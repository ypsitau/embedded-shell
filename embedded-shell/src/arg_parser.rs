use crate::args;

#[derive(PartialEq, Eq, Debug)]
pub enum ArgType {
    Flag,
    Value,
}

#[derive(Debug)]
pub enum ArgOccurrence {
    One,
    OneOrMore,
    ZeroOrOne,
    ZeroOrMore,
}

#[derive(Debug)]
pub struct ArgSpec {
    name: &'static str,
    arg_type: ArgType,
    arg_occurrence: ArgOccurrence,
    desc: &'static str,
    long: &'static str,
    short: &'static str,
}

impl ArgSpec {
    pub fn name(&self) -> &'static str { self.name }

    pub const fn occurrence(&self) -> &ArgOccurrence { &self.arg_occurrence }

    pub const fn is_required(&self) -> bool {
        matches!(self.arg_occurrence, ArgOccurrence::One | ArgOccurrence::OneOrMore)
    }

    pub const fn is_optional(&self) -> bool {
        matches!(self.arg_occurrence, ArgOccurrence::ZeroOrOne | ArgOccurrence::ZeroOrMore)
    }

    pub const fn is_multiple(&self) -> bool {
        matches!(self.arg_occurrence, ArgOccurrence::OneOrMore | ArgOccurrence::ZeroOrMore)
    }

    pub const fn arg_type(&self) -> &ArgType { &self.arg_type }

    pub const fn is_flag(&self) -> bool { matches!(self.arg_type, ArgType::Flag) }

    pub const fn is_value(&self) -> bool { matches!(self.arg_type, ArgType::Value) }

    pub const fn desc(&self) -> &'static str { self.desc }

    pub const fn long(&self) -> &'static str { self.long }

    pub const fn short(&self) -> &'static str { self.short }

    pub const fn is_positional(&self) -> bool {
        matches!(self.arg_type, ArgType::Value) && self.long.is_empty() && self.short.is_empty()
    }
}

pub struct ArgSpecBuilder {
    arg_spec: ArgSpec,
}

impl ArgSpecBuilder {
    pub const fn build(self) -> ArgSpec {
        self.arg_spec
    }

    pub const fn flag(name: &'static str) -> Self {
        Self {
            arg_spec: ArgSpec {
                name,
                arg_type: ArgType::Flag,
                arg_occurrence: ArgOccurrence::One,
                desc: "",
                long: "",
                short: "",
            }
        }
    }

    pub const fn value(name: &'static str) -> Self {
        Self {
            arg_spec: ArgSpec {
                name,
                arg_type: ArgType::Value,
                arg_occurrence: ArgOccurrence::One,
                desc: "",
                long: "",
                short: "",
            }
        }
    }

    pub const fn one(mut self) -> Self {
        self.arg_spec.arg_occurrence = ArgOccurrence::One;
        self
    }

    pub const fn zero_or_one(mut self) -> Self {
        self.arg_spec.arg_occurrence = ArgOccurrence::ZeroOrOne;
        self
    }

    pub const fn zero_or_more(mut self) -> Self {
        self.arg_spec.arg_occurrence = ArgOccurrence::ZeroOrMore;
        self
    }

    pub const fn one_or_more(mut self) -> Self {
        self.arg_spec.arg_occurrence = ArgOccurrence::OneOrMore;
        self
    }

    pub const fn desc(mut self, desc: &'static str) -> Self {
        self.arg_spec.desc = desc;
        self
    }

    pub const fn long(mut self, long: &'static str) -> Self {
        self.arg_spec.long = long;
        self
    }

    pub const fn short(mut self, short: &'static str) -> Self {
        self.arg_spec.short = short;
        self
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    UnknownArgument,
    UnexpectedValue,
    MissingValue,
}

pub struct ArgParser {
    arg_specs: &'static [ArgSpec],
}

impl ArgParser {
    pub fn new(arg_specs: &'static [ArgSpec]) -> Self {
        Self { arg_specs }
    }

    pub fn parse<'a>(&self, args: impl Iterator<Item = &'a str>, mut func: impl FnMut(&ArgSpec, &'a str))
    -> Result<(), ParseError> {
        enum State {
            Initial,
            Value,
        }
        let mut value;
        let mut state = State::Initial;
        let mut arg_spec = None;
        let mut i_arg_spec = usize::MAX;
        for arg in args.skip(1) {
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
                        arg_spec = self.arg_specs.iter().find(|arg_spec| if arg_spec.long == "_"
                            { arg_spec.name == long_name } else { arg_spec.long == long_name });
                        if let Some(arg_spec) = arg_spec {
                            if arg_spec.is_value() {
                                if let Some(value) = value {
                                    func(arg_spec, args::unquote(value));
                                } else {
                                    state = State::Value;
                                }
                            } else if value.is_none() {
                                func(arg_spec, "");
                            } else {
                                return Err(ParseError::UnexpectedValue);
                            }
                        } else {
                            return Err(ParseError::UnknownArgument);
                        }
                    } else if arg.starts_with("-") {
                        let arg = &arg[1..];
                        let short_name = arg;
                        arg_spec = self.arg_specs.iter().find(|arg_spec| arg_spec.short == short_name);
                        if let Some(arg_spec) = arg_spec {
                            if arg_spec.is_value() {
                                state = State::Value;
                            } else {
                                func(arg_spec, "");
                            }
                        } else {
                            return Err(ParseError::UnknownArgument);
                        }
                    } else if let Some(arg_spec) = self.next_positional_arg_spec(&mut i_arg_spec) {
                        func(arg_spec, args::unquote(arg));
                    } else {
                        return Err(ParseError::UnexpectedValue);
                    }
                }
                State::Value => {
                    if let Some(arg_spec) = arg_spec {
                        func(arg_spec, args::unquote(arg));
                    }
                    state = State::Initial;
                }
            }
        }
        if matches!(state, State::Value) {
            return Err(ParseError::MissingValue);
        }
        if let Some(arg_spec) = self.next_positional_arg_spec(&mut i_arg_spec) {
            if arg_spec.is_required() {
                // error: missing positional argument
                return Err(ParseError::MissingValue);
            }
        }
        Ok(())
    }

    fn next_positional_arg_spec(&self, i_arg_spec: &mut usize) -> Option<&ArgSpec> {
        if *i_arg_spec == usize::MAX {
            *i_arg_spec = 0;
        } else if *i_arg_spec < self.arg_specs.len() {
            let arg_spec = &self.arg_specs[*i_arg_spec];
            if arg_spec.is_positional() && arg_spec.is_multiple() { return Some(arg_spec); }
            *i_arg_spec += 1;
        };
        while *i_arg_spec < self.arg_specs.len() {
            let arg_spec = &self.arg_specs[*i_arg_spec];
            if arg_spec.is_positional() { return Some(arg_spec); }
            *i_arg_spec += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Args;

    #[test]
    fn test_parse() {
        fn do_test(cases: &[(&str, &str)], arg_parser: &ArgParser) {
            let mut result = alloc::string::String::new();
            for (input, expected) in cases.iter() {
                result.clear();
                let args = Args::new(input);
                arg_parser.parse(args, |arg_spec, value| {
                    if !result.is_empty() { result.push(' '); }
                    if arg_spec.is_flag() {
                        result.push_str(&alloc::format!("{}=true", arg_spec.name()));
                    } else {
                        result.push_str(&alloc::format!("{}=[{}]", arg_spec.name(), value));
                    }
                }).unwrap_or_else(|err| {
                    result.clear();
                    result.push_str(&alloc::format!("Error: {:?}", err));
                });
                assert_eq!(result, *expected);
            }
        }
        //-----------------------------------------------------------------------------------------
        let arg_parser = {
            const ARG_SPECS: &[ArgSpec] = &[
                ArgSpecBuilder::flag("arg1").desc("Argument 1").long("arg1").short("a").build(),
                ArgSpecBuilder::flag("arg2").desc("Argument 2").long("arg2").short("b").build(),
            ];
            ArgParser::new(ARG_SPECS)
        };
        let cases = [
            ("cmd", ""),
            ("cmd -a", "arg1=true"),
            ("cmd -b", "arg2=true"),
            ("cmd -x", "Error: UnknownArgument"),
            ("cmd --xxx", "Error: UnknownArgument"),
            ("cmd -a -b", "arg1=true arg2=true"),
            ("cmd --arg1 --arg2", "arg1=true arg2=true"),
        ];
        do_test(&cases, &arg_parser);
        //-----------------------------------------------------------------------------------------
        let arg_parser = {
            const ARG_SPECS: &[ArgSpec] = &[
                ArgSpecBuilder::value("arg1").desc("Argument 1").long("arg1").short("a").build(),
                ArgSpecBuilder::value("arg2").desc("Argument 2").long("arg2").short("b").build(),
                ArgSpecBuilder::value("arg3").desc("Argument 3").long("_").short("c").build(),
            ];
            ArgParser::new(ARG_SPECS)
        };
        let cases = [
            ("cmd", ""),
            (r#"cmd -a value"#, "arg1=[value]"),
            (r#"cmd -b value"#, "arg2=[value]"),
            (r#"cmd -a value_a -b value_b"#, "arg1=[value_a] arg2=[value_b]"),
            (r#"cmd --arg1 value_a --arg2 value_b"#, "arg1=[value_a] arg2=[value_b]"),
            (r#"cmd --arg1=value_a --arg2=value_b"#, "arg1=[value_a] arg2=[value_b]"),
            (r#"cmd --arg1="value_a" --arg2="value_b""#, "arg1=[value_a] arg2=[value_b]"),
            (r#"cmd --arg1="value    a" --arg2="value  b""#, "arg1=[value    a] arg2=[value  b]"),
            (r#"cmd --arg3 value_c"#, "arg3=[value_c]"),
        ];
        do_test(&cases, &arg_parser);
        //-----------------------------------------------------------------------------------------
        let arg_parser = {
            const ARG_SPECS: &[ArgSpec] = &[
                ArgSpecBuilder::value("arg1").desc("Argument 1").build(),
                ArgSpecBuilder::value("arg2").desc("Argument 2").build(),
            ];
            ArgParser::new(ARG_SPECS)
        };
        let cases = [
            ("cmd", "Error: MissingValue"),
            (r#"cmd value-1"#, "Error: MissingValue"),
            (r#"cmd value-1 value-2"#, "arg1=[value-1] arg2=[value-2]"),
        ];
        do_test(&cases, &arg_parser);
        //-----------------------------------------------------------------------------------------
        let arg_parser = {
            const ARG_SPECS: &[ArgSpec] = &[
                ArgSpecBuilder::value("arg1").desc("Argument 1").build(),
                ArgSpecBuilder::value("arg2").zero_or_one().desc("Argument 2").build(),
            ];
            ArgParser::new(ARG_SPECS)
        };
        let cases = [
            ("cmd", "Error: MissingValue"),
            (r#"cmd value-1"#, "arg1=[value-1]"),
            (r#"cmd value-1 value-2"#, "arg1=[value-1] arg2=[value-2]"),
        ];
        do_test(&cases, &arg_parser);
    }
}
