#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod intel_ytdlp;
#[path = "component_pins.rs"]
mod pins;

use crate::engine::command;
use crate::settings::Settings;
use pins::*;
use reqwest::blocking::Client;
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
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
const ACTIVE: &str = "Active";
const PREVIOUS: &str = "Previous";
static USERS: AtomicUsize = AtomicUsize::new(0);

pub struct Guard {
    _file: File,
}

impl Drop for Guard {
    fn drop(&mut self) {
        USERS.fetch_sub(1, Ordering::Release);
    }
}

fn detail(context: &str, message: impl std::fmt::Display) {
    eprintln!("Brisa components: {context}: {message}");
}

fn root() -> PathBuf {
    Settings::file().with_file_name("components")
}

fn shared_client() -> std::result::Result<&'static Client, &'static str> {
    static CLIENT: std::sync::LazyLock<Option<Client>> = std::sync::LazyLock::new(|| {
        Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .user_agent(concat!("Brisa/", env!("CARGO_PKG_VERSION")))
            .build()
            .ok()
    });
    CLIENT.as_ref().ok_or(NETWORK)
}

fn executable(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}

fn archive_entry(entry: &str) -> String {
    format!("{entry}{}", env::consts::EXE_SUFFIX)
}

fn hash(file: &File, limit: u64) -> Result<String> {
    let size = file.metadata().map_err(|_| INVALID)?.len();
    if size == 0 || size > limit {
        return Err(INVALID);
    }
    let mut file = file.try_clone().map_err(|_| INVALID)?;
    file.seek(SeekFrom::Start(0)).map_err(|_| INVALID)?;
    let mut sha = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|_| INVALID)?;
        if count == 0 {
            break;
        }
        sha.update(&buffer[..count]);
    }
    let digest = sha.finish();
    Ok(hex::encode(digest.as_ref()))
}

fn valid(path: &Path, expected: &str) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_BINARY {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o7777 != 0o700 {
            return false;
        }
    }
    File::open(path)
        .ok()
        .and_then(|file| hash(&file, MAX_BINARY).ok())
        .is_some_and(|actual| actual == expected)
}

fn valid_output(dir: &Path, output: &Output) -> bool {
    if !valid(&executable(dir, output.name), output.hash) {
        return false;
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    if output.name == "yt-dlp" {
        return intel_ytdlp::checksum(dir).is_ok_and(|hash| hash == YTDLP_RUNTIME_HASH);
    }
    true
}

fn valid_dir(dir: &Path) -> bool {
    dir.symlink_metadata().is_ok_and(|meta| meta.is_dir())
        && PACKAGES
            .iter()
            .flat_map(|package| package.outputs.iter())
            .all(|output| valid_output(dir, output))
}

fn cheap_ready(dir: &Path) -> bool {
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    if !dir.join(intel_ytdlp::RUNTIME).is_dir() {
        return false;
    }
    dir.is_dir()
        && PACKAGES
            .iter()
            .flat_map(|package| package.outputs.iter())
            .all(|output| executable(dir, output.name).is_file())
}

#[cfg(test)]
fn verify_file(path: &Path, expected: &str, limit: u64) -> Result<()> {
    let file = File::open(path).map_err(|_| INVALID)?;
    let actual = hash(&file, limit)?;
    if actual == expected {
        Ok(())
    } else {
        detail("checksum mismatch", path.display());
        Err(INVALID)
    }
}

fn write_binary(dir: &Path, name: &str, source: impl Read) -> Result<()> {
    let path = executable(dir, name);
    let mut file = File::create_new(&path).map_err(|error| {
        detail("create binary", error);
        STORAGE
    })?;
    let copied = io::copy(&mut source.take(MAX_BINARY + 1), &mut file).map_err(|error| {
        detail("write binary", error);
        STORAGE
    })?;
    if copied > MAX_BINARY {
        detail("binary too large", name);
        return Err(INVALID);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .map_err(|error| {
                detail("permissions", error);
                STORAGE
            })?;
    }
    file.sync_all().map_err(|error| {
        detail("sync binary", error);
        STORAGE
    })
}

fn download(client: &Client, url: &str, path: &Path, expected: &str, limit: u64) -> Result<()> {
    let mut last = String::new();
    for attempt in 1..=3 {
        match attempt_download(client, url, path, expected, limit) {
            Ok(()) => return Ok(()),
            Err(error) => {
                detail(&format!("download attempt {attempt}"), &error);
                last = error;
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(750 * attempt as u64));
                }
            }
        }
    }
    detail("download failed", last);
    Err(NETWORK)
}

