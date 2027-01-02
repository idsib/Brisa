#[cfg(target_os = "macos")]
fn icon_image(index: usize) -> Option<objc2::rc::Retained<objc2_app_kit::NSImage>> {
    use objc2::AnyThread;
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSData;

    let bytes: &'static [u8] = match index {
        1 => include_bytes!("../icons/icon-claro.png"),
        2 => include_bytes!("../icons/icon-oscuro.png"),
        3 => include_bytes!("../icons/icon-monocromo.png"),
        _ => include_bytes!("../icons/icon-azul.png"),
    };
    let data = NSData::with_bytes(bytes);
    NSImage::initWithData(NSImage::alloc(), &data)
}

#[cfg(target_os = "macos")]
fn bundle_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension().and_then(|ext| ext.to_str()) == Some("app")).then(|| app.to_path_buf())
}

#[cfg(target_os = "macos")]
pub fn apply(index: usize, persist: bool) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSWorkspace, NSWorkspaceIconCreationOptions};
    use objc2_foundation::NSString;

    if index == 0 && !persist {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(image) = icon_image(index) else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    unsafe { app.setApplicationIconImage(Some(&image)) };
    if !persist {
        return;
    }
    if let Some(bundle) = bundle_path() {
        let path = NSString::from_str(&bundle.to_string_lossy());
        let workspace = NSWorkspace::sharedWorkspace();
        workspace.setIcon_forFile_options(
            Some(&image),
            &path,
            NSWorkspaceIconCreationOptions::empty(),
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply(_index: usize, _persist: bool) {}
