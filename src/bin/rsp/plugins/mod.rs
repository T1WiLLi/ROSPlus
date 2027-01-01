pub mod notifications;
pub mod popup;
pub mod progress;
// Compile-time registry. All windows use the same lifecycle and input routing.
use crate::core::program::UiApplication;
use ratatui::style::Color;
pub type Launch = std::io::Result<Box<dyn UiApplication>>;
pub struct Entry {
    pub title: &'static str,
    pub keywords: &'static str,
    pub color: Color,
    pub sign: &'static str,
    pub icon: [&'static str; 3],
    pub multiple: bool,
    pub launch: fn() -> Launch,
}
include!(concat!(env!("OUT_DIR"), "/apps.rs"));
pub use app_1::{console, editor};
