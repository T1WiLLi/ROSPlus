use crate::core::{commands::CommandWindow, operations::UPDATES};
pub fn launch() -> crate::plugins::Launch {
    Ok(CommandWindow::menu(UPDATES))
}
