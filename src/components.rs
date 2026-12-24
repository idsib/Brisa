#[path = "component_pins.rs"]
mod pins;

use crate::engine::command;
use pins::*;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, BufReader, Read, Seek},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

type Result<T> = std::result::Result<T, &'static str>;
const STORAGE: &str = "No se pudo instalar. Comprueba el espacio y los permisos de la carpeta.";
const NETWORK: &str = "No se pudo descargar la versión oficial. Inténtalo más tarde.";
const INVALID: &str = "No se pudo comprobar el archivo.";
const FAILED: &str = "La prueba del motor falló. No se activó la actualización.";
const BUSY: &str = "Motor en uso. Vuelve a intentarlo al terminar.";
const MISSING: &str = "Instala los componentes en Actualizaciones.";
const MAX_DOWNLOAD: u64 = 256 << 20;
const MAX_BINARY: u64 = 384 << 20;

fn root() -> Result<PathBuf> {
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Brisa"));
    #[cfg(unix)]
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".local/share")))
        .map(|p| p.join("brisa"));
    Ok(base
        .filter(|p| p.is_absolute())
        .ok_or(STORAGE)?
        .join("components"))
}

fn executable(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}

fn verify(mut file: &File, hash: &str, limit: u64) -> Result<()> {
    let size = file.metadata().map_err(|_| INVALID)?.len();
    if size == 0 || size > limit {
        return Err(INVALID);
    }
    let mut sha = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|_| INVALID)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    if hex::encode(sha.finalize()) != hash {
        return Err(INVALID);
    }
    Ok(())
}

fn valid(path: &Path, hash: &str) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o7777 != 0o700 {
            return false;
        }
    }
    meta.is_file() && File::open(path).is_ok_and(|file| verify(&file, hash, MAX_BINARY).is_ok())
}

fn fetch(dir: &Path, asset: &str, hash: &str) -> Result<File> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .user_agent(concat!("Brisa/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| NETWORK)?;
    let response = client
        .get(format!("https://github.com/{asset}"))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| NETWORK)?;
    let mut file = tempfile::tempfile_in(dir).map_err(|_| STORAGE)?;
    if io::copy(&mut response.take(MAX_DOWNLOAD + 1), &mut file).map_err(|_| NETWORK)?
        > MAX_DOWNLOAD
    {
        return Err(INVALID);
    }
    file.rewind().map_err(|_| STORAGE)?;
    verify(&file, hash, MAX_DOWNLOAD)?;
    file.rewind().map_err(|_| STORAGE)?;
    Ok(file)
}

fn write_binary(dir: &Path, name: &str, source: impl Read) -> Result<()> {
    let mut file = File::create_new(executable(dir, name)).map_err(|_| STORAGE)?;
    if io::copy(&mut source.take(MAX_BINARY + 1), &mut file).map_err(|_| STORAGE)? > MAX_BINARY {
        return Err(INVALID);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .map_err(|_| STORAGE)?;
    }
    file.sync_all().map_err(|_| STORAGE)
}

fn unzip(dir: &Path, file: File, prefix: &str, names: &[&str]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| INVALID)?;
    for name in names {
        let path = format!("{prefix}{name}{}", env::consts::EXE_SUFFIX);
        write_binary(dir, name, zip.by_name(&path).map_err(|_| INVALID)?)?;
    }
    Ok(())
}

