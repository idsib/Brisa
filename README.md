<img src="Brisa.svg" width="92" alt="Logotipo de Brisa">

# Brisa para macOS

Descarga vídeo o audio de enlaces públicos de YouTube, Instagram, TikTok, X, Facebook y SoundCloud. Interfaz nativa con Rust y GPUI. Sin servidor intermediario, analíticas ni cookies del navegador.

**[Descargar para Mac Intel](https://github.com/idsib/Brisa/releases/latest/download/Brisa-macOS-Intel.zip)** · [Versiones](CHANGELOG.md) · [Guía de uso](Brisa.txt)

## Instalación

1. Necesitas **macOS 15 o posterior, procesador Intel**, conexión a internet y espacio para los componentes y sus copias temporales. Descarga el ZIP desde [Releases](https://github.com/idsib/Brisa/releases/latest).
2. Para comprobar la procedencia antes de abrirlo, descarga también `Brisa-macOS-Intel.zip.sig` y la [clave pública](src/release.pem). En la carpeta de descargas, compara la huella de la clave con una copia de confianza y verifica la firma:

   ```sh
   shasum -a 256 release.pem
   /usr/bin/openssl dgst -sha256 -verify release.pem -signature Brisa-macOS-Intel.zip.sig Brisa-macOS-Intel.zip
   ```

   Huella SHA-256 del PEM: `f47e5f06c8316c27b81b8e2dc1eb6225b8e000190509c91c8b1f434236e22fb9`. El resultado debe ser `Verified OK`. Una clave obtenida del mismo sitio que el ZIP no constituye por sí sola una fuente de confianza independiente.
3. Descomprime y mueve **Brisa.app** a `~/Applications` (Aplicaciones de tu usuario). La firma de código de macOS es **ad hoc**, sin Developer ID ni notarización. Si Gatekeeper bloquea el primer arranque, solo si has verificado el origen y confías en él, sigue las [instrucciones de Apple](https://support.apple.com/es-es/102445). No desactives las protecciones del sistema.
4. Pulsa **Instalar componentes**. Se descargan directamente de los proveedores, sin Homebrew. Después pega un enlace con ⌘V, elige las pistas y pulsa **Descargar**. Utiliza solo contenido que tengas derecho a guardar; los servicios pueden exigir sesión o limitar el acceso.

## Actualizaciones

En la barra lateral abre **Actualizaciones**. «Buscar» no instala nada. Las opciones automáticas están desactivadas inicialmente. Los ajustes y el historial opcional permanecen en `~/Library/Application Support/Brisa` y no se envían con las consultas.

- **Brisa** consulta `api.github.com/repos/idsib/Brisa/releases/latest`. «Verificar e instalar» solo acepta una versión superior, comprueba la firma RSA-3072/SHA-256 del ZIP con la clave integrada y valida el paquete, identificador y versión. Intercambia la aplicación de forma atómica en una carpeta con permiso de escritura. Cierra y abre Brisa para usar la nueva versión.
- **FFmpeg y FFprobe** proceden del distribuidor de compilaciones Intel [evermeet.cx](https://evermeet.cx/ffmpeg/); **Deno**, de [denoland/deno](https://github.com/denoland/deno/releases). «Actualizar ahora» o «Actualizar al abrir» usa el catálogo `motores.json` firmado de la última release de Brisa. Se comprueban los SHA-256 del ZIP y del ejecutable y la versión de cada herramienta antes de activar el conjunto. No se instalan versiones que aún no se hayan aprobado en el catálogo.
- **yt-dlp** procede de [yt-dlp/yt-dlp](https://github.com/yt-dlp/yt-dlp/releases). Brisa verifica el manifiesto OpenPGP con la clave pública oficial incorporada y después el archivo y los extractores. Los motores quedan fuera de la aplicación. Si un componente falla, usa «Actualizar ahora» cuando no haya descargas en curso.

Las consultas conectan directamente con GitHub y los proveedores, que pueden ver tu IP. Las descargas de medios se realizan directamente desde el servicio correspondiente. Cada componente externo conserva su licencia. El paquete incluye avisos de las bibliotecas Rust en `Contents/Resources/ThirdParty.txt`.

## Compilar

Con las herramientas de línea de comandos de Xcode, Python 3 y Rust estable (probado con 1.100.1 en Intel):

```sh
git clone https://github.com/idsib/Brisa.git
cd Brisa
sh package.sh
open target/Brisa.app
```

`Cargo.lock` fija las dependencias. El empaquetado no requiere la clave privada. Para las pruebas locales de multimedia se necesitan además `bin/{ffmpeg,ffprobe,deno,yt-dlp}` y el entorno `_internal` de yt-dlp. No se guardan en Git.

## Mantenimiento del canal firmado

Para renovar las herramientas sin recompilar, valida los artefactos de los proveedores, ajusta versiones y hashes en `motores.json` (orden: FFmpeg, FFprobe y Deno) y publica el catálogo y la firma en la release estable. La firma se genera fuera del repositorio:

```sh
openssl dgst -sha256 -sign "$BRISA_SIGNING_KEY" -out motores.json.sig motores.json
openssl dgst -sha256 -sign "$BRISA_SIGNING_KEY" -out target/Brisa-macOS-Intel.zip.sig target/Brisa-macOS-Intel.zip
```

Para publicar una versión de la app, usa una etiqueta `vX.Y` o `vX.Y.Z` que corresponda a `CFBundleShortVersionString` y adjunta ambos archivos y sus firmas. Conserva una copia segura de la clave privada fuera de Git: sin ella no se podrán emitir actualizaciones aceptadas por esta instalación.
