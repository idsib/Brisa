# Brisa

Aplicación local para macOS 15 Intel. Las instrucciones de uso están en Brisa.txt. Rust 1.100.1, GPUI 0.2.2 con `font-kit` y `runtime_shaders`: CoreText para los glifos y Metal para la composición. No hace falta el compilador de shaders de Xcode.

## Reconstrucción opcional

Desde esta carpeta con Rust estable, Command Line Tools y el contenido de `bin` intacto, ejecutar `bash package.sh`. El resultado local firmado ad hoc queda en `target/Brisa.app`. No se publica ni se instala automáticamente. `cargo test --release` ejecuta las pruebas sin red.

Para la prueba opcional de red, crear `qa-output` y `target/Resources`, enlazar `target/Resources/bin` al `bin` de esta carpeta y ejecutar `cargo run --release --features qa`. Abre la ventana y descarga Big Buck Bunny (Blender Foundation, CC BY) en 720p después de probar un enlace inválido, cancelar y reintentar. Con `QA_MP3=1` prueba la conversión a MP3. No utilizar esa característica para empaquetar.

## Dependencias incluidas para uso local

- yt-dlp 2026.12.12, paquete oficial yt-dlp_macos.zip (ejecutable renombrado a yt-dlp y carpeta _internal); incluye yt-dlp-ejs 0.9.0. https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12
- Deno 2.9.10 x86_64-apple-darwin. https://github.com/denoland/deno/releases/tag/v2.9.10
- FFmpeg y FFprobe 9.1 x86_64. https://evermeet.cx/ffmpeg/
- Las versiones de las bibliotecas Rust están fijadas en Cargo.lock. Este paquete es para uso local, no para distribución.
