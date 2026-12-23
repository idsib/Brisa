use crate::settings::Settings;
use pgp::{
    composed::{Deserializable, DetachedSignature, SignedPublicKey},
    crypto::hash::HashAlgorithm,
};
use sha2::{Digest, Sha256};
use std::{
    ffi::CString,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

const ARCHIVE: &str = "yt-dlp_macos.zip";
const SUMS: &str = "SHA2-256SUMS";
const SIG: &str = "SHA2-256SUMS.sig";
const KEY: &[u8] = include_bytes!("yt-dlp.asc");
const INVALID: &str = "Firma o archivo no válidos. No se instaló nada.";
const IO: &str = "No se pudo guardar el motor en este Mac.";
const NETWORK: &str = "No se pudo descargar la versión oficial. Inténtalo más tarde.";
const TEST: &str = "La prueba del motor falló. No se activó la actualización.";
pub const MISSING: &str = "Instala o repara yt-dlp en Actualizaciones.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Check,
    Install,
    Restore,
}

pub fn directory() -> PathBuf {
    Settings::file().with_file_name("Motor")
}

fn version(raw: &str) -> Result<Vec<u32>> {
    if raw.len() > 24 || !raw.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(TEST);
    }
    let v = raw
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<Vec<u32>, _>>()
        .map_err(|_| TEST)?;
    if !(3..=4).contains(&v.len()) || !(1..=12).contains(&v[1]) || !(1..=31).contains(&v[2]) {
        return Err(TEST);
    }
    Ok(v)
}

fn signed_digest(sums: &[u8], sig: &[u8]) -> Result<String> {
    let (key, _) = SignedPublicKey::from_armor_single(KEY).map_err(|_| INVALID)?;
    let signature = DetachedSignature::from_bytes(sig).map_err(|_| INVALID)?;
    if !matches!(
        signature.signature.hash_alg(),
        Some(HashAlgorithm::Sha256 | HashAlgorithm::Sha384 | HashAlgorithm::Sha512)
    ) {
        return Err(INVALID);
    }
    signature
        .verify(&key.primary_key, sums)
        .map_err(|_| INVALID)?;
    let text = std::str::from_utf8(sums).map_err(|_| INVALID)?;
    let mut matches = text
        .lines()
        .filter_map(|l| l.split_once("  "))
        .filter(|(_, name)| *name == ARCHIVE);
    let (digest, _) = matches.next().ok_or(INVALID)?;
    if matches.next().is_some()
        || digest.len() != 64
        || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(INVALID);
    }
    Ok(digest.to_owned())
}
fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    let m = path.symlink_metadata().map_err(|_| IO)?;
    if !m.is_file() || m.len() > max {
        return Err(INVALID);
    }
    fs::read(path).map_err(|_| IO)
}
fn digest(dir: &Path) -> Result<String> {
    signed_digest(&read(&dir.join(SUMS), 65536)?, &read(&dir.join(SIG), 8192)?)
}

pub(crate) fn fetch(url: &str, path: &Path, max: u64) -> Result<()> {
    let ok = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--fail",
            "--silent",
            "--location",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "12",
            "--max-time",
            "180",
            "--max-filesize",
            &max.to_string(),
            "--output",
        ])
        .arg(path)
        .arg(url)
        .stdin(Stdio::null())
        .status()
        .map_err(|_| NETWORK)?;
    if !ok.success() {
        return Err(NETWORK);
    }
    Ok(())
}

fn probe(exe: &Path, arg: &str) -> Result<String> {
    let out = tempfile::NamedTempFile::new().map_err(|_| IO)?;
    let mut child = Command::new(exe)
        .args(["--ignore-config", "--no-plugin-dirs", "--no-cache-dir", arg])
        .process_group(0)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(out.reopen().map_err(|_| IO)?)
        .spawn()
        .map_err(|_| TEST)?;
    let start = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return Err(TEST);
            }
            let text = fs::read_to_string(out.path()).map_err(|_| TEST)?;
            return Ok(text.trim().to_string());
        }
        if start.elapsed() > Duration::from_secs(60) {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            return Err(TEST);
        }
        thread::sleep(Duration::from_millis(60));
    }
}

