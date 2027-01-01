use std::sync::atomic::{AtomicBool, Ordering};

static SPANISH: AtomicBool = AtomicBool::new(false);

pub fn set(spanish: bool) {
    SPANISH.store(spanish, Ordering::Relaxed);
}

pub fn tr(s: &str) -> String {
    if SPANISH.load(Ordering::Relaxed) {
        return s.to_owned();
    }
    english(s)
}

fn english(s: &str) -> String {
    match s {
        "Archivo" => "File",
        "Edición" => "Edit",
        "Visualización" => "View",
        "Ventana" => "Window",
        "Ayuda" => "Help",
        "Acerca de Brisa" => "About Brisa",
        "Buscar actualizaciones…" => "Check for Updates…",
        "Ajustes…" => "Settings…",
        "Servicios" => "Services",
        "Ocultar Brisa" => "Hide Brisa",
        "Ocultar las demás" => "Hide Others",
        "Mostrar todo" => "Show All",
        "Salir de Brisa" => "Quit Brisa",
        "Elegir carpeta de descarga…" => "Choose Download Folder…",
        "Cerrar ventana" => "Close Window",
        "Cortar" => "Cut",
        "Copiar" => "Copy",
        "Pegar" => "Paste",
        "Borrar enlace" => "Clear Link",
        "Quitar de la cola" => "Remove from queue",
        "Seleccionar todo" => "Select All",
        "Vista de descargas" => "Download View",
        "Alternar opciones avanzadas" => "Toggle Advanced Options",
        "Alternar pantalla completa" => "Toggle Full Screen",
        "Iniciar descarga" => "Start Download",
        "Cancelar tarea" => "Cancel Task",
        "Alternar cola" => "Toggle Queue",
        "Quitar enlaces pendientes" => "Remove Pending Links",
        "Abrir carpeta de descargas" => "Open Downloads Folder",
        "Minimizar" => "Minimize",
        "Mostrar Brisa" => "Show Brisa",
        "Ayuda de Brisa" => "Brisa Help",
        "Notas de las versiones" => "Release Notes",
        "Informar de un problema…" => "Report an Issue…",
        "¿Cancelar la tarea y salir de Brisa?" => "Cancel the current task and quit Brisa?",
        "Se descartarán los enlaces pendientes." => "Pending links will be discarded.",
        "Continuar" => "Continue",
        "Cancelar y salir" => "Cancel and Quit",
        "Reintentando la descarga…" => "Retrying download…",
        "Apariencia" => "Appearance",
        "Accesibilidad" => "Accessibility",
        "Actualizaciones" => "Updates",
        "Vídeo" => "Video",
        "Metadatos" => "Metadata",
        "Privacidad" => "Privacy",
        "Descargas" => "Downloads",
        "Nueva descarga" => "New download",
        "Ajustes" => "Settings",
        "Sí" => "Yes",
        "Listo" => "Done",
        "Idioma" => "Language",
        "Tema de Brisa" => "Brisa theme",
        "Automático" => "System",
        "Original" => "Original",
        "Monocromo" => "Monochrome",
        "Icono de la aplicación" => "Application icon",
        "Cambia el icono del Dock al instante y lo recuerda entre sesiones." => "Changes the Dock icon immediately and remembers it between sessions.",
        "Claro" => "Light",
        "Oscuro" => "Dark",
        "Automático sigue la apariencia del sistema." => "System matches your device’s appearance.",
        "Idioma, tema e icono de la aplicación." => "Language, theme and application icon.",
        "Texto, contraste y movimiento para tu comodidad." => "Text, contrast and motion for your comfort.",
        "Mantén Brisa y sus componentes al día." => "Keep Brisa and its components up to date.",
        "Valores predeterminados para las descargas de vídeo." => "Defaults for video downloads.",
        "Formato y calidad para las descargas de audio." => "Format and quality for audio downloads.",
        "Controla qué información acompaña al archivo." => "Control what information accompanies the file.",
        "Protege tus enlaces y los datos de este equipo." => "Protect your links and data on this device.",
        "Carpeta, simultaneidad y comportamiento al terminar." => "Folder, concurrency and behavior when finishing.",
        "Texto más grande" => "Larger text",
        "Más contraste" => "Increase contrast",
        "Animar los cambios de sección" => "Animate section changes",
        "Tab y Mayús+Tab recorren los controles. Intro o Espacio activan la selección. ↑ y ↓ cambian de sección. Esc vuelve a la descarga." => "Tab and Shift+Tab move between controls. Enter or Space activates the selection. ↑ and ↓ switch sections. Esc returns to the download.",
        "Brisa verifica los componentes al abrirse e instala las versiones incluidas en su catálogo." => "Brisa checks components at startup and installs the versions in its catalog.",
        "Buscar al abrir" => "Check on startup",
        "Verificar e instalar" => "Verify and install",
        "Buscar" => "Check",
        "FFmpeg, FFprobe y Deno" => "FFmpeg, FFprobe and Deno",
        "Actualizar al abrir" => "Update on startup",
        "Actualizar ahora" => "Update now",
        "Motor de descarga · yt-dlp" => "Download engine · yt-dlp",
        "Resolución predeterminada" => "Default resolution",
        "Máxima" => "Highest",
        "Si falta esa resolución, se elige la máxima compatible." => "If unavailable, Brisa uses the highest supported resolution.",
        "Contenedor" => "Container",
        "Códec preferido" => "Preferred codec",
        "Calidad" => "Quality",
        "Mejor pista" => "Best track",
        "Menor tamaño" => "Smaller file",
        "Sin reescalar ni convertir. A igual resolución se prioriza el códec y después la calidad. Auto usa MP4 o MKV según las pistas." => "No scaling or conversion. At the same resolution, Brisa prioritizes codec, then quality. Auto picks MP4 or MKV based on the tracks.",
        "Formato" => "Format",
        "Solo MP3 y AAC se convierten al bitrate elegido. Original copia la pista sin recodificar." => "Only MP3 and AAC use the selected bitrate. Original copies the track without re-encoding.",
        "Pista de origen" => "Source track",
        "Mejor calidad" => "Best quality",
        "Menor bitrate" => "Lower bitrate",
        "Se aplica en modo Audio cuando hay varias pistas." => "Applies in Audio mode when multiple tracks are available.",
        "Conservar" => "Keep",
        "Eliminar" => "Remove",
        "Conservar copia las etiquetas compatibles del archivo. Eliminar descarta etiquetas y capítulos, no los datos técnicos del formato ni las marcas visibles." => "Keep copies supported tags. Remove discards tags and chapters, but not technical format data or visible watermarks.",
        "Ocultar el enlace en pantalla" => "Hide the link on screen",
        "Guardar historial local" => "Save history locally",
        "Solo los últimos 10 títulos, nunca los enlaces. Al desactivarlo se borra esta lista, no tus archivos." => "Only the last 10 titles, never links. Turning this off clears the list, not your files.",
        "Ocultar lista" => "Hide list",
        "Ver historial" => "Show history",
        "Borrar historial" => "Clear history",
        "Todavía no hay descargas." => "No downloads yet.",
        "Datos en este equipo" => "Data on this device",
        "Sin analíticas ni cookies del navegador. Conexión directa: el servicio ve tu IP." => "No analytics or browser cookies. Brisa connects directly, so the service sees your IP address.",
        "Carpeta de destino" => "Download folder",
        "Elegir carpeta…" => "Choose folder…",
        "Usar aria2c si está disponible" => "Use aria2c when available",
        "Mostrar en Finder al terminar" => "Show in Finder when complete",
        "Mostrar en carpeta al terminar" => "Show in folder when complete",
        "Si el nombre ya existe, Brisa añade un número sin sobrescribir el archivo anterior." => "If the name is taken, Brisa adds a number instead of overwriting the existing file.",
        "No se guardó el cambio. Revisa settings.json y sus permisos." => "Couldn’t save this change. Check settings.json and its permissions.",
        "Los cambios se guardan automáticamente." => "Changes are saved automatically.",
        "Pega hasta 50 enlaces válidos, uno por línea." => "Paste up to 50 valid links, one per line.",
        "Copia primero un enlace público." => "Copy a public link first.",
        "Instala los componentes para continuar." => "Install the components to continue.",
        "Sin pista compatible. Cambia el formato en Ajustes." => "No compatible track. Change the format in Settings.",
        "Leyendo el enlace…" => "Reading the link…",
        "Preparando la descarga…" => "Preparing download…",
        "Guardar aquí" => "Save here",
        "Cancelar" => "Cancel",
        "Ver en Finder" => "Show in Finder",
        "Ver en carpeta" => "Show in folder",
        "Pegar  ⌘V" => "Paste  ⌘V",
        "Pegar  Ctrl+V" => "Paste  Ctrl+V",
        "Reintentar" => "Retry",
        "Cola de descargas" => "Download queue",
        "Simultáneas" => "Simultaneous",
        "activas" => "active",
        "Vaciar terminadas" => "Clear finished",
        "Pega uno o varios enlaces" => "Paste one or more links",
        "Añadir" => "Add",
        "Audio" => "Audio",
        "Aplicar" => "Apply",
        "Aplicar a todos los enlaces" => "Apply to all links",
        "Se aplicará a los enlaces:" => "Applies to links:",
        "Editar opciones" => "Edit options",
        "Opciones en lote" => "Batch options",
        "Calidad de vídeo" => "Video quality",
        "Formato de audio" => "Audio format",
        "Editar" => "Edit",
        "Guardar" => "Save",
        "Enlaces" => "Links",
        "Descargar" => "Download",
        "Descargar enlaces" => "Download links",
        "Descargar vídeo sin audio" => "Download video without audio",
        "Descarga completada" => "Download complete",
        "Elimina el audio sin recodificar el vídeo cuando el formato lo permite. A igual resolución se prioriza el códec y después la calidad." => "Removes the audio without re-encoding the video when the format allows it. At the same resolution, codec and then quality are prioritized.",
        "Guardar subtítulos disponibles" => "Save available subtitles",
        "Nueva versión disponible" => "New version available",
        "lista para instalar" => "is ready to install",
        "Editar enlace" => "Edit link",
        "Quitar enlace" => "Remove link",
        "Esos enlaces ya están en la lista." => "Those links are already in the list.",
        "Ese enlace ya está en la lista." => "That link is already in the list.",
        "Copia primero un enlace válido." => "Copy a valid link first.",
        "Suelta enlaces o archivos de texto con enlaces." => "Drop links or text files containing links.",
        "Pega uno o varios enlaces, incluso mezclados con texto." => "Paste one or more links, even mixed with text.",
        "Añadir enlaces" => "Add links",
        "Esos enlaces ya están en la cola." => "Those links are already queued.",
        "Esperando componentes" => "Waiting for components",
        "Verificando archivo…" => "Verifying file…",
        "La lectura del enlace agotó el tiempo de espera." => "Reading the link timed out.",
        "Subir descarga" => "Move up",
        "Bajar descarga" => "Move down",
        "Menos descargas simultáneas" => "Fewer simultaneous downloads",
        "Más descargas simultáneas" => "More simultaneous downloads",
        "Cancelando…" => "Cancelling…",
        "Leyendo enlace…" => "Reading link…",
        "Descargando" => "Downloading",
        "Procesando" => "Processing",
        "Completado" => "Completed",
        "Error" => "Error",
        "Cancelado" => "Cancelled",
        "Esperando una ranura libre" => "Waiting for a free slot",
        "Obteniendo título y miniatura" => "Fetching title and thumbnail",
        "Descarga detenida" => "Download stopped",
        "Ver cola" => "View queue",
        "Descargas simultáneas" => "Simultaneous downloads",
        "Entre 1 y 6 descargas a la vez. Las demás esperan en cola." => "Run 1 to 6 downloads at once. Others wait in the queue.",
        "Opciones avanzadas" => "Advanced",
        "Menos opciones" => "Less",
        "Excluir" => "Exclude",
        "Incluir" => "Include",
        "Selecciona al menos un archivo." => "Select at least one file.",
        "GIF animado" => "Animated GIF",
        "Bucle infinito" => "Infinite loop",
        "Descargar GIF" => "Download GIF",
        "Convirtiendo a GIF…" => "Converting to GIF…",
        "Selección incompatible. Prueba Vídeo y Máxima." => "Incompatible selection. Try Video and Highest.",
        "Continuar  ↵" => "Continue  ↵",
        "Descargar cola" => "Download queue",
        "Descargar  ↓" => "Download  ↓",
        "No se guardaron los ajustes." => "Couldn’t save settings.",
        "Pega un enlace público" => "Paste a public link",
        "Enlace oculto" => "Link hidden",
        "Pega uno o varios enlaces, uno por línea. Elige vídeo o audio." => "Paste one or more links, one per line. Choose video or audio.",
        "En cola" => "Queued",
        "Prepara Brisa para descargar" => "Set up Brisa for downloads",
        "Instala yt-dlp, FFmpeg, FFprobe y Deno en el PATH del sistema. Después comprueba los componentes." => "Install yt-dlp, FFmpeg, FFprobe and Deno on your system PATH. Then check the components.",
        "Instala yt-dlp, FFmpeg, FFprobe y Deno desde sus proveedores. Brisa verificará cada descarga antes de usarla." => "Install yt-dlp, FFmpeg, FFprobe and Deno from their providers. Brisa verifies each download before use.",
        "Vídeo y audio, a tu manera" => "Video and audio, your way",
        "All your favorite platforms. One place to download." => "All your favorite platforms. One place to download.",
        "Verificando…" => "Verifying…",
        "Instalar componentes" => "Install components",
        "Comprobar componentes" => "Check components",
        "Destino" => "Destination",
        "Cambiar…" => "Change…",
        "Sin conversión" => "No conversion",
        "Sin pistas MP4 · Cambia a Auto en Ajustes" => "No MP4 tracks · Switch to Auto in Settings",
        "Sin audio" => "No audio",
        "La pista cambió. Vuelve a pegar el enlace." => "The track changed. Paste the link again.",
        "Pega un único enlace público a un vídeo o pista compatible." => "Paste a single public link to a supported video or track.",
        "Nombre no válido." => "Invalid name.",
        "Formato desconocido." => "Unknown format.",
        "Cancelado." => "Canceled.",
        "No se puede guardar aquí. Cambia de carpeta." => "Can’t save here. Choose another folder.",
        "No se pudo copiar. Comprueba el espacio libre." => "Couldn’t copy the file. Check available space.",
        "Demasiados archivos con ese nombre." => "Too many files with that name.",
        "El servicio exige iniciar sesión o verificar el acceso." => "The service requires you to sign in or verify access.",
        "El servicio bloqueó la solicitud. Inténtalo más tarde." => "The service blocked the request. Try again later.",
        "No hay conexión con el servicio. Revisa la red." => "Can’t reach the service. Check your connection.",
        "No queda espacio libre." => "Out of disk space.",
        "No hay un formato disponible para esta selección." => "No format is available for this selection.",
        "No se pudo obtener el contenido. Comprueba que sea público." => "Couldn’t retrieve the content. Make sure it’s public.",
        "Sin pista compatible. Cambia los ajustes." => "No compatible track. Change your settings.",
        "No se pudo comprobar la descarga." => "Couldn’t verify the download.",
        "No se pudo comprobar el archivo." => "Couldn’t verify the file.",
        "Archivo no válido." => "Invalid file.",
        "Archivo sin pistas." => "The file contains no tracks.",
        "Sin pista compatible." => "No compatible track.",
        "La pista de audio no está disponible." => "The audio track is unavailable.",
        "Falta la pista de vídeo." => "Missing video track.",
        "Pistas incompatibles con MP4. Usa Auto o MKV." => "These tracks are incompatible with MP4. Use Auto or MKV.",
        "No se pudo iniciar FFmpeg." => "Couldn’t start FFmpeg.",
        "No se pudo guardar. Comprueba formato y espacio." => "Couldn’t save the file. Check the format and available space.",
        "Instala o repara yt-dlp en Actualizaciones." => "Install or repair yt-dlp in Updates.",
        "No se puede escribir aquí. Cambia de carpeta." => "Can’t write here. Choose another folder.",
        "No se pudo crear el registro temporal." => "Couldn’t create the temporary log.",
        "No se pudo leer la respuesta." => "Couldn’t read the response.",
        "Vista previa no disponible." => "Preview unavailable.",
        "Usa un solo vídeo o pista pública sin DRM, no una lista ni un directo." => "Use one public, DRM-free video or track, not a playlist or live stream.",
        "No hay pistas disponibles." => "No tracks available.",
        "No se encontró el archivo descargado." => "Couldn’t find the downloaded file.",
        "No se encontró el archivo final." => "Couldn’t find the final file.",
        "No se pudo iniciar yt-dlp." => "Couldn’t start yt-dlp.",
        "Consultando GitHub…" => "Checking GitHub…",
        "Buscando y verificando componentes… Mantén Brisa abierta." => "Checking and verifying components… Keep Brisa open.",
        "Firma, versión o contenido no válidos. No se instaló la actualización." => "Invalid signature, version or content. The update wasn’t installed.",
        "No se pudo instalar. Comprueba el espacio y los permisos de la carpeta." => "Installation failed. Check available space and folder permissions.",
        "Instala los componentes en Actualizaciones." => "Install the components in Updates.",
        "Firma o archivo no válidos. No se instaló nada." => "Invalid signature or file. Nothing was installed.",
        "No se pudo guardar el motor en este Mac." => "Couldn’t save the engine on this Mac.",
        "No se pudo descargar la versión oficial. Inténtalo más tarde." => "Couldn’t download the official version. Try again later.",
        "La prueba del motor falló. No se activó la actualización." => "The engine test failed. The update wasn’t activated.",
        "Motor en uso. Vuelve a intentarlo al terminar." => "The engine is in use. Try again when it finishes.",
        "Otra actualización está en curso." => "Another update is in progress.",
        "Motor no válido. Pulsa «Actualizar ahora» para repararlo." => "Invalid engine. Click “Update now” to repair it.",
        "Esta edición no incluye motor." => "This edition doesn’t include an engine.",
        "Al día" => "Up to date",
        "Sin instalar" => "Not installed",
        "Instalados" => "Installed",
        "Instala o actualiza yt-dlp con tu gestor de paquetes." => "Install or update yt-dlp with your package manager.",
        "Instala o actualiza FFmpeg y Deno con tu gestor de paquetes." => "Install or update FFmpeg and Deno with your package manager.",
        "yt-dlp disponible en PATH." => "yt-dlp is on PATH.",
        "FFmpeg, FFprobe y Deno disponibles en PATH." => "FFmpeg, FFprobe and Deno are on PATH.",
        "Brisa se actualiza manualmente desde su distribución oficial." => "Update Brisa manually from its official distribution.",
        "Brisa comprueba, instala y repara estos componentes automáticamente en tu perfil, sin permisos de administrador." => "Brisa checks, installs and repairs these components automatically in your profile, without administrator permissions.",
        "Comprobar y reparar" => "Check and repair",
        "Aplicación" => "Application",
        "Firma verificada." => "Signature verified.",

        "Vista previa oficial" => "Official preview",
        "AMOLED usa negro puro (#000000) para ahorrar energía en pantallas OLED." => "AMOLED uses true black (#000000) to save power on OLED displays.",
        "Instalar actualización" => "Install update",
        "Confirma para descargar, verificar e instalar la actualización. Brisa se reinicia la próxima vez que se abra." => "Confirm to download, verify and install the update. Brisa restarts the next time it opens.",
        "Descargando actualización… 0%" => "Downloading update… 0%",
        "Verificando firma…" => "Verifying signature…",
        "Instalando actualización…" => "Installing update…",
        "No se pudo consultar la actualización. Inténtalo más tarde." => "Couldn’t check for updates. Try again later.",
        "Esta instalación no admite actualizaciones automáticas. Descarga la nueva versión desde GitHub Releases." => "This installation doesn’t support automatic updates. Download the new version from GitHub Releases.",
        _ => return formatted(s),
    }.to_owned()
}

