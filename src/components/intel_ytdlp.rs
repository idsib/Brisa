use super::{INVALID, Result, STORAGE, ensure_root, hash};
use ring::digest::{Context, SHA256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};

pub(super) const RUNTIME: &str = "_internal";
const MAX_ENTRIES: usize = 192;
const MAX_BYTES: u64 = 128 << 20;

fn write(path: &Path, mode: u32, size: u64, source: impl Read) -> Result<()> {
    ensure_root(path.parent().ok_or(INVALID)?)?;
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|_| STORAGE)?;
    if io::copy(&mut source.take(size + 1), &mut file).map_err(|_| STORAGE)? != size {
        return Err(INVALID);
    }
    file.sync_all().map_err(|_| STORAGE)
}

pub(super) fn extract(zip: &mut zip::ZipArchive<impl Read + Seek>, stage: &Path) -> Result<()> {
    if zip.len() > MAX_ENTRIES + 1 {
        return Err(INVALID);
    }
    let mut remaining = MAX_BYTES;
    for i in 0..zip.len() {
        let member = zip.by_index(i).map_err(|_| INVALID)?;
        if member.name() == "yt-dlp_macos" && member.is_file() {
            continue;
        }
        let name = Path::new(member.name());
        if !name.starts_with(RUNTIME)
            || !name.components().all(|c| matches!(c, Component::Normal(_)))
            || member.is_symlink()
        {
            return Err(INVALID);
        }
        if member.is_dir() {
            ensure_root(&stage.join(name))?;
            continue;
        }
        let mode = member.unix_mode().ok_or(INVALID)?;
        if mode & libc::S_IFMT as u32 != libc::S_IFREG as u32 {
            return Err(INVALID);
        }
        remaining = remaining.checked_sub(member.size()).ok_or(INVALID)?;
        let permissions = if mode & 0o111 != 0 { 0o700 } else { 0o600 };
        write(&stage.join(name), permissions, member.size(), member)?;
    }
    Ok(())
}

fn entries(root: &Path) -> Result<Vec<(PathBuf, fs::Metadata)>> {
    let mut pending = vec![PathBuf::from(RUNTIME)];
    let mut entries = Vec::new();
    let mut remaining = MAX_BYTES;
    while let Some(relative) = pending.pop() {
        let path = root.join(&relative);
        let meta = path.symlink_metadata().map_err(|_| INVALID)?;
        let mode = meta.mode() & 0o7777;
        if meta.is_dir() && mode == 0o700 {
            for child in fs::read_dir(path).map_err(|_| INVALID)? {
                if pending.len() + entries.len() + 1 >= MAX_ENTRIES {
                    return Err(INVALID);
                }
                pending.push(relative.join(child.map_err(|_| INVALID)?.file_name()));
            }
        } else if meta.is_file() && meta.nlink() == 1 && matches!(mode, 0o600 | 0o700) {
            remaining = remaining.checked_sub(meta.len()).ok_or(INVALID)?;
        } else {
            return Err(INVALID);
        }
        entries.push((relative, meta));
    }
    entries.sort_unstable_by(|a, b| a.0.as_os_str().cmp(b.0.as_os_str()));
    Ok(entries)
}

fn open(path: &Path) -> Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|_| INVALID)
}

pub(super) fn checksum(root: &Path) -> Result<String> {
    let mut sha = Context::new(&SHA256);
    for (name, meta) in entries(root)? {
        sha.update(name.as_os_str().as_encoded_bytes());
        if meta.is_dir() {
            sha.update(&[0, b'd']);
            continue;
        }
        sha.update(&[0, if meta.mode() & 0o100 != 0 { b'x' } else { b'f' }]);
        if meta.len() == 0 {
            sha.update(hex::encode(ring::digest::digest(&SHA256, b"").as_ref()).as_bytes());
        } else {
            sha.update(hash(&open(&root.join(name))?, MAX_BYTES)?.as_bytes());
        }
    }
    Ok(hex::encode(sha.finish().as_ref()))
}

pub(super) fn reuse(source: &Path, stage: &Path) -> Result<()> {
    for (name, meta) in entries(source)? {
        let path = stage.join(&name);
        if meta.is_dir() {
            ensure_root(&path)?;
        } else {
            write(
                &path,
                meta.mode() & 0o700,
                meta.len(),
                open(&source.join(name))?,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Cursor, Write},
        os::unix::fs::{PermissionsExt, symlink},
    };
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    fn archive(name: &str, link: bool) -> ZipArchive<Cursor<Vec<u8>>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        zip.start_file("_internal/certifi/py.typed", options)
            .unwrap();
        if link {
            zip.add_symlink(name, "/tmp", options).unwrap();
        } else {
            zip.start_file(name, options.unix_permissions(0o755))
                .unwrap();
            zip.write_all(b"runtime").unwrap();
        }
        ZipArchive::new(zip.finish().unwrap()).unwrap()
    }

    #[test]
    fn runtime_pin_covers_names_permissions_contents_and_extra_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        extract(&mut archive("_internal/Python", false), root).unwrap();
        let pin = "01b19c2bcc55a8ad5e885562eb3937aa588268effa1a50817c3bf5e59a85d62a";
        assert_eq!(checksum(root).unwrap(), pin);
        let copy = tempfile::tempdir().unwrap();
        reuse(root, copy.path()).unwrap();
        assert_eq!(checksum(copy.path()).unwrap(), pin);
        let file = root.join("_internal/Python");
        fs::write(&file, b"changed").unwrap();
        assert_ne!(checksum(root).unwrap(), pin);
        fs::write(&file, b"runtime").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_ne!(checksum(root).unwrap(), pin);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        let extra = root.join("_internal/other");
        fs::write(&extra, b"runtime").unwrap();
        fs::set_permissions(&extra, fs::Permissions::from_mode(0o700)).unwrap();
        assert_ne!(checksum(root).unwrap(), pin);
        fs::remove_file(&file).unwrap();
        assert_ne!(checksum(root).unwrap(), pin);
        symlink(&extra, &file).unwrap();
        assert!(checksum(root).is_err());
        let alias = root.join("alias");
        fs::create_dir(&alias).unwrap();
        symlink(copy.path().join(RUNTIME), alias.join(RUNTIME)).unwrap();
        assert!(checksum(&alias).is_err());
    }

    #[test]
    fn runtime_archive_rejects_escape_and_link_entries() {
        for (name, link) in [
            ("_internal/../outside", false),
            ("_internal-bad/file", false),
            ("_internal/Python", true),
            ("yt-dlp_macos", true),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            assert!(extract(&mut archive(name, link), tmp.path()).is_err());
            assert!(!tmp.path().join("outside").exists());
        }
    }
}
