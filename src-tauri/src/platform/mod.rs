#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;

pub mod native {
    #[cfg(target_os = "windows")]
    pub use crate::platform::windows::*;

    #[cfg(target_os = "macos")]
    pub use crate::platform::macos::*;
}
