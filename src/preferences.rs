use super::*;
use settings::{CODECS, RATES};
use std::time::Duration;

const SECTIONS: [&str; 8] = [
    "Apariencia",
    "Accesibilidad",
    "Actualizaciones",
    "Vídeo",
    "Audio",
    "Metadatos",
    "Privacidad",
    "Descargas",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OptionKey {
    Theme,
    Contrast,
    Large,
    Motion,
    AutoCheck,
    AutoInstall,
    Resolution,
    Container,
    Codec,
    Compact,
    AudioFormat,
    Bitrate,
    Economy,
    Strip,
    Mask,
    Remember,
    Reveal,
}

impl Brisa {
    pub fn change(&mut self, key: OptionKey, index: usize) {
        use OptionKey::*;
        let p = &mut self.prefs;
        let enabled = index == 1;
        match key {
            Theme => p.theme = index,
            Contrast => p.contrast = enabled,
            Large => p.large = enabled,
            Motion => p.motion = enabled,
            AutoCheck => {
                p.auto_check = enabled;
                if !enabled {
                    p.auto_install = false
                }
            }
            AutoInstall => {
                p.auto_install = enabled;
                if enabled {
                    p.auto_check = true
                }
            }
            Resolution => p.resolution = index,
            Container => p.container = index,
            Codec => p.codec = index,
            Compact => p.compact = enabled,
            AudioFormat => {
                p.audio = index;
                self.audio_format = index
            }
            Bitrate => p.bitrate = index,
            Economy => p.economy = enabled,
            Strip => p.strip = enabled,
            Mask => p.mask = enabled,
            Remember => {
                p.remember = enabled;
                if !enabled {
                    p.history.clear();
                    self.history = false
                }
            }
            Reveal => p.reveal = enabled,
        }
        if matches!(key, Resolution | Container) {
            self.quality = if self.catalog.video(p, p.resolution).is_some() {
                p.resolution
            } else {
                0
            }
        }
    }
    pub fn preferences(
        &self,
        n: usize,
        [ink, muted, panel, edge, accent]: [u32; 5],
        cx: &mut Context<Self>,
    ) -> Div {
        use OptionKey::*;
        let p = &self.prefs;
        let row = || div().flex().items_center().gap_1();
        let button = |action: Action, label: &str, active: bool| {
            row()
                .id(SharedString::from(format!("{action:?}-{label}")))
                .h(px(33.))
                .px_2()
                .rounded_md()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if active { 0xffffff } else { ink }))
                .bg(rgb(if active { accent } else { panel }))
                .when(p.contrast, |d| d.border_1().border_color(rgb(edge)))
                .cursor_pointer()
                .hover(|d| d.opacity(0.78))
                .on_click(cx.listener(move |s, _, w, cx| s.act(action, w, cx)))
                .child(label.to_string())
        };
        let note = |s: &str| {
            div()
                .text_size(px(if p.large { 15. } else { 13. }))
                .text_color(rgb(muted))
                .child(s.to_owned())
        };
        let heading = |s: &str| div().font_weight(FontWeight::SEMIBOLD).child(s.to_owned());
        let card = || {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap_2()
                .p_3()
                .bg(rgb(panel))
                .border_1()
                .border_color(rgb(edge))
                .rounded_xl()
        };
        let choose = |key: OptionKey, labels: &[&str], value: usize| {
            let mut group = row().flex_wrap();
            for (i, label) in labels.iter().enumerate() {
                group = group.child(button(Action::Change(key, i), label, i == value))
            }
            group
        };
        let line = |label: &str, key: OptionKey, labels: &[&str], value: usize| {
            row()
                .justify_between()
                .child(heading(label))
                .child(choose(key, labels, value))
        };
        let toggle = |s: &str, k: OptionKey, on: bool| line(s, k, &["No", "Sí"], on as usize);
        let mut nav = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(196.))
            .h_full()
            .p_4()
            .bg(rgb(panel))
            .border_r_1()
            .border_color(rgb(edge))
            .child(
                div()
                    .mb_2()
                    .pl_2()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Ajustes"),
            );
        for (i, label) in SECTIONS.iter().enumerate() {
            nav = nav.child(button(Action::Section(i), label, n == i).h(px(38.)).px_3())
        }
        nav = nav
            .child(div().flex_1())
            .child(button(Action::Back, "←  Volver     esc", false));
        let mut content = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_5()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SECTIONS[n]),
                    )
                    .child(button(Action::Back, "Listo", false)),
            );
        let mut list = div()
            .id(("settings", n))
            .overflow_y_scroll()
            .flex_1()
            .flex()
            .flex_col()
            .gap_3();
        list=match n{
 0=>list.child(card().child(heading("Tema de Brisa")).child(choose(Theme,&["Automático","Claro","Oscuro"],p.theme)).child(note("Automático sigue la apariencia de macOS."))),
 1=>list.child(card().child(toggle("Texto más grande",Large,p.large)).child(toggle("Más contraste",Contrast,p.contrast)).child(toggle("Animar los cambios de sección",Motion,p.motion)))
 .child(note("Usa ↑ y ↓ para cambiar de sección. Esc vuelve a la descarga.")),
 2=>list.child(card().child(heading("Motor de descarga · yt-dlp")).child(toggle("Buscar al abrir Brisa",AutoCheck,p.auto_check)).child(toggle("Instalar al abrir si hay novedades",AutoInstall,p.auto_install))
 .child(note("Solo versiones oficiales de GitHub con firma verificada. Se prueban en este Mac antes de activarse."))
 .child(row().flex_wrap().when(self.checking,|d|d.opacity(0.55)).child(button(Action::Update(Mode::Install),"Actualizar ahora",true)).child(button(Action::Update(Mode::Check),"Buscar",false)).child(button(Action::Update(Mode::Restore),"Restaurar incluido",false)))
 .when(!self.update.is_empty(),|d|d.child(note(&self.update))))
 .child(card().child(row().justify_between().child(heading("Brisa 1.2 · Instalación local")).child(button(Action::Release,"Versiones de yt-dlp ↗",false))).child(note("La app, FFmpeg y Deno no se actualizan aquí. Brisa necesita una compilación local firmada."))),
 3=>list.child(card().child(heading("Resolución predeterminada")).child(choose(Resolution,&LABELS,p.resolution)).child(note("Si falta esa resolución, se elige la máxima compatible.")))
 .child(card().child(line("Contenedor",Container,&["Auto","MP4","MKV"],p.container))
 .child(line("Códec preferido",Codec,&CODECS,p.codec))
 .child(line("Calidad",Compact,&["Mejor pista","Menor tamaño"],p.compact as usize))
 .child(note("Sin reescalar ni convertir. A igual resolución se prioriza el códec y después la calidad. Auto usa MP4 o MKV según las pistas."))),
 4=>list.child(card().child(line("Formato",AudioFormat,&AUDIO,p.audio))
 .child(line("Bitrate · kb/s",Bitrate,&RATES,p.bitrate))
 .child(note("Solo MP3 y AAC se convierten al bitrate elegido. Original copia la pista sin recodificar.")))
 .child(card().child(line("Pista de origen",Economy,&["Mejor calidad","Menor bitrate"],p.economy as usize))
 .child(note("Se aplica en modo Audio cuando hay varias pistas."))),
 5=>list.child(card().child(line("Metadatos",Strip,&["Conservar","Eliminar"],p.strip as usize)).child(note("Conservar copia las etiquetas compatibles del archivo. Eliminar descarta etiquetas y capítulos, no los datos técnicos del formato ni las marcas visibles."))),
 6=>list.child(card().child(toggle("Ocultar el enlace en pantalla",Mask,p.mask)).child(toggle("Guardar historial local",Remember,p.remember)).child(note("Solo los últimos 10 títulos, nunca los enlaces. Al desactivarlo se borra esta lista, no tus archivos."))
 .when(p.remember,|d|d.child(row().child(button(Action::History,if self.history{"Ocultar lista"}else{"Ver historial"},true)).child(button(Action::Erase,"Borrar historial",false)))))
 .when(self.history,|d|d.child(card().when(p.history.is_empty(),|d|d.child(note("Todavía no hay descargas."))).children(p.history.iter().map(|t|note(t).truncate()))))
 .child(card().child(heading("Datos en este Mac")).child(note("Sin analíticas ni cookies del navegador. Conexión directa: el servicio ve tu IP. Los ajustes se guardan en ~/Library/Application Support/Brisa."))),
 _=>list.child(card().child(heading("Carpeta de destino")).child(div().truncate().child(p.folder.display().to_string())).child(row().child(button(Action::Folder,"Elegir carpeta…",true))))
 .child(card().child(toggle("Mostrar en Finder al terminar",Reveal,p.reveal)).child(note("Si el nombre ya existe, Brisa añade un número sin sobrescribir el archivo anterior."))),
 };
        content = if p.motion {
            content.child(list.with_animation(
                ("fade", n),
                Animation::new(Duration::from_millis(145)),
                |d, t| d.opacity(0.45 + t * 0.55),
            ))
        } else {
            content.child(list)
        };
        row()
            .size_full()
            .child(nav)
            .child(content.child(note(if self.storage_error {
                "No se guardó el cambio. Revisa settings.json y sus permisos."
            } else {
                "Los cambios se guardan automáticamente."
            })))
    }
}
