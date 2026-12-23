use crate::engine::find_on_path;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, &'static str>;

#[cfg(target_os = "macos")]
const ENGINE: &str = "Instala o actualiza con: brew install yt-dlp";
#[cfg(target_os = "macos")]
const TOOLS: &str = "Instala o actualiza con: brew install ffmpeg deno";
#[cfg(windows)]
const ENGINE: &str = "Instala o actualiza con: winget install yt-dlp.yt-dlp";
#[cfg(windows)]
const TOOLS: &str = "Instala o actualiza con: winget install Gyan.FFmpeg DenoLand.Deno";
#[cfg(not(any(windows, target_os = "macos")))]
const ENGINE: &str = "Instala o actualiza yt-dlp con tu gestor de paquetes.";
#[cfg(not(any(windows, target_os = "macos")))]
const TOOLS: &str = "Instala o actualiza FFmpeg y Deno con tu gestor de paquetes.";

pub mod updater {
    use super::*;

    pub const MISSING: &str = ENGINE;

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Mode {
        Check,
        Install,
        Restore,
    }

    pub struct Engine(PathBuf);

    impl Engine {
        pub fn path(&self) -> PathBuf {
            self.0.clone()
        }

        pub fn rollback(self) {}
    }

    pub fn selected(_: &Path) -> Option<Engine> {
        find_on_path("yt-dlp").map(Engine)
    }

    pub fn run(bin: &Path, mode: Mode) -> Result<String> {
        if mode == Mode::Restore || selected(bin).is_none() {
            return Err(ENGINE);
        }
        Ok(if mode == Mode::Check {
            "yt-dlp disponible en PATH."
        } else {
            ENGINE
        }
        .into())
    }
}

pub mod releases {
    use super::*;

    pub fn ready() -> bool {
        find_on_path("yt-dlp").is_some() && active().is_ok()
    }

    pub fn active() -> Result<((), PathBuf)> {
        let ffmpeg = find_on_path("ffmpeg").ok_or(TOOLS)?;
        find_on_path("ffprobe").ok_or(TOOLS)?;
        find_on_path("deno").ok_or(TOOLS)?;
        Ok(((), ffmpeg.parent().ok_or(TOOLS)?.to_owned()))
    }

    pub fn tool(_: &Path, name: &str) -> Result<PathBuf> {
        find_on_path(name).ok_or(TOOLS)
    }

    pub fn tools(install_now: bool) -> Result<String> {
        active()?;
        Ok(if install_now {
            TOOLS
        } else {
            "FFmpeg, FFprobe y Deno disponibles en PATH."
        }
        .into())
    }

    pub fn application(_: &Path, _: bool) -> Result<String> {
        Ok("Brisa se actualiza manualmente desde su distribución oficial.".into())
    }
}