fn media(dir: &Path) -> Result<()> {
    let asset = format!("ffmpeg-n{MEDIA_VERSION}-{}", PLATFORM.media_asset);
    let file = fetch(
        dir,
        &format!("BtbN/FFmpeg-Builds/releases/download/{MEDIA_TAG}/{asset}"),
        PLATFORM.archive,
    )?;
    #[cfg(windows)]
    return unzip(
        dir,
        file,
        &format!("{}/bin/", asset.trim_end_matches(".zip")),
        &["ffmpeg", "ffprobe"],
    );
    #[cfg(unix)]
    {
        let reader = lzma_rust2::XzReader::new(BufReader::new(file), false);
        let mut tar = tar::Archive::new(reader);
        let prefix = Path::new(asset.trim_end_matches(".tar.xz")).join("bin");
        for entry in tar.entries().map_err(|_| INVALID)? {
            let entry = entry.map_err(|_| INVALID)?;
            if entry.header().entry_type().is_file() {
                for name in ["ffmpeg", "ffprobe"] {
                    if entry.path().map_err(|_| INVALID)? == prefix.join(name) {
                        write_binary(dir, name, entry)?;
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Group {
    Engine {
        version: &'static str,
        hash: &'static str,
    },
    Tools,
}

const ENGINE: Group = Group::Engine {
    version: ENGINE_VERSION,
    hash: PLATFORM.engine,
};
const TOOLS: Group = Group::Tools;

impl Group {
    fn dir(self, root: &Path) -> PathBuf {
        root.join(match self {
            Self::Engine { .. } => "engine",
            Self::Tools => "tools",
        })
    }

    fn files(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Engine { hash, .. } => vec![("yt-dlp", hash)],
            Self::Tools => vec![
                ("ffmpeg", PLATFORM.ffmpeg),
                ("ffprobe", PLATFORM.ffprobe),
                ("deno", PLATFORM.deno),
            ],
        }
    }

    fn valid(self, dir: &Path) -> bool {
        dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            && self
                .files()
                .iter()
                .all(|(name, hash)| valid(&executable(dir, name), hash))
    }

    fn lock(self, root: &Path) -> Result<File> {
        File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.dir(root).with_extension("lock"))
            .map_err(|_| STORAGE)
    }

    fn active(self) -> Result<(File, PathBuf)> {
        let root = root()?;
        let lock = self.lock(&root)?;
        lock.try_lock_shared().map_err(|_| BUSY)?;
        let dir = self.dir(&root);
        if !self.valid(&dir) {
            return Err(MISSING);
        }
        Ok((lock, dir))
    }

    fn stage(self, dir: &Path, old: &Path) -> Result<()> {
        match self {
            Self::Engine { version, hash } => {
                let file = fetch(
                    dir,
                    &format!(
                        "yt-dlp/yt-dlp/releases/download/{version}/{}",
                        PLATFORM.engine_asset
                    ),
                    hash,
                )?;
                write_binary(dir, "yt-dlp", file)?;
            }
            Self::Tools => {
                let deno = executable(old, "deno");
                if valid(&deno, PLATFORM.deno) {
                    write_binary(dir, "deno", File::open(deno).map_err(|_| STORAGE)?)?;
                } else {
                    let file = fetch(
                        dir,
                        &format!(
                            "denoland/deno/releases/download/v{DENO_VERSION}/deno-{}.zip",
                            PLATFORM.deno_asset
                        ),
                        PLATFORM.deno_zip,
                    )?;
                    unzip(dir, file, "", &["deno"])?;
                }
                if valid(&executable(old, "ffmpeg"), PLATFORM.ffmpeg)
                    && valid(&executable(old, "ffprobe"), PLATFORM.ffprobe)
                {
                    for name in ["ffmpeg", "ffprobe"] {
                        write_binary(
                            dir,
                            name,
                            File::open(executable(old, name)).map_err(|_| STORAGE)?,
                        )?;
                    }
                } else {
                    media(dir)?;
                }
            }
        }
        if !self.valid(dir) {
            return Err(INVALID);
        }
        for (name, _) in self.files() {
            let flag = if name.starts_with("ff") {
                "-version"
            } else {
                "--version"
            };
            let mut cmd = command(&executable(dir, name));
            if name == "yt-dlp" {
                cmd.args(["--ignore-config", "--no-plugin-dirs"]);
            }
            let mut child = cmd
                .current_dir(dir)
                .arg(flag)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| FAILED)?;
            let start = std::time::Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(status)) if status.success() => break,
                    Ok(None) if start.elapsed() < Duration::from_secs(30) => {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(FAILED);
                    }
                }
            }
        }
        Ok(())
    }

    fn update(self, root: &Path, install: bool) -> Result<String> {
        let label = match self {
            Self::Engine { version, .. } => format!("yt-dlp {version}"),
            Self::Tools => format!("FFmpeg y FFprobe {MEDIA_VERSION} · Deno {DENO_VERSION}"),
        };
        let current = self.dir(root);
        if self.valid(&current) {
            return Ok(format!("{label} está al día."));
        }
        if !install {
            return Ok(format!("Disponible: {label}"));
        }
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(root).map_err(|_| STORAGE)?;
        let lock = self.lock(root)?;
        lock.try_lock().map_err(|_| BUSY)?;
        if self.valid(&current) {
            return Ok(format!("{label} está al día."));
        }
        let previous = current.with_extension("previous");
        if !current.exists() && previous.exists() {
            fs::rename(&previous, &current).map_err(|_| STORAGE)?;
            if self.valid(&current) {
                return Ok(format!("{label} está al día."));
            }
        }
        let stage = tempfile::tempdir_in(root).map_err(|_| STORAGE)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(stage.path(), fs::Permissions::from_mode(0o700))
                .map_err(|_| STORAGE)?;
        }
        self.stage(stage.path(), &current)?;
        if previous.exists() {
            fs::remove_dir_all(&previous).map_err(|_| STORAGE)?;
        }
        if current.exists() {
            fs::rename(&current, &previous).map_err(|_| STORAGE)?;
        }
        if fs::rename(stage.path(), &current).is_err() {
            let _ = fs::rename(&previous, &current);
            return Err(STORAGE);
        }
        let _ = fs::remove_dir_all(previous);
        Ok(format!("Actualizado: {label}"))
    }
}

