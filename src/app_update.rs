use crate::settings::Settings;
use base64::Engine as _;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use std::{
    fs,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const API: &str = "https://api.github.com/repos/idsib/Brisa/releases/latest";
const API_LIST: &str = "https://api.github.com/repos/idsib/Brisa/releases?per_page=10";
const ASSETS: &str = "https://github.com/idsib/Brisa/releases/download";
const PUBLIC: &[u8] = include_bytes!("release.pem");
const INVALID: &str = "Firma, versión o contenido no válidos. No se instaló la actualización.";
const IO: &str = "No se pudo instalar. Comprueba el espacio y los permisos de la carpeta.";
const NETWORK: &str = "No se pudo consultar la actualización. Inténtalo más tarde.";
const UNSUPPORTED: &str = "Esta instalación no admite actualizaciones automáticas. Descarga la nueva versión desde GitHub Releases.";
const BUSY: &str = "Otra actualización está en curso.";
const MAX_ASSET: u64 = 220 << 20;
const MAX_META: u64 = 64 << 10;
const MAX_EXTRACT: u64 = 600 << 20;
const MAX_ENTRIES: usize = 20_000;
const IDENTITY: &str = "local.brisa.descargas";

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacIntel,
    MacArm,
    WindowsX64,
    LinuxX64,
    LinuxArm,
}

impl Platform {
    pub fn current() -> Option<Self> {
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        {
            return Some(Self::MacIntel);
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            return Some(Self::MacArm);
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            return Some(Self::WindowsX64);
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            return Some(Self::LinuxX64);
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            return Some(Self::LinuxArm);
        }
        #[allow(unreachable_code)]
        None
    }

    pub fn asset(self) -> &'static str {
        match self {
            Self::MacIntel => "Brisa-macOS-Intel.zip",
            Self::MacArm => "Brisa-macOS-arm64.zip",
            Self::WindowsX64 => "Brisa-Windows-x64-portable.zip",
            Self::LinuxX64 => "Brisa-Linux-x64.AppImage",
            Self::LinuxArm => "Brisa-Linux-arm64.AppImage",
        }
    }
}

fn http() -> Option<reqwest::blocking::Client> {
    static CLIENT: LazyLock<Option<reqwest::blocking::Client>> = LazyLock::new(|| {
        reqwest::blocking::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::limited(5))
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(600))
            .user_agent(concat!("Brisa/", env!("CARGO_PKG_VERSION")))
            .build()
            .ok()
    });
    CLIENT.clone()
}

fn parse_version(v: &str) -> Option<[u32; 3]> {
    let mut out = [0; 3];
    let parts: Vec<_> = v.split('.').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    for (n, p) in parts.iter().enumerate() {
        let value: u32 = p.parse().ok()?;
        if value.to_string() != *p {
            return None;
        }
        out[n] = value;
    }
    Some(out)
}

pub fn is_newer(candidate: &str, current: &str) -> Option<bool> {
    Some(parse_version(candidate)? > parse_version(current)?)
}

fn fetch_bytes_once(url: &str, max: u64) -> Result<Vec<u8>> {
    let client = http().ok_or(NETWORK)?;
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| NETWORK)?;
    let mut bytes = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| NETWORK)?;
    if bytes.len() as u64 > max {
        return Err(INVALID.into());
    }
    Ok(bytes)
}

fn fetch_bytes(url: &str, max: u64) -> Result<Vec<u8>> {
    let mut last = NETWORK.to_string();
    for attempt in 1..=3 {
        match fetch_bytes_once(url, max) {
            Ok(bytes) => return Ok(bytes),
            Err(error) => {
                last = error;
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(350 * attempt));
                }
            }
        }
    }
    Err(last)
}

struct Latest {
    version: String,
    assets: Vec<String>,
}

