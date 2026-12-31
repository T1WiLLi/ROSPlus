use crate::core::{commands::CommandWindow, operations::MAINTENANCE};
pub fn launch() -> crate::plugins::Launch {
    Ok(CommandWindow::menu(MAINTENANCE))
}