fn attempt_download(
    client: &Client,
    url: &str,
    path: &Path,
    expected: &str,
    limit: u64,
) -> std::result::Result<(), String> {
    let response = client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| error.to_string())?;
    let mut file = File::create(path).map_err(|error| error.to_string())?;
    let copied =
        io::copy(&mut response.take(limit + 1), &mut file).map_err(|error| error.to_string())?;
    if copied > limit {
        return Err(format!("download exceeds {limit} bytes"));
    }
    file.sync_all().map_err(|error| error.to_string())?;
    drop(file);
    let actual = hash(&File::open(path).map_err(|error| error.to_string())?, limit)
        .map_err(|_| "downloaded file has invalid size")?;
    if actual != expected {
        return Err(format!("checksum {actual} does not match {expected}"));
    }
    Ok(())
}

fn extract_outputs(package: &Package, archive: &Path, stage: &Path) -> Result<()> {
    match package.compression {
        Compression::Direct => {
            for output in package.outputs {
                write_binary(
                    stage,
                    output.name,
                    File::open(archive).map_err(|error| {
                        detail("open direct binary", error);
                        STORAGE
                    })?,
                )?;
            }
        }
        Compression::Gzip => {
            let file = File::open(archive).map_err(|error| {
                detail("open gzip", error);
                STORAGE
            })?;
            let mut decoder = flate2::read::GzDecoder::new(BufReader::new(file));
            for output in package.outputs {
                if output.name == "ffmpeg" || output.name == "ffprobe" {
                    write_binary(stage, output.name, &mut decoder)?;
                }
            }
        }
        Compression::Zip => {
            let file = File::open(archive).map_err(|error| {
                detail("open zip", error);
                STORAGE
            })?;
            let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|error| {
                detail("read zip", error);
                INVALID
            })?;
            for output in package.outputs {
                #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
                if output.name == "yt-dlp" {
                    intel_ytdlp::extract(&mut zip, stage)?;
                }
                let entry = archive_entry(output.entry);
                let mut member = zip.by_name(&entry).map_err(|error| {
                    detail("find zip entry", format!("{entry}: {error}"));
                    INVALID
                })?;
                write_binary(stage, output.name, &mut member)?;
            }
        }
        Compression::TarXz => {
            let file = File::open(archive).map_err(|error| {
                detail("open xz", error);
                STORAGE
            })?;
            let reader = lzma_rust2::XzReader::new(BufReader::new(file), false);
            let mut tar = tar::Archive::new(reader);
            for entry in tar.entries().map_err(|_| INVALID)? {
                let mut entry = entry.map_err(|_| INVALID)?;
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let path = entry.path().map_err(|_| INVALID)?.into_owned();
                for output in package.outputs {
                    if path == Path::new(&archive_entry(output.entry)) {
                        write_binary(stage, output.name, &mut entry)?;
                    }
                }
            }
        }
    }
    for output in package.outputs {
        if !valid_output(stage, output) {
            detail("verify extracted binary", output.name);
            return Err(INVALID);
        }
    }
    Ok(())
}

fn stage_from_existing(source: &Path, stage: &Path, package: &Package) -> Result<()> {
    for output in package.outputs {
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        if output.name == "yt-dlp" {
            intel_ytdlp::reuse(source, stage)?;
        }
        write_binary(
            stage,
            output.name,
            File::open(executable(source, output.name)).map_err(|error| {
                detail("reuse existing binary", error);
                STORAGE
            })?,
        )?;
    }
    Ok(())
}