fn latest_release() -> Result<Latest> {
    static CACHE: LazyLock<Mutex<Option<(Instant, Latest)>>> = LazyLock::new(|| Mutex::new(None));
    if let Ok(cache) = CACHE.lock()
        && let Some((at, latest)) = cache.as_ref()
        && at.elapsed() < Duration::from_secs(60)
    {
        return Ok(Latest {
            version: latest.version.clone(),
            assets: latest.assets.clone(),
        });
    }
    let data: serde_json::Value = match fetch_bytes(API, 1_000_000)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    {
        Some(data) => data,
        None => {
            let list: serde_json::Value =
                serde_json::from_slice(&fetch_bytes(API_LIST, 1_000_000)?)
                    .map_err(|_| INVALID.to_string())?;
            list.as_array()
                .and_then(|releases| {
                    releases.iter().find(|release| {
                        release["draft"].as_bool() != Some(true)
                            && release["prerelease"].as_bool() != Some(true)
                    })
                })
                .cloned()
                .ok_or(INVALID)?
        }
    };
    if data["draft"].as_bool() == Some(true) || data["prerelease"].as_bool() == Some(true) {
        return Err(INVALID.into());
    }
    let version = data["tag_name"]
        .as_str()
        .and_then(|v| v.strip_prefix('v'))
        .ok_or(INVALID)?;
    parse_version(version).ok_or(INVALID)?;
    let assets = data["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| a["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let latest = Latest {
        version: version.to_owned(),
        assets,
    };
    let result = Latest {
        version: latest.version.clone(),
        assets: latest.assets.clone(),
    };
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), latest));
    }
    Ok(result)
}

/// Latest stable release that carries a package for this platform.
pub fn available_version() -> Result<String> {
    let platform = Platform::current().ok_or(UNSUPPORTED)?;
    let latest = latest_release()?;
    if !latest.assets.iter().any(|name| name == platform.asset()) {
        return Err(UNSUPPORTED.into());
    }
    Ok(latest.version)
}

pub fn current_version() -> String {
    #[cfg(target_os = "macos")]
    if let Ok(exe) = std::env::current_exe()
        && let Some(app) = exe.ancestors().nth(3)
        && let Ok(plist) = fs::read_to_string(app.join("Contents/Info.plist"))
        && let Some(version) = plist_string(&plist, "CFBundleShortVersionString")
    {
        return version;
    }
    env!("CARGO_PKG_VERSION").to_owned()
}

fn plist_string(xml: &str, key: &str) -> Option<String> {
    let marker = format!("<key>{key}</key>");
    let rest = xml.split_once(&marker)?.1;
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")? + start;
    Some(rest[start..end].trim().to_owned())
}

fn pem_der(pem: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(pem).ok()?;
    let mut body = String::new();
    let mut inside = false;
    for line in text.lines() {
        if line.contains("BEGIN PUBLIC KEY") {
            inside = true;
        } else if line.contains("END PUBLIC KEY") {
            break;
        } else if inside {
            body.push_str(line.trim());
        }
    }
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

fn der_tlv(input: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (&first, rest) = input.split_first()?;
    if first != tag {
        return None;
    }
    let (&length, mut rest) = rest.split_first()?;
    let length = if length & 0x80 == 0 {
        length as usize
    } else {
        let count = (length & 0x7f) as usize;
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let mut value = 0usize;
        for &byte in &rest[..count] {
            value = (value << 8) | byte as usize;
        }
        rest = &rest[count..];
        value
    };
    if rest.len() < length {
        return None;
    }
    Some((&rest[..length], &rest[length..]))
}

/// Ring expects the PKCS#1 RSAPublicKey; PEM files hold SubjectPublicKeyInfo.
fn rsa_pkcs1(der: &[u8]) -> Option<Vec<u8>> {
    let (sequence, _) = der_tlv(der, 0x30)?;
    let (_, rest) = der_tlv(sequence, 0x30)?;
    let (bits, _) = der_tlv(rest, 0x03)?;
    if bits.first()? != &0 {
        return None;
    }
    Some(bits[1..].to_vec())
}

fn verify_signature(public_pem: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Some(spki) = pem_der(public_pem) else {
        return false;
    };
    let Some(key) = rsa_pkcs1(&spki) else {
        return false;
    };
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key)
        .verify(message, signature)
        .is_ok()
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut sha = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        sha.update(&buffer[..read]);
    }
    Some(hex::encode(sha.finish().as_ref()))
}

fn checksum_for(manifest: &str, name: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name).then(|| hash.to_ascii_lowercase())
    })
}

