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
        let arg_parser = {
            const ARG_SPECS: &[shell::ArgSpec] = &[
                shell::ArgSpecBuilder::flag("arg1").desc("Argument 1").long("_").short("a").build(),
                shell::ArgSpecBuilder::flag("arg2").desc("Argument 2").long("_").short("b").build(),
                shell::ArgSpecBuilder::value("arg3").desc("Argument 3").long("_").short("c").build(),
                shell::ArgSpecBuilder::value("arg4").desc("Argument 4").long("_").short("d").build(),
                shell::ArgSpecBuilder::value("arg5").desc("Argument 5").build(),
                shell::ArgSpecBuilder::value("arg6").desc("Argument 6").build(),
            ];
            shell::ArgParser::new(ARG_SPECS)
        };
        let mut arg1 = false;
        let mut arg2 = false;
        let mut arg3 = "";
        let mut arg4 = "";
        let mut arg5 = "";
        let mut arg6 = "";
        if let Err(err) = arg_parser.parse(args, |arg_spec, arg| {
            match arg_spec.name() {
                "arg1" => { arg1 = true; }
                "arg2" => { arg2 = true; }
                "arg3" => { arg3 = arg; }
                "arg4" => { arg4 = arg; }
                "arg5" => { arg5 = arg; }
                "arg6" => { arg6 = arg; }
                _ => {}
            }
        }) {
            context.print(format!("Error: {:?}\n", err).as_str()).await;
        } else {
            context.print(format!("arg1: {}\n", arg1).as_str()).await;
            context.print(format!("arg2: {}\n", arg2).as_str()).await;
            context.print(format!("arg3: {}\n", arg3).as_str()).await;
            context.print(format!("arg4: {}\n", arg4).as_str()).await;
            context.print(format!("arg5: {}\n", arg5).as_str()).await;
            context.print(format!("arg6: {}\n", arg6).as_str()).await;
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