fn stage_packages(client: &Client, current: &Path, work: &Path, stage: &Path) -> Result<()> {
    for (index, package) in PACKAGES.iter().enumerate() {
        if package
            .outputs
            .iter()
            .all(|output| valid_output(current, output))
        {
            stage_from_existing(current, stage, package)?;
            continue;
        }
        let archive = work.join(format!("download-{index}"));
        download(
            client,
            package.url,
            &archive,
            package.archive_hash,
            MAX_DOWNLOAD,
        )?;
        extract_outputs(package, &archive, stage)?;
        let _ = fs::remove_file(archive);
    }
    for output in PACKAGES.iter().flat_map(|package| package.outputs.iter()) {
        if !valid_output(stage, output) {
            return Err(INVALID);
        }
    }
    Ok(())
}

fn command_output(path: &Path) -> Result<String> {
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let args: &[&str] = match name {
        "yt-dlp" => &["--ignore-config", "--no-plugin-dirs", "--version"],
        "deno" => &["--version"],
        _ => &["-version"],
    };
    let mut command = command(path);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().map_err(|error| {
        detail("start component", format!("{}: {error}", path.display()));
        FAILED
    })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    detail(
                        "component exit status",
                        format!("{}: {status}", path.display()),
                    );
                    return Err(FAILED);
                }
                let output = child.wait_with_output().map_err(|_| FAILED)?;
                return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
            }
            Ok(None) if start.elapsed() < Duration::from_secs(90) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                detail("component timed out", path.display());
                return Err(FAILED);
            }
        }
    }
}

fn check_version(output: &Output, text: &str) -> bool {
    match output.name {
        "yt-dlp" => text.trim() == output.version,
        "deno" => text
            .lines()
            .next()
            .is_some_and(|line| line.starts_with(&format!("deno {}", output.version))),
        _ => text
            .lines()
            .next()
            .is_some_and(|line| line.contains(output.version)),
    }
}

fn probe_packages(dir: &Path) -> Result<()> {
    for output in PACKAGES.iter().flat_map(|package| package.outputs.iter()) {
        let path = executable(dir, output.name);
        let text = command_output(&path)?;
        if !check_version(output, &text) {
            detail(
                "unexpected version",
                format!("{}: {}", output.name, text.trim()),
            );
            return Err(FAILED);
        }
    }
    Ok(())
}

fn ensure_root(root: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(root).map_err(|error| {
        detail("create component directory", error);
        STORAGE
    })
}

fn lock_file(root: &Path) -> Result<File> {
    ensure_root(root)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("lock"))
        .map_err(|error| {
            detail("open lock", error);
            STORAGE
        })?;
    file.try_lock().map_err(|_| BUSY)?;
    Ok(file)
}

fn shared_file(root: &Path) -> Result<File> {
    ensure_root(root)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("lock"))
        .map_err(|error| {
            detail("open lock", error);
            STORAGE
        })?;
    file.try_lock_shared().map_err(|_| BUSY)?;
    Ok(file)
}

fn labels() -> String {
    let version = |name: &str| {
        PACKAGES
            .iter()
            .flat_map(|package| package.outputs.iter())
            .find(|output| output.name == name)
            .map(|output| output.version)
            .unwrap_or_default()
    };
    format!(
        "yt-dlp {} · FFmpeg y FFprobe {} · Deno {}",
        version("yt-dlp"),
        version("ffmpeg"),
        version("deno")
    )
}