fn download_once(
    url: &str,
    path: &Path,
    max: u64,
    progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> Result<()> {
    let client = http().ok_or(NETWORK)?;
    let response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| NETWORK)?;
    let total = response.content_length();
    let mut file = fs::File::create(path).map_err(|_| IO)?;
    let mut reader = response.take(max + 1);
    let mut buffer = [0u8; 65536];
    let mut done = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|_| NETWORK)?;
        if read == 0 {
            break;
        }
        done += read as u64;
        if done > max {
            return Err(INVALID.into());
        }
        file.write_all(&buffer[..read]).map_err(|_| IO)?;
        progress(done, total);
    }
    file.sync_all().map_err(|_| IO)?;
    Ok(())
}

fn download(
    url: &str,
    path: &Path,
    max: u64,
    progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> Result<()> {
    let mut last = NETWORK.to_string();
    for attempt in 1..=3 {
        match download_once(url, path, max, progress) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last = error;
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(400 * attempt));
                }
            }
        }
    }
    Err(last)
}

fn fetch_text(url: &str, max: u64) -> Result<String> {
    let bytes = fetch_bytes(url, max)?;
    String::from_utf8(bytes).map_err(|_| INVALID.to_string())
}

/// Download, checksum-verify, signature-verify and report progress for one release asset.
fn fetch_asset(
    version: &str,
    asset: &str,
    dir: &Path,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<PathBuf> {
    let base = format!("{ASSETS}/v{version}");
    let sums = fetch_text(&format!("{base}/SHA256SUMS"), MAX_META)?;
    let expected = checksum_for(&sums, asset).ok_or(INVALID)?;
    let sig = fetch_bytes(&format!("{base}/{asset}.sig"), MAX_META)?;
    if sig.is_empty() {
        return Err(INVALID.into());
    }
    let target = dir.join(asset);
    progress("Descargando actualización… 0%");
    let last = std::sync::atomic::AtomicU64::new(0);
    download(
        &format!("{base}/{asset}"),
        &target,
        MAX_ASSET,
        &|done, total| {
            if let Some(total) = total.filter(|t| *t > 0) {
                let percent = done.min(total) * 100 / total;
                if percent > last.load(std::sync::atomic::Ordering::Relaxed) || done == total {
                    last.store(percent, std::sync::atomic::Ordering::Relaxed);
                    progress(&format!("Descargando actualización… {percent}%"));
                }
            }
        },
    )?;
    progress("Verificando firma…");
    let actual = sha256_file(&target).ok_or(IO)?;
    if actual != expected {
        return Err(INVALID.into());
    }
    let bytes = fs::read(&target).map_err(|_| IO)?;
    if !verify_signature(PUBLIC, &bytes, &sig) {
        return Err(INVALID.into());
    }
    Ok(target)
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<()> {
    let file = fs::File::open(archive).map_err(|_| INVALID)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| INVALID)?;
    if zip.len() > MAX_ENTRIES {
        return Err(INVALID.into());
    }
    let mut total = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|_| INVALID)?;
        let Some(name) = entry.enclosed_name() else {
            return Err(INVALID.into());
        };
        let out = dest.join(&name);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|_| IO)?;
            continue;
        }
        if let Some(mode) = entry.unix_mode()
            && mode & 0o170000 == 0o120000
        {
            return Err(INVALID.into());
        }
        total = total.saturating_add(entry.size());
        if total > MAX_EXTRACT {
            return Err(INVALID.into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|_| IO)?;
        }
        let mut target = fs::File::create(&out).map_err(|_| IO)?;
        io::copy(&mut entry, &mut target).map_err(|_| IO)?;
        let mode = entry.unix_mode().unwrap_or(0o644) & 0o777;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let executable = mode & 0o111 != 0;
            fs::set_permissions(
                &out,
                fs::Permissions::from_mode(if executable { 0o755 } else { 0o644 }),
            )
            .map_err(|_| IO)?;
        }
        #[cfg(not(unix))]
        let _ = mode;
    }
    Ok(())
}

