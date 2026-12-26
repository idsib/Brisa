#[cfg(target_os = "macos")]
pub fn apply(index: usize) {
    use objc2::{AnyThread, ClassType, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let bytes: &'static [u8] = match index {
        1 => include_bytes!("../icons/icon-claro.png"),
        2 => include_bytes!("../icons/icon-oscuro.png"),
        3 => include_bytes!("../icons/icon-monocromo.png"),
        _ => include_bytes!("../icons/icon-azul.png"),
    };
    let data = NSData::with_bytes(bytes);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    unsafe { app.setApplicationIconImage(Some(&image)) };
}

#[cfg(not(target_os = "macos"))]
pub fn apply(_index: usize) {}