fn install_root(root: &Path, install: bool) -> Result<String> {
    if USERS.load(Ordering::Acquire) > 0 {
        return Err(BUSY);
    }
    let label = labels();
    let current = root.join(ACTIVE);
    let previous = root.join(PREVIOUS);
    if valid_dir(&current) {
        return Ok(format!("{label} está al día."));
    }
    if !install {
        return Ok(format!("Disponible: {label}"));
    }
    let _lock = lock_file(root)?;
    if valid_dir(&current) {
        return Ok(format!("{label} está al día."));
    }
    if !valid_dir(&current) && valid_dir(&previous) {
        if current.exists() {
            let _ = fs::remove_dir_all(&current);
        }
        fs::rename(&previous, &current).map_err(|error| {
            detail("restore previous components", error);
            STORAGE
        })?;
        if valid_dir(&current) {
            probe_packages(&current)?;
            return Ok(format!("Recuperado: {label}"));
        }
    }
    let had_current = current.exists();
    let work = tempfile::tempdir_in(root).map_err(|error| {
        detail("create staging directory", error);
        STORAGE
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700)).map_err(|error| {
            detail("set staging permissions", error);
            STORAGE
        })?;
    }
    let stage = work.path().join("stage");
    fs::create_dir(&stage).map_err(|_| STORAGE)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&stage, fs::Permissions::from_mode(0o700));
    }
    let client = shared_client().map_err(|error| {
        detail("build HTTP client", error);
        NETWORK
    })?;
    stage_packages(client, &current, work.path(), &stage)?;
    probe_packages(&stage)?;
    if previous.exists() {
        fs::remove_dir_all(&previous).map_err(|error| {
            detail("remove previous", error);
            STORAGE
        })?;
    }
    if current.exists() {
        fs::rename(&current, &previous).map_err(|error| {
            detail("stage previous", error);
            STORAGE
        })?;
    }
    if let Err(error) = fs::rename(&stage, &current) {
        detail("activate components", error);
        if previous.exists() && !current.exists() {
            let _ = fs::rename(&previous, &current);
        }
        return Err(STORAGE);
    }
    if !valid_dir(&current) || probe_packages(&current).is_err() {
        let _ = fs::remove_dir_all(&current);
        if previous.exists() {
            let _ = fs::rename(&previous, &current);
        }
        return Err(FAILED);
    }
    let _ = fs::remove_dir_all(&previous);
    Ok(if had_current {
        format!("Actualizado: {label}")
    } else {
        format!("Instalado: {label}")
    })
}

type Stamp = (PathBuf, u64, Option<SystemTime>, u32);

fn tree_stamp(dir: &Path) -> Option<Vec<Stamp>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<Stamp>) -> Option<()> {
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let path = entry.path();
            let meta = path.symlink_metadata().ok()?;
            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::MetadataExt;
                meta.mode()
            };
            #[cfg(not(unix))]
            let mode = 0;
            out.push((
                path.strip_prefix(root).ok()?.to_path_buf(),
                meta.len(),
                meta.modified().ok(),
                mode,
            ));
            if meta.is_dir() {
                walk(root, &path, out)?;
            }
        }
        Some(())
    }
    let mut stamp = Vec::new();
    walk(dir, dir, &mut stamp)?;
    stamp.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Some(stamp)
}

fn valid_dir_cached(dir: &Path) -> bool {
    static CACHE: LazyLock<Mutex<HashMap<PathBuf, Vec<Stamp>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let stamp = tree_stamp(dir);
    if let Some(stamp) = &stamp
        && CACHE
            .lock()
            .ok()
            .is_some_and(|cache| cache.get(dir).is_some_and(|cached| cached == stamp))
    {
        return true;
    }
    let valid = valid_dir(dir);
    if let Ok(mut cache) = CACHE.lock() {
        if valid {
            if let Some(stamp) = stamp {
                cache.insert(dir.to_path_buf(), stamp);
            }
        } else {
            cache.remove(dir);
        }
    }
    valid
}

fn active_dir() -> Result<(Guard, PathBuf)> {
    let root = root();
    if USERS.fetch_add(1, Ordering::AcqRel) > 0 {
        // An update cannot run concurrently with an active download.
    }
    let guard = match shared_file(&root) {
        Ok(file) => file,
        Err(error) => {
            USERS.fetch_sub(1, Ordering::Release);
            return Err(error);
        }
    };
    let dir = root.join(ACTIVE);
    if !valid_dir_cached(&dir) {
        USERS.fetch_sub(1, Ordering::Release);
        return Err(MISSING);
    }
    Ok((Guard { _file: guard }, dir))
}

fn self_test_command(path: &Path, args: &[&str], expected: &str) -> Result<()> {
    let mut child = command(path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            detail("self-test start", format!("{}: {error}", path.display()));
            FAILED
        })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child.wait_with_output().map_err(|_| FAILED)?;
                if !status.success() {
                    detail("self-test exit", format!("{}: {status}", path.display()));
                    return Err(FAILED);
                }
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                if !text.contains(expected) {
                    detail(
                        "self-test output",
                        format!("{}: {}", path.display(), text.trim()),
                    );
                    return Err(FAILED);
                }
                return Ok(());
            }
            Ok(None) if start.elapsed() < Duration::from_secs(90) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(FAILED);
            }
        }
    }
}

