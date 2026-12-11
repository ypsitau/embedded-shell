use crate::{Commands, Env, Shell, keycode, serkey};

/*
/// Runs the shell, taking ownership of its command list.
pub async fn task<T: edline::Output>(
    terminal: edline::Terminal<'_, T>,
    mut key_reader: impl keycode::ReadKey,
    commands: Commands<T>,
) {
    let mut shell = Shell::new(Env::new(terminal, commands));
    shell.env().terminal().begin().await;
    shell.env().terminal().set_prompt("> ");
    let mut index_command = usize::MAX;
    loop {
        let key = shell.env().terminal().read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key {
                break;
            }
            match shell.env().terminal().process_key(key).await {
                edline::Event::Entered => {
                    shell.execute_command().await;
                }
                edline::Event::ReqCompletionFirst => {
                    shell.req_completion_first(&mut index_command).await;
                }
                edline::Event::ReqCompletionPrev => {
                    shell.req_completion_prev(&mut index_command).await;
                }
                edline::Event::ReqCompletionNext => {
                    shell.req_completion_next(&mut index_command).await;
                }
                edline::Event::None => {}
            }
        }
    }
}
*/
