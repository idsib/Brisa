use crate::settings::Settings;
use std::{
    ffi::CString,
    fs,
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt},
    path::Path,
    process::{Command, Stdio},
};

const API: &str = "https://api.github.com/repos/idsib/Brisa/releases/latest";
const ASSETS: &str = "https://github.com/idsib/Brisa/releases/download";
const PUBLIC: &[u8] = include_bytes!("release.pem");
const INVALID: &str = "Firma, versión o contenido no válidos. No se instaló la actualización.";
const IO: &str = "No se pudo instalar. Comprueba el espacio y los permisos de la carpeta.";
const ZIP: &str = "Brisa-macOS-Intel.zip";
type Result<T> = std::result::Result<T, &'static str>;

fn number(v: &str) -> Result<[u32; 3]> {
    let mut out = [0; 3];
    let parts: Vec<_> = v.split('.').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(INVALID);
    }
    for (n, p) in parts.iter().enumerate() {
        out[n] = p.parse().map_err(|_| INVALID)?;
        if out[n].to_string() != *p {
            return Err(INVALID);
        }
    }
    Ok(out)
}

fn fetch(url: &str, path: &Path, max: u64) -> Result<()> {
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
        .map_err(|_| INVALID)?;
    if !ok.success() {
        return Err(INVALID);
    }
    Ok(())
}

fn latest() -> Result<String> {
    let tmp = tempfile::tempdir().map_err(|_| IO)?;
    let info = tmp.path().join("release");
    fetch(API, &info, 1_000_000)?;
    let data: serde_json::Value =
        serde_json::from_slice(&fs::read(info).map_err(|_| IO)?).map_err(|_| INVALID)?;
    let version = data["tag_name"]
        .as_str()
        .and_then(|v| v.strip_prefix('v'))
        .ok_or(INVALID)?;
    number(version)?;
    Ok(version.into())
}

fn verify(dir: &Path, name: &str) -> Result<()> {
    let key = tempfile::NamedTempFile::new().map_err(|_| IO)?;
    fs::write(key.path(), PUBLIC).map_err(|_| IO)?;
    if !Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(key.path())
        .arg("-signature")
        .arg(dir.join(format!("{name}.sig")))
        .arg(dir.join(name))
        .status()
        .map_err(|_| IO)?
        .success()
    {
        return Err(INVALID);
    }
    Ok(())
}

fn signed(dir: &Path, version: &str, name: &str, max: u64) -> Result<()> {
    let url = format!("{ASSETS}/v{version}/{name}");
    fetch(
        &format!("{url}.sig"),
        &dir.join(format!("{name}.sig")),
        4096,
    )?;
    fetch(&url, &dir.join(name), max)?;
    verify(dir, name)
}

fn plist(app: &Path, key: &str) -> Result<String> {
    let res = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .map_err(|_| IO)?;
    if !res.status.success() {
        return Err(INVALID);
    }
    Ok(String::from_utf8(res.stdout)
        .map_err(|_| INVALID)?
        .trim()
        .into())
}

fn validate_app(app: &Path) -> Result<String> {
    if plist(app, "CFBundleIdentifier")? != "local.brisa.descargas"
        || plist(app, "CFBundleExecutable")? != "Brisa"
    {
        return Err(INVALID);
    }
    if !Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(app)
        .status()
        .map_err(|_| IO)?
        .success()
    {
        return Err(INVALID);
    }
    plist(app, "CFBundleShortVersionString")
}

fn lock(root: &Path) -> Result<fs::File> {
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
    file.try_lock().map_err(|_| INVALID)?;
    Ok(file)
}

fn swap(stage: &Path, active: &Path) -> Result<()> {
    let a = CString::new(stage.as_os_str().as_bytes()).map_err(|_| IO)?;
    let b = CString::new(active.as_os_str().as_bytes()).map_err(|_| IO)?;
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(IO);
    }
    Ok(())
}

fn install(app: &Path, version: &str) -> Result<()> {
    let parent = app.parent().ok_or(IO)?;
    let _lock = lock(&Settings::file().with_file_name("Actualizaciones"))?;
    if number(&validate_app(app)?)? >= number(version)? {
        return Err(INVALID);
    }
    let stage = tempfile::tempdir_in(parent).map_err(|_| IO)?;
    let dir = stage.path();
    signed(dir, version, ZIP, 100_000_000)?;
    if !Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(dir.join(ZIP))
        .arg(dir)
        .status()
        .map_err(|_| IO)?
        .success()
    {
        return Err(INVALID);
    }
    let next = dir.join("Brisa.app");
    if validate_app(&next)? != version {
        return Err(INVALID);
    }
    swap(&next, app)?;
    if validate_app(app).as_deref() != Ok(version) {
        swap(&next, app)?;
        return Err(INVALID);
    }
    Ok(())
}

pub fn application(app: &Path, install_now: bool) -> Result<String> {
    let latest = latest()?;
    let current = plist(app, "CFBundleShortVersionString")?;
    if number(&latest)? <= number(&current)? {
        return Ok(format!("Brisa {current} está al día."));
    }
    if !install_now {
        return Ok(format!("Disponible: Brisa {latest} · Instalada: {current}"));
    }
    install(app, &latest)?;
    Ok(format!(
        "Brisa {latest} instalada. Cierra y vuelve a abrir Brisa."
    ))
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    #[test]
    fn release_identity_matches_the_approved_anchor() {
        let actual = hex::encode(Sha256::digest(super::PUBLIC));
        let expected = include_str!("release.sha256").trim();
        assert_eq!(actual, expected, "release signing identity changed");
    }
}