fn validate_bundle(app: &Path, version: &str, check_signing: bool) -> Result<()> {
    let plist = fs::read_to_string(app.join("Contents/Info.plist")).map_err(|_| INVALID)?;
    if plist_string(&plist, "CFBundleIdentifier").as_deref() != Some(IDENTITY)
        || plist_string(&plist, "CFBundleExecutable").as_deref() != Some("Brisa")
        || plist_string(&plist, "CFBundleShortVersionString").as_deref() != Some(version)
    {
        return Err(INVALID.into());
    }
    if !app.join("Contents/MacOS/Brisa").is_file() {
        return Err(INVALID.into());
    }
    #[cfg(target_os = "macos")]
    if check_signing {
        let status = Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict"])
            .arg(app)
            .stdin(Stdio::null())
            .status()
            .map_err(|_| IO)?;
        if !status.success() {
            return Err(INVALID.into());
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = check_signing;
    Ok(())
}

fn validate_directory(dir: &Path, exe: &str) -> Result<()> {
    let file = dir.join(exe);
    if !file.is_file() || file.metadata().map_err(|_| IO)?.len() == 0 {
        return Err(INVALID.into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn swap_bundles(stage: &Path, active: &Path) -> Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let a = CString::new(stage.as_os_str().as_bytes()).map_err(|_| IO)?;
    let b = CString::new(active.as_os_str().as_bytes()).map_err(|_| IO)?;
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(IO.into());
    }
    Ok(())
}

fn sibling(dir: &Path, label: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let parent = dir.parent().unwrap_or(Path::new("."));
    let mut candidate = parent.join(format!(".brisa-{label}-{}-{stamp}", std::process::id()));
    let mut n = 0;
    while candidate.exists() {
        n += 1;
        candidate = parent.join(format!(".brisa-{label}-{}-{stamp}-{n}", std::process::id()));
    }
    candidate
}

/// Move `active` aside and place `stage` at `active`. On error `active` is restored.
fn swap_directory(stage: &Path, active: &Path) -> Result<PathBuf> {
    let backup = sibling(active, "previous");
    fs::rename(active, &backup).map_err(|_| IO)?;
    if fs::rename(stage, active).is_err() {
        let _ = fs::rename(&backup, active);
        return Err(IO.into());
    }
    Ok(backup)
}

/// Transactional per-file replacement used on Windows when the installed directory is active.
fn swap_files(stage: &Path, active: &Path) -> Result<PathBuf> {
    let backup = sibling(active, "previous");
    fs::create_dir_all(&backup).map_err(|_| IO)?;
    let mut moved_in: Vec<PathBuf> = Vec::new();
    let mut moved_out: Vec<PathBuf> = Vec::new();
    let rollback = |moved_in: &[PathBuf], moved_out: &[PathBuf]| {
        for path in moved_in.iter().rev() {
            let name = path.file_name().unwrap();
            let _ = fs::remove_file(active.join(name));
            let _ = fs::rename(backup.join(name), active.join(name));
        }
        for path in moved_out.iter().rev() {
            let name = path.file_name().unwrap();
            let _ = fs::rename(backup.join(name), active.join(name));
        }
        let _ = fs::remove_dir(&backup);
    };
    let entries = fs::read_dir(stage).map_err(|_| IO)?;
    for entry in entries {
        let entry = entry.map_err(|_| IO)?;
        let name = entry.file_name();
        let from = entry.path();
        if !entry.file_type().map_err(|_| IO)?.is_file() {
            rollback(&moved_in, &moved_out);
            return Err(IO.into());
        }
        let target = active.join(&name);
        if target.exists() {
            if fs::rename(&target, backup.join(&name)).is_err() {
                rollback(&moved_in, &moved_out);
                return Err(IO.into());
            }
            moved_out.push(target.clone());
        }
        if fs::rename(&from, &target).is_err() {
            rollback(&moved_in, &moved_out);
            return Err(IO.into());
        }
        moved_in.push(target);
    }
    Ok(backup)
}

fn rollback_directory(active: &Path, backup: &Path, failed: &Path) -> Result<()> {
    let _ = fs::remove_dir_all(failed);
    if fs::rename(backup, active).is_err() {
        return Err(IO.into());
    }
    Ok(())
}

fn rollback_files(active: &Path, backup: &Path, new_files: &[String]) -> Result<()> {
    for name in new_files {
        let _ = fs::remove_file(active.join(name));
    }
    let entries = fs::read_dir(backup).map_err(|_| IO)?;
    for entry in entries {
        let entry = entry.map_err(|_| IO)?;
        let _ = fs::rename(entry.path(), active.join(entry.file_name()));
    }
    let _ = fs::remove_dir(backup);
    Ok(())
}

fn stage_dir_in(parent: &Path) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(".brisa-update-")
        .tempdir_in(parent)
        .map_err(|_| IO.to_string())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|_| IO.into())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

fn lock() -> Result<fs::File> {
    let root = Settings::file().with_file_name("Actualizaciones");
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&root)
            .map_err(|_| IO)?;
    }
    #[cfg(not(unix))]
    fs::create_dir_all(&root).map_err(|_| IO)?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("lock"))
        .map_err(|_| IO)?;
    file.try_lock().map_err(|_| BUSY.to_string())?;
    Ok(file)
}

