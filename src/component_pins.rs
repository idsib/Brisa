#[derive(Clone, Copy)]
pub enum Compression {
    Direct,
    Gzip,
    Zip,
    TarXz,
}

#[derive(Clone, Copy)]
pub struct Output {
    pub name: &'static str,
    pub entry: &'static str,
    pub hash: &'static str,
    pub version: &'static str,
}

#[derive(Clone, Copy)]
pub struct Package {
    pub url: &'static str,
    pub archive_hash: &'static str,
    pub compression: Compression,
    pub outputs: &'static [Output],
}

const YTDLP_VERSION: &str = "2026.12.12";
const DENO_VERSION: &str = "2.9.10";
const MEDIA_VERSION: &str = "9.1";
const MAC_MEDIA_VERSION: &str = "6.1.1";

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const YTDLP_RUNTIME_HASH: &str =
    "5460ddd24c72a3f5401a2e22d80a0db7ffc035424f5ce1de49448bfcbd3eb269";

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const YTDLP_MAC: Package = Package {
    url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_macos.zip",
    archive_hash: "29148ce37b511c90c7df1972b0c42746b20eef22dfc307224a1364ca3b5e1991",
    compression: Compression::Zip,
    outputs: &[Output {
        name: "yt-dlp",
        entry: "yt-dlp_macos",
        hash: "ee3024c4b2203dd13b523b539dc63f44ac9595c6365ca8996bc40b4fadcf7d22",
        version: YTDLP_VERSION,
    }],
};

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const YTDLP_MAC: Package = Package {
    url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_macos",
    archive_hash: "1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619",
    compression: Compression::Direct,
    outputs: &[Output {
        name: "yt-dlp",
        entry: "",
        hash: "1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619",
        version: YTDLP_VERSION,
    }],
};

#[cfg(windows)]
pub const PACKAGES: &[Package] = &[
    Package {
        url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe",
        archive_hash: "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
        compression: Compression::Direct,
        outputs: &[Output {
            name: "yt-dlp",
            entry: "",
            hash: "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
            version: YTDLP_VERSION,
        }],
    },
    Package {
        url: "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-win64-gpl-9.1.zip",
        archive_hash: "9eed0a1d7afe36f2ecb44c03104a545c62ef87cc017f7d862ea18bffe0204a14",
        compression: Compression::Zip,
        outputs: &[
            Output {
                name: "ffmpeg",
                entry: "ffmpeg-n9.1-7-gb19b76de55-win64-gpl-9.1/bin/ffmpeg",
                hash: "943fb4f3be0e00b59b266dcc29c9936334d8e562215a55019525e5ce42f1ae99",
                version: MEDIA_VERSION,
            },
            Output {
                name: "ffprobe",
                entry: "ffmpeg-n9.1-7-gb19b76de55-win64-gpl-9.1/bin/ffprobe",
                hash: "fc3d15f6b984f3e7a1a4bc3cfc32cde6181b11307d4204dc750dba58dcee6463",
                version: MEDIA_VERSION,
            },
        ],
    },
    Package {
        url: "https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip",
        archive_hash: "a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d",
        compression: Compression::Zip,
        outputs: &[Output {
            name: "deno",
            entry: "deno",
            hash: "428008ea031e5de664a50d321e1f628bde45d6d40d333e861868b1af412340b2",
            version: DENO_VERSION,
        }],
    },
];

