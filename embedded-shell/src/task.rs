use crate::{Commands, Env, keycode, serkey};

/// Runs the shell, taking ownership of its command list.
pub async fn task<T: edline::Output>(
    terminal: edline::Terminal<'_, T>,
    mut key_reader: impl keycode::ReadKey,
    commands: Commands<T>,
) {
    let mut env = Env::new(terminal, commands);
    env.terminal().begin().await;
    env.terminal().set_prompt("> ");
    let mut index_command = usize::MAX;
    loop {
        let key = env.terminal().read_key(&mut key_reader).await;
        if let Ok(key) = key {
            if let serkey::Key::CookedCtrl(serkey::Ctrl::C) = key {
                break;
            }
            match env.terminal().process_key(key).await {
                edline::Event::Entered => {
                    env.execute_command().await;
                }
                edline::Event::ReqCompletionFirst => {
                    index_command = usize::MAX;
                    env.req_completion_next(&mut index_command).await;
                }
                edline::Event::ReqCompletionPrev => {
                    env.req_completion_prev(&mut index_command).await;
                }
                edline::Event::ReqCompletionNext => {
                    env.req_completion_next(&mut index_command).await;
                }
                edline::Event::None => {}
            }
        }
    }
}
