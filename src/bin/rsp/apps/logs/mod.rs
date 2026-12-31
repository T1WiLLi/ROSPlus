use crate::core::{commands::CommandWindow, operations::Operation};
pub fn launch() -> crate::plugins::Launch {
    Ok(CommandWindow::shortcut(&Operation::Logs))
}