#[cfg(target_os = "linux")]
pub const PACKAGES: &[Package] = &[
    Package {
        url: if cfg!(target_arch = "aarch64") {
            "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux_aarch64"
        } else {
            "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux"
        },
        archive_hash: if cfg!(target_arch = "aarch64") {
            "13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a"
        } else {
            "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a"
        },
        compression: Compression::Direct,
        outputs: &[Output {
            name: "yt-dlp",
            entry: "",
            hash: if cfg!(target_arch = "aarch64") {
                "13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a"
            } else {
                "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a"
            },
            version: YTDLP_VERSION,
        }],
    },
    Package {
        url: if cfg!(target_arch = "aarch64") {
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-linuxarm64-gpl-9.1.tar.xz"
        } else {
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-linux64-gpl-9.1.tar.xz"
        },
        archive_hash: if cfg!(target_arch = "aarch64") {
            "4d1269102e02fc809d6564c8c914b955e8210c7cda4a0ae6abaa8601a6388c0f"
        } else {
            "1baa4ab43583a6c9882e7c7e61ed3bf16f8f09254c9a4265d616c30fe1fdf173"
        },
        compression: Compression::TarXz,
        outputs: &[
            Output {
                name: "ffmpeg",
                entry: if cfg!(target_arch = "aarch64") {
                    "ffmpeg-n9.1-7-gb19b76de55-linuxarm64-gpl-9.1/bin/ffmpeg"
                } else {
                    "ffmpeg-n9.1-7-gb19b76de55-linux64-gpl-9.1/bin/ffmpeg"
                },
                hash: if cfg!(target_arch = "aarch64") {
                    "05ac1835f102a72a7d58554d0056cb588ee6dd0480c436073d1e24cc311606fd"
                } else {
                    "91e5b1045b9cd1f7d5449307f5b10d4a1a149ddd750af1ce1402127463c1c3e2"
                },
                version: MEDIA_VERSION,
            },
            Output {
                name: "ffprobe",
                entry: if cfg!(target_arch = "aarch64") {
                    "ffmpeg-n9.1-7-gb19b76de55-linuxarm64-gpl-9.1/bin/ffprobe"
                } else {
                    "ffmpeg-n9.1-7-gb19b76de55-linux64-gpl-9.1/bin/ffprobe"
                },
                hash: if cfg!(target_arch = "aarch64") {
                    "c1b028f02a1c09b4c2891910c8ad441486fc4236f02b6cfb90a806d19954fb9f"
                } else {
                    "0a494e9faf6ece4df666acf9668c162748b2e7383f9bad3aabcdea539d51046d"
                },
                version: MEDIA_VERSION,
            },
        ],
    },
    Package {
        url: if cfg!(target_arch = "aarch64") {
            "https://github.com/denoland/deno/releases/download/v2.9.10/deno-aarch64-unknown-linux-gnu.zip"
        } else {
            "https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-unknown-linux-gnu.zip"
        },
        archive_hash: if cfg!(target_arch = "aarch64") {
            "1bd35139f9c0834e9b79d251584109cbe645954262f6378de313dae527d98e2c"
        } else {
            "8ce63c0f2940d01c56d01c24669876398f2308ace98791f0648e882e09cb2b63"
        },
        compression: Compression::Zip,
        outputs: &[Output {
            name: "deno",
            entry: "deno",
            hash: if cfg!(target_arch = "aarch64") {
                "a72e11920836981a83b020911a006e95c6c61c68bbb5314f48a48c3312b9fba5"
            } else {
                "33a65bff89cc744cdd766078f37b5076e0b1f3b1b3b0c18d1ef1c0025c0638c2"
            },
            version: DENO_VERSION,
        }],
    },
];

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PACKAGES: &[Package] = &[
    YTDLP_MAC,
    Package {
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-x64.gz",
        archive_hash: "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106",
        compression: Compression::Gzip,
        outputs: &[Output {
            name: "ffmpeg",
            entry: "",
            hash: "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894",
            version: MAC_MEDIA_VERSION,
        }],
    },
    Package {
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-x64.gz",
        archive_hash: "d4da574d6e2e197bd259b47d69cf262df9e312af24ad960444f6d806d3d4c186",
        compression: Compression::Gzip,
        outputs: &[Output {
            name: "ffprobe",
            entry: "",
            hash: "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0",
            version: MAC_MEDIA_VERSION,
        }],
    },
    Package {
        url: "https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-apple-darwin.zip",
        archive_hash: "23cf3f22b41bed39eb3b417f75420125241a6813f82d2e13c582b3d7da54f26c",
        compression: Compression::Zip,
        outputs: &[Output {
            name: "deno",
            entry: "deno",
            hash: "3ad871be538d91ea5fcba987fe85baaff15e2ebbe02726d392e1395a7fae2949",
            version: DENO_VERSION,
        }],
    },
];

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PACKAGES: &[Package] = &[
    YTDLP_MAC,
    Package {
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-darwin-arm64.gz",
        archive_hash: "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa",
        compression: Compression::Gzip,
        outputs: &[Output {
            name: "ffmpeg",
            entry: "",
            hash: "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584",
            version: "6.0",
        }],
    },
    Package {
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-darwin-arm64.gz",
        archive_hash: "d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be",
        compression: Compression::Gzip,
        outputs: &[Output {
            name: "ffprobe",
            entry: "",
            hash: "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64",
            version: "6.0",
        }],
    },
    Package {
        url: "https://github.com/denoland/deno/releases/download/v2.9.10/deno-aarch64-apple-darwin.zip",
        archive_hash: "ca251cc3a3e5372d6e3e45fe897f618b85b810996d23397d5c07c2581e7d0b85",
        compression: Compression::Zip,
        outputs: &[Output {
            name: "deno",
            entry: "deno",
            hash: "90b73e204e819c4acdc3ee8be3cbff1730c42a64789dbd0914b6f92523d81c4d",
            version: DENO_VERSION,
        }],
    },
];