pub fn check() -> Result<Option<String>> {
    let latest = available_version()?;
    let current = current_version();
    Ok(is_newer(&latest, &current)
        .unwrap_or(false)
        .then_some(latest))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TargetKind {
    MacBundle,
    WindowsDirectory,
    AppImage,
}

fn install_target() -> Option<(PathBuf, TargetKind)> {
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().ok()?;
        let app = exe.ancestors().nth(3)?;
        if app.extension().is_some_and(|e| e == "app") {
            return Some((app.to_path_buf(), TargetKind::MacBundle));
        }
        return None;
    }
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().ok()?;
        return Some((exe.parent()?.to_path_buf(), TargetKind::WindowsDirectory));
    }
    #[cfg(target_os = "linux")]
    {
        let path = std::env::var_os("APPIMAGE").map(PathBuf::from)?;
        if path.is_file() {
            return Some((path, TargetKind::AppImage));
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

fn install_mac(
    archive: &Path,
    app: &Path,
    version: &str,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<()> {
    let parent = app.parent().ok_or(IO)?;
    let stage = stage_dir_in(parent)?;
    extract_zip(archive, stage.path())?;
    let next = stage.path().join("Brisa.app");
    validate_bundle(&next, version, true)?;
    progress("Instalando actualización…");
    #[cfg(target_os = "macos")]
    {
        swap_bundles(&next, app)?;
        if validate_bundle(app, version, true).is_err() {
            let _ = swap_bundles(&next, app);
            return Err(INVALID.into());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let backup = swap_directory(&next, app)?;
        if validate_bundle(app, version, false).is_err() {
            rollback_directory(app, &backup, &next)?;
            return Err(INVALID.into());
        }
        let _ = fs::remove_dir_all(&backup);
        Ok(())
    }
}

fn install_windows(
    archive: &Path,
    dir: &Path,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<()> {
    let parent = dir.parent().ok_or(IO)?;
    let stage = stage_dir_in(parent)?;
    extract_zip(archive, stage.path())?;
    validate_directory(stage.path(), "Brisa.exe")?;
    progress("Instalando actualización…");
    let backup = swap_files(stage.path(), dir)?;
    if validate_directory(dir, "Brisa.exe").is_err() {
        let names: Vec<String> = fs::read_dir(stage.path())
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        let _ = rollback_files(dir, &backup, &names);
        return Err(INVALID.into());
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

fn install_appimage(
    archive: &Path,
    target: &Path,
    progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<()> {
    let staged = sibling(target, "new");
    fs::copy(archive, &staged).map_err(|_| IO)?;
    make_executable(&staged)?;
    progress("Instalando actualización…");
    let backup = sibling(target, "previous");
    fs::rename(target, &backup).map_err(|_| IO)?;
    if fs::rename(&staged, target).is_err() {
        let _ = fs::rename(&backup, target);
        let _ = fs::remove_file(&staged);
        return Err(IO.into());
    }
    let valid = fs::metadata(target)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);
    if !valid {
        let _ = fs::remove_file(target);
        let _ = fs::rename(&backup, target);
        return Err(INVALID.into());
    }
    let _ = fs::remove_file(&backup);
    Ok(())
}

/// Install `version` from GitHub Releases for the current platform.
pub fn install(version: &str, progress: &(dyn Fn(&str) + Send + Sync)) -> Result<String> {
    let platform = Platform::current().ok_or(UNSUPPORTED)?;
    parse_version(version).ok_or(INVALID)?;
    let (target, kind) = install_target().ok_or(UNSUPPORTED)?;
    let _lock = lock()?;
    let current = current_version();
    if is_newer(version, &current) != Some(true) {
        return Err(INVALID.into());
    }
    if kind == TargetKind::MacBundle {
        validate_bundle(&target, &current, false)?;
    }
    let parent = target.parent().ok_or(IO)?;
    let work = tempfile::Builder::new()
        .prefix(".brisa-download-")
        .tempdir_in(parent)
        .map_err(|_| IO)?;
    let archive = fetch_asset(version, platform.asset(), work.path(), progress)?;
    match kind {
        TargetKind::MacBundle => install_mac(&archive, &target, version, progress)?,
        TargetKind::WindowsDirectory => install_windows(&archive, &target, progress)?,
        TargetKind::AppImage => install_appimage(&archive, &target, progress)?,
    }
    Ok(format!(
        "Brisa {version} instalada. Cierra y vuelve a abrir Brisa."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/update")
            .join(name)
    }

    #[test]
    fn release_identity_matches_the_approved_anchor() {
        let actual = hex::encode(ring::digest::digest(&ring::digest::SHA256, PUBLIC).as_ref());
        let expected = include_str!("release.sha256").trim();
        assert_eq!(actual, expected, "release signing identity changed");
    }

    #[test]
    fn version_order_rejects_malformed_tags() {
        assert_eq!(is_newer("1.12.0", "1.11.3"), Some(true));
        assert_eq!(is_newer("1.11.3", "1.11.3"), Some(false));
        assert_eq!(is_newer("1.2", "1.2.0"), Some(false));
        assert_eq!(is_newer("1.10.0", "1.9.9"), Some(true));
        assert_eq!(is_newer("01.2", "1.1"), None);
        assert_eq!(is_newer("1.2.3.4", "1.2.3"), None);
        assert_eq!(is_newer("v1.2.3", "1.2.2"), None);
    }

    #[test]
    fn platform_assets_match_release_names() {
        assert_eq!(Platform::MacIntel.asset(), "Brisa-macOS-Intel.zip");
        assert_eq!(Platform::MacArm.asset(), "Brisa-macOS-arm64.zip");
        assert_eq!(
            Platform::WindowsX64.asset(),
            "Brisa-Windows-x64-portable.zip"
        );
        assert_eq!(Platform::LinuxX64.asset(), "Brisa-Linux-x64.AppImage");
        assert_eq!(Platform::LinuxArm.asset(), "Brisa-Linux-arm64.AppImage");
    }

    #[test]
    fn verifies_rsa_signatures_and_rejects_tampering() {
        let pem = fs::read(fixture("test-public.pem")).unwrap();
        let message = fs::read(fixture("direct.txt")).unwrap();
        let signature = fs::read(fixture("direct.txt.sig")).unwrap();
        assert!(verify_signature(&pem, &message, &signature));
        let mut tampered = message.clone();
        tampered[0] ^= 1;
        assert!(!verify_signature(&pem, &tampered, &signature));
        let mut bad_sig = signature.clone();
        bad_sig[0] ^= 1;
        assert!(!verify_signature(&pem, &message, &bad_sig));
        assert!(!verify_signature(PUBLIC, &message, &signature));
    }

    #[test]
    fn parses_checksum_manifest() {
        let sums = fs::read_to_string(fixture("sums.txt")).unwrap();
        let mac = sha256_file(&fixture("mac.zip")).unwrap();
        assert_eq!(
            checksum_for(&sums, "mac.zip").as_deref(),
            Some(mac.as_str())
        );
        assert_eq!(checksum_for(&sums, "missing.zip"), None);
        assert_eq!(
            checksum_for("deadbeef  *a.zip\n", "a.zip").as_deref(),
            Some("deadbeef")
        );
    }

    #[test]
    fn plist_reader_extracts_bundle_values() {
        let plist = fs::read_to_string(fixture("mac.zip")).unwrap_or_default();
        let _ = plist;
        let tmp = tempfile::tempdir().unwrap();
        extract_zip(&fixture("mac.zip"), tmp.path()).unwrap();
        let xml = fs::read_to_string(tmp.path().join("Brisa.app/Contents/Info.plist")).unwrap();
        assert_eq!(
            plist_string(&xml, "CFBundleIdentifier").as_deref(),
            Some(IDENTITY)
        );
        assert_eq!(
            plist_string(&xml, "CFBundleShortVersionString").as_deref(),
            Some("9.9.9")
        );
        validate_bundle(&tmp.path().join("Brisa.app"), "9.9.9", false).unwrap();
        assert!(validate_bundle(&tmp.path().join("Brisa.app"), "9.9.8", false).is_err());
    }

    #[test]
    fn extracts_zip_safely_and_replaces_bundle_with_rollback() {
        let tmp = tempfile::tempdir().unwrap();
        let release = tmp.path().join("Applications");
        fs::create_dir_all(release.join("Brisa.app/Contents/MacOS")).unwrap();
        fs::write(release.join("Brisa.app/Contents/Info.plist"), "old bundle").unwrap();
        fs::write(release.join("Brisa.app/Contents/MacOS/Brisa"), "old").unwrap();

        let stage = stage_dir_in(&release).unwrap();
        extract_zip(&fixture("mac.zip"), stage.path()).unwrap();
        let next = stage.path().join("Brisa.app");
        validate_bundle(&next, "9.9.9", false).unwrap();
        let backup = swap_directory(&next, &release.join("Brisa.app")).unwrap();
        validate_bundle(&release.join("Brisa.app"), "9.9.9", false).unwrap();
        assert!(backup.join("Contents/Info.plist").is_file());
        // Simulate a failed post-install validation and roll it back.
        fs::write(release.join("Brisa.app/Contents/Info.plist"), "corrupt").unwrap();
        assert!(validate_bundle(&release.join("Brisa.app"), "9.9.9", false).is_err());
        let failed = release.join("failed");
        fs::rename(release.join("Brisa.app"), &failed).unwrap();
        rollback_directory(&release.join("Brisa.app"), &backup, &failed).unwrap();
        assert_eq!(
            fs::read_to_string(release.join("Brisa.app/Contents/Info.plist")).unwrap(),
            "old bundle"
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn swaps_bundles_atomically_on_macos() {
        let tmp = tempfile::tempdir().unwrap();
        let active = tmp.path().join("Brisa.app");
        fs::create_dir_all(active.join("Contents")).unwrap();
        fs::write(active.join("Contents/Info.plist"), "old").unwrap();
        let stage = tmp.path().join("stage");
        fs::create_dir_all(stage.join("Brisa.app/Contents")).unwrap();
        fs::write(stage.join("Brisa.app/Contents/Info.plist"), "new").unwrap();
        swap_bundles(&stage.join("Brisa.app"), &active).unwrap();
        assert_eq!(
            fs::read_to_string(active.join("Contents/Info.plist")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(stage.join("Brisa.app/Contents/Info.plist")).unwrap(),
            "old"
        );
        // Fail validation after the swap, then swap back to recover the old bundle.
        assert!(validate_bundle(&active, "9.9.9", false).is_err());
        swap_bundles(&stage.join("Brisa.app"), &active).unwrap();
        assert_eq!(
            fs::read_to_string(active.join("Contents/Info.plist")).unwrap(),
            "old"
        );
    }

    #[test]
    fn replaces_windows_files_transactionally_and_rolls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let active = tmp.path().join("Brisa");
        fs::create_dir_all(&active).unwrap();
        fs::write(active.join("Brisa.exe"), b"old exe").unwrap();
        fs::write(active.join("Brisa.txt"), b"old txt").unwrap();
        let stage = tmp.path().join("stage");
        fs::create_dir_all(&stage).unwrap();
        extract_zip(&fixture("win.zip"), &stage).unwrap();
        validate_directory(&stage, "Brisa.exe").unwrap();

        let backup = swap_files(&stage, &active).unwrap();
        validate_directory(&active, "Brisa.exe").unwrap();
        assert_eq!(
            fs::read(active.join("Brisa.exe")).unwrap(),
            b"MZ fake test executable 1.12.0"
        );
        // Simulate failure after replacing, then restore the old version from backup.
        fs::remove_file(active.join("Brisa.exe")).unwrap();
        rollback_files(&active, &backup, &["Brisa.exe".into(), "Brisa.txt".into()]).unwrap();
        assert_eq!(fs::read(active.join("Brisa.exe")).unwrap(), b"old exe");
        assert_eq!(fs::read(active.join("Brisa.txt")).unwrap(), b"old txt");
    }

    #[test]
    fn replaces_appimage_and_rolls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("Brisa-Linux-x64.AppImage");
        fs::write(&target, b"old appimage").unwrap();
        let archive = tmp.path().join("download.AppImage");
        fs::write(&archive, b"new appimage bytes").unwrap();
        install_appimage(&archive, &target, &|_| {}).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new appimage bytes");
        let backups: Vec<_> = fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("previous"))
            .collect();
        assert!(backups.is_empty());

        // Fail after moving the current file away: the old file must return.
        let staged = sibling(&target, "new");
        fs::write(&staged, b"broken").unwrap();
        let backup = sibling(&target, "previous");
        fs::rename(&target, &backup).unwrap();
        assert!(fs::rename(tmp.path().join("missing"), &target).is_err());
        fs::rename(&backup, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new appimage bytes");
    }

    #[test]
    fn native_update_check_reports_a_latest_release() {
        if std::env::var_os("BRISA_NETWORK_TESTS").is_none() {
            return;
        }
        let version = available_version().unwrap();
        assert!(parse_version(&version).is_some());
        assert_eq!(is_newer(&version, "0.0.1"), Some(true));
        let current = current_version();
        assert!(parse_version(&current).is_some());
        println!("latest={version} current={current}");
    }

    #[test]
    fn native_release_asset_matches_checksum_and_signature() {
        if std::env::var_os("BRISA_NETWORK_TESTS").is_none() {
            return;
        }
        let version = available_version().unwrap();
        let platform = Platform::current().unwrap();
        let asset = platform.asset();
        let base = format!("{ASSETS}/v{version}");
        let sums = fetch_text(&format!("{base}/SHA256SUMS"), MAX_META).unwrap();
        let expected = checksum_for(&sums, asset).unwrap();
        let sig = fetch_bytes(&format!("{base}/{asset}.sig"), MAX_META).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(asset);
        download(&format!("{base}/{asset}"), &path, MAX_ASSET, &|_, _| {}).unwrap();
        assert_eq!(sha256_file(&path).unwrap(), expected);
        assert!(verify_signature(PUBLIC, &fs::read(&path).unwrap(), &sig));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn native_signed_bundle_round_trip() {
        let Ok(zip) = std::env::var("BRISA_TEST_MAC_ZIP") else {
            return;
        };
        let version = env!("CARGO_PKG_VERSION");
        let tmp = tempfile::tempdir().unwrap();
        let release = tmp.path().join("Applications");
        let old = release.join("Brisa.app");
        fs::create_dir_all(old.join("Contents/MacOS")).unwrap();
        fs::write(old.join("Contents/Info.plist"), "old").unwrap();
        let stage = stage_dir_in(&release).unwrap();
        extract_zip(Path::new(&zip), stage.path()).unwrap();
        let next = stage.path().join("Brisa.app");
        validate_bundle(&next, version, true).unwrap();
        swap_bundles(&next, &old).unwrap();
        validate_bundle(&old, version, true).unwrap();
        swap_bundles(&next, &old).unwrap();
        assert_eq!(
            fs::read_to_string(old.join("Contents/Info.plist")).unwrap(),
            "old"
        );
    }

    #[test]
    fn rejects_archive_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let rogue = tmp.path().join("rogue.zip");
        {
            let mut writer = zip::ZipWriter::new(fs::File::create(&rogue).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("../escape.txt", options).unwrap();
            writer.write_all(b"bad").unwrap();
            writer.finish().unwrap();
        }
        let dest = tmp.path().join("dest");
        fs::create_dir_all(&dest).unwrap();
        assert!(extract_zip(&rogue, &dest).is_err());
        assert!(!tmp.path().join("escape.txt").exists());
    }
}
