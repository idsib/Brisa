use crate::{
    settings::Settings,
    updater::{self, fetch},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

const API: &str = "https://api.github.com/repos/idsib/Brisa/releases/latest";
const ASSETS: &str = "https://github.com/idsib/Brisa/releases/download";
const PUBLIC: &[u8] = include_bytes!("release.pem");
const INVALID: &str = "Firma, versión o contenido no válidos. No se instaló la actualización.";
const IO: &str = "No se pudo instalar. Comprueba el espacio y los permisos de la carpeta.";
const ZIP: &str = "Brisa-macOS-Intel.zip";
const TOOLS: &str = "motores.json";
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

fn success(cmd: &mut Command) -> Result<()> {
    if !cmd.output().map_err(|_| IO)?.status.success() {
        return Err(INVALID);
    }
    Ok(())
}

fn verify(dir: &Path, name: &str) -> Result<()> {
    let key = tempfile::NamedTempFile::new().map_err(|_| IO)?;
    fs::write(key.path(), PUBLIC).map_err(|_| IO)?;
    success(
        Command::new("/usr/bin/openssl")
            .args(["dgst", "-sha256", "-verify"])
            .arg(key.path())
            .arg("-signature")
            .arg(dir.join(format!("{name}.sig")))
            .arg(dir.join(name)),
    )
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
    success(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict"])
            .arg(app),
    )?;
    plist(app, "CFBundleShortVersionString")
}

fn install(app: &Path, version: &str) -> Result<()> {
    let parent = app.parent().ok_or(IO)?;
    let _lock = updater::lock(&Settings::file().with_file_name("Actualizaciones"))?;
    if number(&validate_app(app)?)? >= number(version)? {
        return Err(INVALID);
    }
    let stage = tempfile::tempdir_in(parent).map_err(|_| IO)?;
    let dir = stage.path();
    signed(dir, version, ZIP, 100_000_000)?;
    success(
        Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(dir.join(ZIP))
            .arg(dir),
    )?;
    let next = dir.join("Brisa.app");
    if validate_app(&next)? != version {
        return Err(INVALID);
    }
    updater::swap(&next, app)?;
    if validate_app(app).as_deref() != Ok(version) {
        updater::swap(&next, app)?;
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

#[derive(Deserialize, PartialEq, Debug)]
struct Asset {
    zip: String,
    binary: String,
}
#[derive(Deserialize, PartialEq, Debug)]
struct Catalog {
    ffmpeg: String,
    deno: String,
    files: [Asset; 3],
}
const NAMES: [&str; 3] = ["ffmpeg", "ffprobe", "deno"];

pub(crate) fn check(path: &Path, digest: &str) -> Result<()> {
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(INVALID);
    }
    let mut hash = Sha256::new();
    let mut file = fs::File::open(path).map_err(|_| IO)?;
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|_| IO)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if hex::encode(hash.finalize()) != digest {
        return Err(INVALID);
    }
    Ok(())
}

fn catalog(dir: &Path) -> Result<Catalog> {
    verify(dir, TOOLS)?;
    let c: Catalog =
        serde_json::from_slice(&fs::read(dir.join(TOOLS)).map_err(|_| IO)?).map_err(|_| INVALID)?;
    if number(&c.ffmpeg)? < number("9.1")? || number(&c.deno)? < number("2.9.10")? {
        return Err(INVALID);
    }
    Ok(c)
}
fn validate(dir: &Path, c: &Catalog) -> Result<()> {
    for (i, name) in NAMES.iter().enumerate() {
        check(&dir.join(name), &c.files[i].binary)?
    }
    Ok(())
}
fn root() -> PathBuf {
    Settings::file().with_file_name("Herramientas")
}
pub fn ready() -> bool {
    root().join("Activo/motores.json").is_file() && updater::directory().join("Activo").is_dir()
}
pub fn active() -> Result<(fs::File, PathBuf)> {
    let root = root();
    let guard =
        updater::usage(&root, false).map_err(|_| "Instala los componentes en Actualizaciones.")?;
    let dir = root.join("Activo");
    validate(&dir, &catalog(&dir)?)?;
    Ok((guard, dir))
}

pub fn tool(dir: &Path, name: &str) -> Result<PathBuf> {
    if !NAMES.contains(&name) {
        return Err(INVALID);
    }
    Ok(dir.join(name))
}

pub fn tools(install_now: bool) -> Result<String> {
    let root = root();
    let _lock = updater::lock(&root)?;
    let stage = tempfile::tempdir_in(&root).map_err(|_| IO)?;
    let dir = stage.path();
    signed(dir, &latest()?, TOOLS, 16384)?;
    let c = catalog(dir)?;
    let active = root.join("Activo");
    let versions = format!("FFmpeg y FFprobe {} · Deno {}", c.ffmpeg, c.deno);
    if active.exists()
        && let Ok(old) = catalog(&active)
    {
        if number(&old.ffmpeg)? > number(&c.ffmpeg)? || number(&old.deno)? > number(&c.deno)? {
            return Err(INVALID);
        }
        if old == c && validate(&active, &old).is_ok() {
            return Ok(format!("{versions} · Al día"));
        }
    }
    if !install_now {
        return Ok(format!("Disponible: {versions}"));
    }
    for (i, name) in NAMES.iter().enumerate() {
        let (url, arg, v) = if *name == "deno" {
            (
                format!(
                    "https://github.com/denoland/deno/releases/download/v{}/deno-x86_64-apple-darwin.zip",
                    c.deno
                ),
                "--version",
                &c.deno,
            )
        } else {
            (
                format!("https://evermeet.cx/ffmpeg/{name}-{}.zip", c.ffmpeg),
                "-version",
                &c.ffmpeg,
            )
        };
        let zip = dir.join("download.zip");
        fetch(&url, &zip, 180_000_000)?;
        check(&zip, &c.files[i].zip)?;
        success(
            Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(&zip)
                .arg(dir),
        )?;
        fs::remove_file(zip).map_err(|_| IO)?;
        let bin = dir.join(name);
        check(&bin, &c.files[i].binary)?;
        let out = Command::new(bin).arg(arg).output().map_err(|_| IO)?;
        let text = String::from_utf8_lossy(&out.stdout);
        let reported = text
            .split_whitespace()
            .nth(if i == 2 { 1 } else { 2 })
            .unwrap_or("")
            .split('-')
            .next();
        if !out.status.success() || reported != Some(v.as_str()) {
            return Err(INVALID);
        }
    }
    validate(dir, &c)?;
    updater::activate(&root, &stage)?;
    Ok(format!("{versions} · Instalados"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(number("1.10").unwrap() > number("1.9.9").unwrap());
        for bad in ["", "-1.0", "1.3-beta", "1.03", "../1.3", "1.3.0.0"] {
            assert!(number(bad).is_err())
        }
    }
    #[test]
    #[ignore]
    fn published() {
        let path = PathBuf::from(std::env::var_os("BRISA_TEST_APP").unwrap());
        assert!(path.starts_with(std::env::var_os("HOME").unwrap()));
        assert_eq!(validate_app(&path).unwrap(), "1.2");
        println!("{}", application(&path, false).unwrap());
        println!("{}", application(&path, true).unwrap());
        assert_eq!(validate_app(&path).unwrap(), "1.3");
        assert!(application(&path, true).unwrap().contains("al día"));
        println!("{}", tools(true).unwrap());
        println!(
            "{}",
            updater::run(&path.join("Contents/Resources/bin"), updater::Mode::Install).unwrap()
        );
        let (_guard, dir) = active().unwrap();
        assert!(updater::selected(&path.join("Contents/Resources/bin")).is_some());
        let tmp = tempfile::tempdir().unwrap();
        fs::copy(dir.join(TOOLS), tmp.path().join(TOOLS)).unwrap();
        fs::copy(
            dir.join("motores.json.sig"),
            tmp.path().join("motores.json.sig"),
        )
        .unwrap();
        assert!(catalog(tmp.path()).is_ok());
        fs::write(tmp.path().join(TOOLS), b"{}").unwrap();
        assert!(verify(tmp.path(), TOOLS).is_err());
    }
}
