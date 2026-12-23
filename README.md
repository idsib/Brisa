# Brisa 1.2

Aplicación local para macOS 15 Intel. Las instrucciones de uso están en Brisa.txt. Rust 1.100.1, GPUI 0.2.2 con `font-kit` y `runtime_shaders`: CoreText para los glifos y Metal para la composición. No hace falta el compilador de shaders de Xcode.

## Reconstrucción opcional

Desde esta carpeta con Rust estable, Command Line Tools y el contenido de `bin` intacto, ejecutar `bash package.sh`. El resultado local firmado ad hoc queda en `target/Brisa.app`. No se publica ni se instala automáticamente. `cargo test --release` ejecuta las pruebas sin red, incluidas la comparación de paquetes multimedia antes y después del remux y la comprobación de etiquetas. Los ajustes se guardan mediante reemplazo atómico de un JSON privado en Application Support/Brisa.

## Actualizaciones locales de yt-dlp

En Ajustes → Actualizaciones se puede consultar, instalar ahora o activar la instalación al abrir. Buscar al inicio en versiones anteriores no autoriza instalar. El paquete firmado conserva el motor de reserva. Solo se instala una versión estable posterior a la activa y a la incluida. No se usa `yt-dlp -U` ni se actualizan automáticamente Brisa, Deno o FFmpeg.

`src/yt-dlp.asc` contiene la clave pública oficial fijada en compilación (huella AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581). Procede de https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/public.key y coincidía con `master` al preparar la versión. No se descargan claves en ejecución. Los cambios de clave requieren una revisión y una compilación local nuevas.

`src/updater.rs` valida la firma OpenPGP de `SHA2-256SUMS` y el SHA-256 de `yt-dlp_macos.zip` antes de extraer. Prueba `--version` y los seis extractores con `--list-extractors`. La activación es atómica en Application Support/Brisa/Motor. Antes de cada uso comprueba de nuevo el paquete, compara el árbol ejecutable con una extracción privada y verifica la versión. Un bloqueo de uso impide reemplazar un motor mientras procesa una descarga. Los fallos de instalación no sustituyen la versión anterior; si el motor activo deja de funcionar se usa el incluido.

Prueba de red opcional: `cargo test --release live_update -- --ignored --nocapture` descarga el paquete oficial en un directorio temporal, simula una versión anterior como referencia, valida la instalación y la restauración y comprueba rechazo de cambios en firma, sumas, ZIP y ejecutable. No usa la carpeta de ajustes real.

Para la prueba opcional de red, crear `qa-output` y `target/Resources`, enlazar `target/Resources/bin` al `bin` de esta carpeta y ejecutar `cargo run --release --features qa`. Abre la ventana y descarga Big Buck Bunny (Blender Foundation, CC BY) en 720p después de probar un enlace inválido, cancelar y reintentar. Con `QA_MP3=1` prueba la conversión a MP3. No utilizar esa característica para empaquetar.

## Dependencias incluidas para uso local

- yt-dlp 2026.12.12, paquete oficial yt-dlp_macos.zip (ejecutable renombrado a yt-dlp y carpeta _internal); incluye yt-dlp-ejs 0.9.0. https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12
- Deno 2.9.10 x86_64-apple-darwin. https://github.com/denoland/deno/releases/tag/v2.9.10
- FFmpeg y FFprobe 9.1 x86_64. https://evermeet.cx/ffmpeg/
- Las versiones de las bibliotecas Rust están fijadas en Cargo.lock. Este paquete es para uso local, no para distribución.