pub fn self_test() -> Result<String> {
    let root = root();
    ensure_root(&root)?;
    let first = install_root(&root, true)?;
    let (_guard, dir) = active_dir()?;
    let ytdlp = executable(&dir, "yt-dlp");
    let ffmpeg = executable(&dir, "ffmpeg");
    let ffprobe = executable(&dir, "ffprobe");
    let deno = executable(&dir, "deno");
    self_test_command(
        &ytdlp,
        &["--ignore-config", "--no-plugin-dirs", "--list-extractors"],
        "youtube",
    )?;
    self_test_command(
        &ffmpeg,
        &[
            "-hide_banner",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.05",
            "-f",
            "null",
            "-",
        ],
        "audio:",
    )?;
    self_test_command(&ffprobe, &["-version"], "ffprobe version")?;
    self_test_command(&deno, &["eval", "console.log(6*7)"], "42")?;
    drop(_guard);
    fs::write(&ffmpeg, b"damaged").map_err(|error| {
        detail("self-test damage ffmpeg", error);
        STORAGE
    })?;
    fs::remove_file(&deno).map_err(|error| {
        detail("self-test remove deno", error);
        STORAGE
    })?;
    let repaired = install_root(&root, true)?;
    let (_guard, dir) = active_dir()?;
    probe_packages(&dir)?;
    drop(_guard);
    let idempotent = install_root(&root, true)?;
    if !idempotent.ends_with("está al día.") {
        return Err(FAILED);
    }
    Ok(format!("{first} → {repaired} → {idempotent}"))
}

pub mod updater {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Mode {
        Check,
        Install,
        Restore,
    }

    pub fn run(_: &Path, mode: Mode) -> Result<String> {
        install_root(&root(), mode == Mode::Install)
    }
}

pub mod releases {
    use super::*;

    const REQUIRED: [&str; 4] = ["yt-dlp", "ffmpeg", "ffprobe", "deno"];

    pub fn external_ready() -> bool {
        REQUIRED
            .iter()
            .all(|name| crate::tools::find(name).is_some())
    }

    pub fn ready() -> bool {
        cheap_ready(&root().join(ACTIVE)) || external_ready()
    }

    pub fn active() -> Result<(Guard, PathBuf)> {
        active_dir()
    }

    pub fn tool(dir: &Path, name: &str) -> Result<PathBuf> {
        let path = executable(dir, name);
        if PACKAGES
            .iter()
            .flat_map(|package| package.outputs.iter())
            .any(|output| output.name == name)
            && path.is_file()
        {
            return Ok(path);
        }
        crate::tools::find(name).ok_or(MISSING)
    }

    pub fn tools(install: bool) -> Result<String> {
        if !install && !cheap_ready(&root().join(ACTIVE)) && external_ready() {
            return Ok(
                "Usando yt-dlp, FFmpeg, FFprobe y Deno de PATH o de una ruta portable.".into(),
            );
        }
        install_root(&root(), install)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_or_non_executable_cache_is_not_trusted() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let output = PACKAGES[0].outputs[0];
        let path = executable(dir, output.name);
        write_binary(dir, output.name, &b"abc"[..]).unwrap();
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(valid(&path, hash));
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
        assert!(verify_file(&executable(dir, output.name), hash, MAX_BINARY).is_err());
    }

    #[test]
    fn concurrent_repair_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let lock = lock_file(root).unwrap();
        assert_eq!(install_root(root, true), Err(BUSY));
        let path = root.to_path_buf();
        let other = std::thread::spawn(move || lock_file(&path).is_ok());
        assert!(!other.join().unwrap());
        assert!(!root.join(ACTIVE).exists());
    }

    #[test]
    fn native_component_upgrade() {
        use std::io::Write;
        if !releases::ready() && std::env::var_os("BRISA_COMPONENT_TEST").is_none() {
            return;
        }
        let result = self_test().unwrap();
        println!("{result}");
        if let Some(path) = env::var_os("GITHUB_PATH") {
            let mut paths = File::options().append(true).open(path).unwrap();
            writeln!(paths, "{}", root().join(ACTIVE).display()).unwrap();
        }
    }
}
