use static_cell::StaticCell;
use embedded_shell as shell;

enum ArgType {
    Flag,
    Value,
}

struct ArgSpec {
    pub name: &'static str,
    pub arg_type: ArgType,
    pub description: &'static str,
    pub long: &'static str,
    pub short: &'static str,
}

impl ArgSpec {
    const fn new_flag(name: &'static str) -> Self {
        Self {
            name,
            arg_type: ArgType::Flag,
            description: "",
            long: "",
            short: "",
        }
    }

    const fn new_value(name: &'static str) -> Self {
        Self {
            name,
            arg_type: ArgType::Value,
            description: "",
            long: "",
            short: "",
        }
    }

    const fn description(mut self, description: &'static str) -> Self {
        self.description = description;
        self
    }

    const fn long(mut self, long: &'static str) -> Self {
        self.long = long;
        self
    }

    const fn short(mut self, short: &'static str) -> Self {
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

struct ArgParser {
    arg_specs: &'static [ArgSpec], 
}

impl ArgParser {
    pub fn new(arg_specs: &'static [ArgSpec]) -> Self {
        Self { arg_specs }
    }

    pub fn parse<'a>(&self, args: shell::Args<'a>, mut func: impl FnMut(&ArgSpec, &'a str)) {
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
                        arg_spec = self.arg_specs.iter().find(|arg_spec| arg_spec.long == long_name);
                        if let Some(arg_spec) = arg_spec {
                            if arg_spec.needs_value() {
                                if let Some(value) = value {
                                    func(arg_spec, value);
                                } else {
                                    state = State::Value;
                                }
                            } else {
                                if value.is_none() {
                                    func(arg_spec, "");
                                } else {
                                    // error: unexpected value for an argument that does not need a value
                                }
                            }
                        } else {
                            // error: unknown argument
                        }
                    } else if arg.starts_with("-") {
                        let arg = &arg[1..];
                        let short_name = arg;
                        arg_spec = self.arg_specs.iter().find(|arg_spec| arg_spec.short == short_name);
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
        *i_arg_spec = if *i_arg_spec == usize::MAX { 0 } else { *i_arg_spec + 1};
        while *i_arg_spec < self.arg_specs.len() {
            let arg_spec = &self.arg_specs[*i_arg_spec];
            if arg_spec.is_positional() { return Some(arg_spec); }
            *i_arg_spec += 1;
        }
        None
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {

    crossterm::terminal::enable_raw_mode()?;
    #[cfg(windows)]
    let mode_saved = unsafe {
        use windows_sys::Win32::System::Console as wc;
        let handle = wc::GetStdHandle(wc::STD_INPUT_HANDLE);
        let mut mode = 0;
        if wc::GetConsoleMode(handle, &mut mode) != 0 {
            wc::SetConsoleMode(handle, mode | wc::ENABLE_VIRTUAL_TERMINAL_INPUT);
        }
        mode
    };
    print!("Press Ctrl-C to exit\r\n");
    let stdout = embedded_io_adapters::tokio_1::FromTokio::new(tokio::io::stdout());
    let stdin = embedded_io_adapters::tokio_1::FromTokio::new(tokio::io::stdin());
    let terminal = {
        let line_buf = {
            const BUFSIZE: usize = 128;
            static STATIC_CELL: StaticCell<[u8; BUFSIZE]> = StaticCell::new();
            STATIC_CELL.init([0u8; BUFSIZE])
        };
        let history_buf = {
            const BUFSIZE: usize = 1024;
            static STATIC_CELL: StaticCell<[u8; BUFSIZE]> = StaticCell::new();
            STATIC_CELL.init([0u8; BUFSIZE])
        };
        let config = shell::edline::ConsoleConfig::default();
        shell::edline::with_console(
            shell::edline::tag::CharAttrMonoColorDeco, line_buf, history_buf, stdout, config)
    };
    let key_reader = shell::serkey::Reader::new(stdin);
    let mut commands = shell::Commands::new();
    shell::command::add_dummy_commands(&mut commands);
    commands.add("arg", "", async move |context, args| {
        let arg_parser = {
            const ARG_SPECS: &[ArgSpec] = &[
                ArgSpec::new_flag("arg1").description("Argument 1").long("arg1").short("a"),
                ArgSpec::new_flag("arg2").description("Argument 2").long("arg2").short("b"),
                ArgSpec::new_value("arg3").description("Argument 3"),
                ArgSpec::new_value("arg4").description("Argument 4").long("arg4").short("d"),
                ArgSpec::new_value("arg5").description("Argument 5").long("arg5").short("e"),
            ];
            ArgParser::new(ARG_SPECS)
        };
        let mut arg1 = false;
        let mut arg2 = false;
        let mut arg3 = "";
        let mut arg4 = "";
        let mut arg5 = "";
        arg_parser.parse(args, |arg_spec, arg| {
            match arg_spec.name {
                "arg1" => { arg1 = true; }
                "arg2" => { arg2 = true; }
                "arg3" => { arg3 = arg; }
                "arg4" => { arg4 = arg; }
                "arg5" => { arg5 = arg; }
                _ => {}
            }
        });
        context.print(format!("arg1: {}\n", arg1).as_str()).await;
        context.print(format!("arg2: {}\n", arg2).as_str()).await;
        context.print(format!("arg3: {}\n", arg3).as_str()).await;
        context.print(format!("arg4: {}\n", arg4).as_str()).await;
        context.print(format!("arg5: {}\n", arg5).as_str()).await;
    });
    let mut shell = shell::Shell::new(terminal, commands);
    shell.task(key_reader).await;
    crossterm::terminal::disable_raw_mode()?;
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console as wc;
        let handle = wc::GetStdHandle(wc::STD_INPUT_HANDLE);
        wc::SetConsoleMode(handle, mode_saved);
    }
    Ok(())
}
