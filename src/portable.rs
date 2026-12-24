#[cfg_attr(
    any(
        all(windows, target_arch = "x86_64"),
        all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    ),
    path = "components.rs"
)]
#[cfg_attr(
    not(any(
        all(windows, target_arch = "x86_64"),
        all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    )),
    path = "system_tools.rs"
)]
mod platform;
pub use platform::{releases, updater};