fn formatted(s: &str) -> String {
    if let Some(name) = s.strip_prefix("Guardado: ") {
        return format!("Saved: {name}");
    }
    for separator in ["  ·  ", " · "] {
        if s.contains(separator) {
            return s
                .split(separator)
                .map(english)
                .collect::<Vec<_>>()
                .join(separator);
        }
    }
    if let Some(version) = s.strip_suffix(" está al día.") {
        return format!("{version} is up to date.");
    }
    if let Some(version) = s.strip_suffix(" instalada. Cierra y vuelve a abrir Brisa.") {
        return format!("{version} installed. Quit and reopen Brisa.");
    }
    if let Some(version) = s
        .strip_prefix("En uso: ")
        .and_then(|v| v.strip_suffix(" incluido en Brisa."))
    {
        return format!("Using {version} bundled with Brisa.");
    }
    for (prefix, translated) in [
        ("Disponible: ", "Available: "),
        ("Preparando Brisa ", "Preparing Brisa "),
        ("Descargando actualización… ", "Downloading update… "),
        ("Descargando YouTube Music… ", "Downloading YouTube Music… "),
        ("Instala o actualiza con: ", "Install or update with: "),
        ("Instalado: ", "Installed: "),
        ("Instalada: ", "Installed: "),
        ("Actualizado: ", "Updated: "),
        ("FFmpeg y FFprobe ", "FFmpeg and FFprobe "),
    ] {
        if let Some(value) = s.strip_prefix(prefix) {
            return format!("{translated}{}", english(value));
        }
    }
    s.replace("calculando…", "calculating…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_languages_and_preserves_filenames() {
        assert_eq!(tr("Descargar cola"), "Download queue");
        assert_eq!(tr("HD  ·  Sin audio"), "HD  ·  No audio");
        assert_eq!(
            tr("Guardado: Vídeo · Sin audio.mp4"),
            "Saved: Vídeo · Sin audio.mp4"
        );
        assert_eq!(
            tr("Disponible: FFmpeg y FFprobe 7 · Deno 2 · yt-dlp 1 está al día."),
            "Available: FFmpeg and FFprobe 7 · Deno 2 · yt-dlp 1 is up to date."
        );
        set(true);
        assert_eq!(tr("En cola"), "En cola");
        set(false);
        assert_eq!(tr("En cola"), "Queued");
    }
}