pub struct Engine {
    runtime: PathBuf,
    guard: Option<fs::File>,
    pub version: String,
    digest: String,
}
impl Engine {
    pub fn path(&self) -> PathBuf {
        self.runtime.join("yt-dlp_macos")
    }
    fn prepare(root: &Path, dir: &Path) -> Result<Self> {
        let digest = digest(dir)?;
        let work = tempfile::tempdir_in(root).map_err(|_| IO)?;
        let archive = work.path().join(ARCHIVE);
        let src = dir.join(ARCHIVE);
        if !src
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 160_000_000)
        {
            return Err(INVALID);
        }
        fs::copy(src, &archive).map_err(|_| IO)?;
        let mut hash = Sha256::new();
        io::copy(&mut fs::File::open(&archive).map_err(|_| IO)?, &mut hash).map_err(|_| IO)?;
        if format!("{:x}", hash.finalize()) != digest {
            return Err(INVALID);
        }
        let unpack = Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&archive)
            .arg(work.path())
            .status()
            .map_err(|_| TEST)?;
        if !unpack.success() {
            return Err(TEST);
        }
        fs::remove_file(archive).map_err(|_| IO)?;
        let runtime = dir.join("runtime");
        if dir == root.join("Activo") {
            compare(work.path(), &runtime)?;
        } else {
            fs::rename(work.path(), &runtime).map_err(|_| IO)?;
        }
        let mut engine = Self {
            runtime,
            guard: None,
            version: String::new(),
            digest,
        };
        engine.version = probe(&engine.path(), "--version")?;
        version(&engine.version)?;
        Ok(engine)
    }
    pub fn rollback(mut self) {
        drop(self.guard.take());
        let root = directory();
        if let Ok(_guard) = lock(&root)
            && digest(&root.join("Activo")).as_ref() == Ok(&self.digest)
        {
            let _ = deactivate(&root);
        }
    }
}
fn compare(expected: &Path, installed: &Path) -> Result<()> {
    if !installed.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(INVALID);
    }
    if fs::read_dir(expected).map_err(|_| IO)?.count()
        != fs::read_dir(installed).map_err(|_| IO)?.count()
    {
        return Err(INVALID);
    }
    for entry in fs::read_dir(expected).map_err(|_| IO)? {
        let entry = entry.map_err(|_| IO)?;
        let path = installed.join(entry.file_name());
        let ty = entry.file_type().map_err(|_| IO)?;
        if ty.is_dir() {
            compare(&entry.path(), &path)?
        } else if !ty.is_file() || read(&entry.path(), 160_000_000)? != read(&path, 160_000_000)? {
            return Err(INVALID);
        }
    }
    Ok(())
}
pub(crate) fn usage(root: &Path, exclusive: bool) -> Result<fs::File> {
    let guard = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("uso"))
        .map_err(|_| IO)?;
    if exclusive {
        guard.try_lock()
    } else {
        guard.try_lock_shared()
    }
    .map_err(|_| "Motor en uso. Vuelve a intentarlo al terminar.")?;
    Ok(guard)
}
pub(crate) fn lock(root: &Path) -> Result<fs::File> {
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(root)
        .map_err(|_| IO)?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("lock"))
        .map_err(|_| IO)?;
    file.try_lock()
        .map_err(|_| "Otra actualización está en curso.")?;
    Ok(file)
}
fn deactivate(root: &Path) -> Result<()> {
    let _usage = usage(root, true)?;
    let active = root.join("Activo");
    if active.exists() {
        let trash = tempfile::tempdir_in(root).map_err(|_| IO)?;
        fs::rename(active, trash.path().join("anterior")).map_err(|_| IO)?;
    }
    Ok(())
}
pub(crate) fn activate(root: &Path, stage: &TempDir) -> Result<()> {
    let _usage = usage(root, true)?;
    let active = root.join("Activo");
    if !active.exists() {
        return fs::rename(stage.path(), active).map_err(|_| IO);
    }
    swap(stage.path(), &active)
}
pub(crate) fn swap(stage: &Path, active: &Path) -> Result<()> {
    let a = CString::new(stage.as_os_str().as_bytes()).map_err(|_| IO)?;
    let b = CString::new(active.as_os_str().as_bytes()).map_err(|_| IO)?;
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(IO);
    }
    Ok(())
}
fn current(root: &Path, bundled: &str) -> Result<Option<Engine>> {
    let active = root.join("Activo");
    if !active.exists() {
        return Ok(None);
    }
    let engine = Engine::prepare(root, &active)?;
    if version(&engine.version)? < version("2026.12.12")?
        || !bundled.is_empty() && version(&engine.version)? <= version(bundled)?
    {
        return Err(TEST);
    }
    Ok(Some(engine))
}

pub fn selected(bin: &Path) -> Option<Engine> {
    let root = directory();
    if !root.join("Activo").exists() {
        return None;
    }
    let bundled = bundled_version(bin)?;
    let guard = usage(&root, false).ok()?;
    match current(&root, &bundled) {
        Ok(Some(mut engine)) => {
            engine.guard = Some(guard);
            Some(engine)
        }
        Ok(None) => None,
        Err(_) => {
            drop(guard);
            if let Ok(_guard) = lock(&root)
                && current(&root, &bundled).is_err()
            {
                let _ = deactivate(&root);
            }
            None
        }
    }
}

