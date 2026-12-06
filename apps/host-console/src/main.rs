use static_cell::StaticCell;
use embedded_shell as sh;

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
    let key_reader = serkey::Reader::new(stdin);
    let config = edline::ConsoleConfig::default();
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
    let terminal = edline::with_console(edline::tag::CharAttrMonoColorDeco, line_buf, history_buf, stdout, config);
    let mut commands = sh::Commands::<_, 128>::new();
    let mut n = 0;
    commands.add("example", "An example command", async |env| {
        env.print("Example command executed\n").await;
    });
    commands.add("print", "Dummy: print text", async move |env| {
        n += 1;
        env.print(format!("Print command executed {} times\n", n).as_str()).await;
        //env.print("Print command executed\n").await;
    });
    commands.add("cd", "Dummy: change directory", async |env| {
        env.print("Change directory command executed\n").await;
    });
    commands.add("dir", "Dummy: list directory contents", async |env| {
        env.print("List directory contents command executed\n").await;
    });
    commands.add("help", "Dummy: show help", async |env| {
        let width = env.commands().max_name_len();
        let mut index = 0;
        while let Some(command) = env.commands().get(index) {
            env.print(format!("{:<width$} {}\n", command.name, command.description).as_str()).await;
            index += 1;
        }
    });
    commands.add("clear", "Dummy: clear the screen", async |env| {
        env.print("Clear screen command executed\n").await;
    });
    commands.add("echo", "Dummy: print arguments", async |env| {
        env.print("Print arguments command executed\n").await;
    });
    commands.add("pwd", "Dummy: show current directory", async |env| {
        env.print("Show current directory command executed\n").await;
    });
    commands.add("cat", "Dummy: display a file", async |env| {
        env.print("Display file command executed\n").await;
    });
    commands.add("mkdir", "Dummy: create a directory", async |env| {
        env.print("Create directory command executed\n").await;
    });
    commands.add("exit", "Dummy: exit the shell", async |env| {
        env.print("Exit shell command executed\n").await;
    });
    sh::task::<_, 128>(terminal, key_reader, commands).await;
    crossterm::terminal::disable_raw_mode()?;
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console as wc;
        let handle = wc::GetStdHandle(wc::STD_INPUT_HANDLE);
        wc::SetConsoleMode(handle, mode_saved);
    }
    Ok(())
}
