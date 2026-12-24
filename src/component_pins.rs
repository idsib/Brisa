pub const ENGINE_VERSION: &str = "2026.12.12";
pub const DENO_VERSION: &str = "2.9.10";
pub const MEDIA_VERSION: &str = "9.1-7-gb19b76de55";
pub const MEDIA_TAG: &str = "autobuild-2026-11-30-12-45";

pub struct Pins {
    pub engine_asset: &'static str,
    pub engine: &'static str,
    #[cfg(test)]
    pub previous_engine: &'static str,
    pub deno_asset: &'static str,
    pub deno_zip: &'static str,
    pub deno: &'static str,
    pub media_asset: &'static str,
    pub archive: &'static str,
    pub ffmpeg: &'static str,
    pub ffprobe: &'static str,
}

#[cfg(windows)]
pub const PLATFORM: Pins = Pins {
    engine_asset: "yt-dlp.exe",
    engine: "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
    #[cfg(test)]
    previous_engine: "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5",
    deno_asset: "x86_64-pc-windows-msvc",
    deno_zip: "a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d",
    deno: "428008ea031e5de664a50d321e1f628bde45d6d40d333e861868b1af412340b2",
    media_asset: "win64-gpl-9.1.zip",
    archive: "9eed0a1d7afe36f2ecb44c03104a545c62ef87cc017f7d862ea18bffe0204a14",
    ffmpeg: "943fb4f3be0e00b59b266dcc29c9936334d8e562215a55019525e5ce42f1ae99",
    ffprobe: "fc3d15f6b984f3e7a1a4bc3cfc32cde6181b11307d4204dc750dba58dcee6463",
};

#[cfg(all(unix, target_arch = "x86_64"))]
pub const PLATFORM: Pins = Pins {
    engine_asset: "yt-dlp_linux",
    engine: "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a",
    #[cfg(test)]
    previous_engine: "babeaad74de6d6457ea026b3934fff8de57e0d65a353d93895957af07c427046",
    deno_asset: "x86_64-unknown-linux-gnu",
    deno_zip: "8ce63c0f2940d01c56d01c24669876398f2308ace98791f0648e882e09cb2b63",
    deno: "33a65bff89cc744cdd766078f37b5076e0b1f3b1b3b0c18d1ef1c0025c0638c2",
    media_asset: "linux64-gpl-9.1.tar.xz",
    archive: "1baa4ab43583a6c9882e7c7e61ed3bf16f8f09254c9a4265d616c30fe1fdf173",
    ffmpeg: "91e5b1045b9cd1f7d5449307f5b10d4a1a149ddd750af1ce1402127463c1c3e2",
    ffprobe: "0a494e9faf6ece4df666acf9668c162748b2e7383f9bad3aabcdea539d51046d",
};

#[cfg(all(unix, target_arch = "aarch64"))]
pub const PLATFORM: Pins = Pins {
    engine_asset: "yt-dlp_linux_aarch64",
    engine: "13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a",
    #[cfg(test)]
    previous_engine: "08f4e51c5b8ed97db1a9ee4b0a30d4865472223f8ebb8684dc343f726e2cac31",
    deno_asset: "aarch64-unknown-linux-gnu",
    deno_zip: "1bd35139f9c0834e9b79d251584109cbe645954262f6378de313dae527d98e2c",
    deno: "a72e11920836981a83b020911a006e95c6c61c68bbb5314f48a48c3312b9fba5",
    media_asset: "linuxarm64-gpl-9.1.tar.xz",
    archive: "4d1269102e02fc809d6564c8c914b955e8210c7cda4a0ae6abaa8601a6388c0f",
    ffmpeg: "05ac1835f102a72a7d58554d0056cb588ee6dd0480c436073d1e24cc311606fd",
    ffprobe: "c1b028f02a1c09b4c2891910c8ad441486fc4236f02b6cfb90a806d19954fb9f",
};
