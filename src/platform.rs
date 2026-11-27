//! Comandos externos sem janela de console no Windows.
#[cfg(windows)]
pub use std::os::windows::process::CommandExt;

#[cfg(not(windows))]
pub trait CommandExt {
    fn creation_flags(&mut self, flags: u32) -> &mut Self;
}

#[cfg(not(windows))]
impl CommandExt for std::process::Command {
    fn creation_flags(&mut self, _flags: u32) -> &mut Self { self }
}