pub mod updater {
    use super::*;
    pub const MISSING: &str = "Instala o repara yt-dlp en Actualizaciones.";
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Mode {
        Check,
        Install,
    }
    pub struct Engine {
        _lock: File,
        path: PathBuf,
    }
    impl Engine {
        pub fn path(&self) -> PathBuf {
            self.path.clone()
        }
        pub fn rollback(self) {}
    }
    pub fn selected(_: &Path) -> Option<Engine> {
        let (lock, dir) = ENGINE.active().ok()?;
        Some(Engine {
            _lock: lock,
            path: executable(&dir, "yt-dlp"),
        })
    }
    pub fn run(_: &Path, mode: Mode) -> Result<String> {
        ENGINE.update(&root()?, mode == Mode::Install)
    }
}

pub mod releases {
    use super::*;
    pub fn ready() -> bool {
        root().is_ok_and(|root| {
            [ENGINE, TOOLS].iter().all(|group| {
                let dir = group.dir(&root);
                group
                    .files()
                    .iter()
                    .all(|(name, _)| executable(&dir, name).is_file())
            })
        })
    }
    pub fn active() -> Result<(File, PathBuf)> {
        TOOLS.active()
    }
    pub fn tool(dir: &Path, name: &str) -> Result<PathBuf> {
        let path = executable(dir, name);
        path.is_file().then_some(path).ok_or(MISSING)
    }
    pub fn tools(install: bool) -> Result<String> {
        TOOLS.update(&root()?, install)
    }
    pub fn application(_: &Path, _: bool) -> Result<String> {
        Ok("Brisa se actualiza manualmente desde su distribución oficial.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_or_non_executable_cache_is_not_trusted() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let path = executable(dir, "yt-dlp");
        write_binary(dir, "yt-dlp", &b"abc"[..]).unwrap();
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(valid(&path, hash));
        assert!(!ENGINE.valid(dir));
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            let alias = dir.join("alias");
            symlink(&path, &alias).unwrap();
            assert!(!valid(&alias, hash));
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            assert!(!valid(&path, hash));
        }
        fs::write(path, b"abd").unwrap();
        assert!(
            verify(
                &File::open(executable(dir, "yt-dlp")).unwrap(),
                hash,
                MAX_BINARY
            )
            .is_err()
        );
    }

    #[test]
    fn concurrent_repair_preserves_active_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let lock = ENGINE.lock(root).unwrap();
        lock.try_lock_shared().unwrap();
        assert_eq!(ENGINE.update(root, true), Err(BUSY));
        assert!(
            ENGINE
                .update(root, false)
                .unwrap()
                .starts_with("Disponible: ")
        );
        assert!(!ENGINE.dir(root).exists());
    }

    #[test]
    #[ignore = "Downloads and executes pinned release assets in an isolated native CI profile"]
    fn native_component_upgrade() {
        use std::io::Write;
        let root = root().unwrap();
        let runner = PathBuf::from(env::var_os("RUNNER_TEMP").unwrap());
        assert!(root.starts_with(&runner) && !root.exists());
        let previous = Group::Engine {
            version: "2026.12.06",
            hash: PLATFORM.previous_engine,
        };
        previous.update(&root, true).unwrap();
        assert!(previous.valid(&previous.dir(&root)));
        assert!(updater::selected(&root).is_none());
        updater::run(&root, updater::Mode::Install).unwrap();
        releases::tools(true).unwrap();
        assert!(releases::ready());
        let engine = updater::selected(&root).unwrap();
        let (_lock, dir) = releases::active().unwrap();
        assert!(releases::tools(true).unwrap().ends_with(" está al día."));
        let version = command(&engine.path())
            .args(["--ignore-config", "--no-plugin-dirs", "--version"])
            .output()
            .unwrap();
        assert!(version.status.success());
        assert_eq!(
            String::from_utf8_lossy(&version.stdout).trim(),
            ENGINE_VERSION
        );
        let mut paths = File::options()
            .append(true)
            .open(env::var_os("GITHUB_PATH").unwrap())
            .unwrap();
        writeln!(paths, "{}", dir.display()).unwrap();
        writeln!(paths, "{}", ENGINE.dir(&root).display()).unwrap();
    }
}