fn update(root: &Path, bundled: &str, mode: Mode) -> Result<String> {
    let _guard = lock(root)?;
    if mode == Mode::Restore {
        deactivate(root)?;
        return Ok(format!("En uso: yt-dlp {bundled} incluido en Brisa."));
    }
    let installed = match current(root, bundled) {
        Ok(Some(engine)) => engine.version,
        Ok(None) => bundled.to_string(),
        Err(_) if mode == Mode::Install => String::new(),
        Err(_) => return Err("Motor no válido. Pulsa «Actualizar ahora» para repararlo."),
    };
    let stage = tempfile::tempdir_in(root).map_err(|_| IO)?;
    let info = stage.path().join("release.json");
    fetch(
        "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest",
        &info,
        1_000_000,
    )?;
    let data: serde_json::Value =
        serde_json::from_slice(&read(&info, 1_000_000)?).map_err(|_| NETWORK)?;
    let latest = data["tag_name"].as_str().ok_or(NETWORK)?;
    let latest_number = version(latest)?;
    if latest_number < version("2026.12.12")? {
        return Err(INVALID);
    }
    if !installed.is_empty() && latest_number <= version(&installed)? {
        return Ok(format!("yt-dlp {installed} está al día."));
    }
    if mode == Mode::Check {
        if installed.is_empty() {
            return Ok(format!("Disponible: yt-dlp {latest} · Sin instalar"));
        }
        return Ok(format!("Disponible: {latest} · Instalado: {installed}"));
    }
    fs::remove_file(info).map_err(|_| IO)?;
    let asset = |name: &str, max| {
        fetch(
            &format!("https://github.com/yt-dlp/yt-dlp/releases/download/{latest}/{name}"),
            &stage.path().join(name),
            max,
        )
    };
    asset(SUMS, 65536)?;
    asset(SIG, 8192)?;
    digest(stage.path())?;
    asset(ARCHIVE, 160_000_000)?;
    let candidate = Engine::prepare(root, stage.path())?;
    if candidate.version != latest {
        return Err(TEST);
    }
    let extractors = probe(&candidate.path(), "--list-extractors")?;
    for name in [
        "youtube",
        "twitter",
        "instagram",
        "facebook",
        "tiktok",
        "soundcloud",
    ] {
        if !extractors.lines().any(|s| s.eq_ignore_ascii_case(name)) {
            return Err(TEST);
        }
    }
    activate(root, &stage)?;
    Ok(format!("Actualizado: yt-dlp {latest} · Firma verificada."))
}

fn bundled_version(bin: &Path) -> Option<String> {
    let path = bin.join("yt-dlp");
    if path.exists() {
        probe(&path, "--version").ok()
    } else {
        Some(String::new())
    }
}
pub fn run(bin: &Path, mode: Mode) -> Result<String> {
    let bundled = bundled_version(bin).ok_or(TEST)?;
    if bundled.is_empty() && mode == Mode::Restore {
        return Err("Esta edición no incluye motor.");
    }
    update(&directory(), &bundled, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_paths() {
        assert!(version("2026.12.12").unwrap() > version("2026.9.10").unwrap());
        for v in [
            "../2026.01.01",
            "2026.04.20/release",
            "2026.00.12",
            "2026.03.30-beta",
        ] {
            assert!(version(v).is_err())
        }
    }
    #[test]
    fn swap_and_restore() {
        let root = tempfile::tempdir().unwrap();
        for text in ["uno", "dos"] {
            let stage = tempfile::tempdir_in(root.path()).unwrap();
            fs::write(stage.path().join("test"), text).unwrap();
            activate(root.path(), &stage).unwrap();
            assert_eq!(
                fs::read_to_string(root.path().join("Activo/test")).unwrap(),
                text
            )
        }
        let in_use = usage(root.path(), false).unwrap();
        assert!(deactivate(root.path()).is_err());
        let candidate = tempfile::tempdir_in(root.path()).unwrap();
        assert!(activate(root.path(), &candidate).is_err());
        assert_eq!(
            fs::read_to_string(root.path().join("Activo/test")).unwrap(),
            "dos"
        );
        drop(in_use);
        deactivate(root.path()).unwrap();
        assert!(!root.path().join("Activo").exists())
    }
    #[test]
    #[ignore = "descarga la versión oficial y prueba una actualización desde un perfil temporal"]
    fn live_update() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let previous = "2025.01.01";
        let check = update(root, previous, Mode::Check).unwrap();
        assert!(check.starts_with("Disponible:"));
        assert!(!root.join("Activo").exists());
        let result = update(root, previous, Mode::Install).unwrap();
        eprintln!("{result}");
        assert!(result.starts_with("Actualizado:"));
        let engine = current(root, previous).unwrap().unwrap();
        assert!(
            update(root, previous, Mode::Install)
                .unwrap()
                .contains("está al día")
        );
        assert!(current(root, &engine.version).is_err());
        let dir = root.join("Activo");
        for name in [SIG, SUMS, ARCHIVE, "runtime/yt-dlp_macos"] {
            let path = dir.join(name);
            let mut bytes = fs::read(&path).unwrap();
            let i = bytes.len() / 2;
            bytes[i] ^= 1;
            fs::write(&path, &bytes).unwrap();
            assert!(current(root, previous).is_err());
            bytes[i] ^= 1;
            fs::write(path, bytes).unwrap();
        }
        update(root, previous, Mode::Restore).unwrap();
        assert!(current(root, previous).unwrap().is_none())
    }
}
