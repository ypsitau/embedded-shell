use static_cell::StaticCell;
use embedded_shell as shell;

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
    commands.add("arg-parser", "", async move |context, args| {
        #[derive(Debug)]
        struct Args<'a> {
            flag1: bool,
            flag2: bool,
            value1: Option<&'a str>,
            value2: Option<&'a str>,
            arg1: Option<&'a str>,
            arg2: Option<&'a str>,
        }
        impl<'a> Args<'a> {
            fn parse(iter: impl Iterator<Item = &'a str>) -> Result<Self, shell::ArgParserError> {
                let mut args = Self {
                    flag1: false,
                    flag2: false,
                    value1: None,
                    value2: None,
                    arg1: None,
                    arg2: None,
                };
                let arg_parser = {
                    const ARG_SPECS: &[shell::ArgSpec] = &[
                        shell::ArgSpec::opt_flag("flag1").short("f"),
                        shell::ArgSpec::opt_flag("flag2").short("g"),
                        shell::ArgSpec::opt_value("value1").short("v"),
                        shell::ArgSpec::opt_value("value2").short("w"),
                        shell::ArgSpec::arg("arg1"),
                        shell::ArgSpec::arg("arg2"),
                    ];
                    shell::ArgParser::new(ARG_SPECS)
                };
                arg_parser.parse(iter, |arg_spec, value| {
                    match arg_spec.name {
                        "flag1" => args.flag1 = true,
                        "flag2" => args.flag2 = true,
                        "value1" => args.value1 = Some(value),
                        "value2" => args.value2 = Some(value),
                        "arg1" => args.arg1 = Some(value),
                        "arg2" => args.arg2 = Some(value),
                        _ => (),
                    }
                })?;
                Ok(args)
            }
        }
        match Args::parse(args) {
            Ok(parsed_args) => {
                context.print(&format!("Parsed arguments: {:?}\n", parsed_args)).await;
            }
            Err(err) => {
                context.print(&format!("Error parsing arguments: {:?}\n", err)).await;
            }
        }
    });
    let mut sh = shell::Shell::new(terminal, commands);
    sh.task(key_reader).await;
    crossterm::terminal::disable_raw_mode()?;
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console as wc;
        let handle = wc::GetStdHandle(wc::STD_INPUT_HANDLE);
        wc::SetConsoleMode(handle, mode_saved);
    }
    Ok(())
}
