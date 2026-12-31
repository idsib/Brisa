use std::{
    env,
    path::{Path, PathBuf},
};

fn executable_name(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

pub(crate) fn usable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn resolve_in(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let file = executable_name(name);
    dirs.iter()
        .map(|dir| dir.join(&file))
        .find(|path| usable(path))
}

fn relative_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = env::var_os("BRISA_TOOL_DIR").map(PathBuf::from) {
        dirs.push(dir);
    }
    if let Ok(exe) = env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        dirs.push(exe_dir.to_path_buf());
        dirs.push(exe_dir.join("bin"));
        dirs.push(exe_dir.join("tools"));
        if let Some(contents) = exe_dir.parent() {
            dirs.push(contents.join("Resources"));
            dirs.push(contents.join("Resources/bin"));
            dirs.push(contents.join("bin"));
            dirs.push(contents.join("Frameworks"));
            if let Some(bundle) = contents.parent() {
                dirs.push(bundle.join("bin"));
                dirs.push(bundle.join("tools"));
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        dirs.push(cwd.join("bin"));
        dirs.push(cwd.join("tools"));
    }
    dirs
}

pub(crate) fn find(name: &str) -> Option<PathBuf> {
    let mut dirs = relative_dirs();
    if let Some(path) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&path).filter(|dir| dir.is_absolute()));
    }
    resolve_in(name, &dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_candidates_cover_portable_layouts() {
        let dirs = relative_dirs();
        assert!(dirs.iter().any(|dir| dir.ends_with("bin")));
        assert!(dirs.iter().any(|dir| dir.ends_with("Resources")));
    }

    #[test]
    fn resolution_prefers_earlier_candidates_and_requires_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let name = "brisa-tool-test";
        let file = executable_name(name);
        let one = first.join(&file);
        let two = second.join(&file);
        std::fs::write(&one, b"one").unwrap();
        std::fs::write(&two, b"two").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&one, std::fs::Permissions::from_mode(0o700)).unwrap();
            std::fs::set_permissions(&two, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        assert_eq!(
            resolve_in(name, &[first.clone(), second.clone()]),
            Some(one)
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&second.join(&file), std::fs::Permissions::from_mode(0o600))
                .unwrap();
            assert!(resolve_in(name, &[second]).is_none());
        }
    }
}
