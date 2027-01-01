use super::*;
use crate::ui::TooltipView;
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
const DESCRIPTIONS: [&str; 8] = [
    "Idioma, tema e icono de la aplicación.",
    "Texto, contraste y movimiento para tu comodidad.",
    "Mantén Brisa y sus componentes al día.",
    "Valores predeterminados para las descargas de vídeo.",
    "Formato y calidad para las descargas de audio.",
    "Controla qué información acompaña al archivo.",
    "Protege tus enlaces y los datos de este equipo.",
    "Carpeta, simultaneidad y comportamiento al terminar.",
];
pub const TAB_ORDER: [usize; 8] = [7, 3, 4, 5, 6, 0, 1, 2];

pub fn adjacent_section(current: usize, forward: bool) -> usize {
    let position = TAB_ORDER
        .iter()
        .position(|&index| index == current)
        .unwrap_or(0);
    let step = if forward {
        (position + 1) % TAB_ORDER.len()
    } else {
        (position + TAB_ORDER.len() - 1) % TAB_ORDER.len()
    };
    TAB_ORDER[step]
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OptionKey {
    Language,
    Theme,
    Icon,
    Contrast,
    Large,
    Motion,
    AutoCheck,
    AutoInstall,
    Tools,
    App,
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
    Aria2,
    Reveal,
    Mute,
    Subtitles,
}

impl Brisa {
    pub fn change(&mut self, key: OptionKey, index: usize) {
        use OptionKey::*;
        let p = &mut self.prefs;
        let enabled = index == 1;
        match key {
            Language => p.spanish = enabled,
            Theme => p.theme = index,
            Icon => p.icon = index,
            Contrast => p.contrast = enabled,
            Large => p.large = enabled,
            Motion => p.motion = enabled,
            Tools => p.auto_tools = enabled,
            App => p.auto_app = enabled,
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
            Aria2 => p.aria2 = enabled,
            Mute => p.mute = enabled,
            Subtitles => p.subtitles = enabled,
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
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        use OptionKey::*;
        let p = &self.prefs;
        let row = || div().flex().flex_wrap().items_center().gap_1();
        let control = |action: Action, label: &str, active: bool, group: &str| {
            let name = if group.is_empty() {
                tr(label)
            } else {
                format!("{}: {}", tr(group), tr(label))
            };
            row()
                .id(SharedString::from(format!("{action:?}-{label}")))
                .h(px(33.))
                .px_2()
                .rounded_md()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if active { 0xffffff } else { ink }))
                .bg(if active {
                    glass(accent, 0xf2)
                } else {
                    glass(panel, 0xe8)
                })
                .border_1()
                .border_color(if active {
                    glass(0xffffff, 0x24)
                } else {
                    glass(edge, 0xb8)
                })
                .max_w_full()
                .cursor_pointer()
                .hover(|d| d.border_color(glass(if active { 0xffffff } else { accent }, 0xc0)))
                .on_click(cx.listener(move |s, _, w, cx| s.click(action, w, cx)))
                .child(self.nav.control(
                    action,
                    name,
                    active && matches!(action, Action::Change(..)),
                ))
                .child(div().min_w_0().truncate().child(tr(label)))
        };
        let button = |action, label: &str, active| {
            control(
                action,
                label,
                active,
                match action {
                    Action::Tools(_) => "FFmpeg, FFprobe y Deno",
                    Action::Update(_) => "yt-dlp",
                    Action::App(_) => "Brisa",
                    _ => "",
                },
            )
        };
        let note = |s: &str| {
            div()
                .text_size(px(if p.large { 15. } else { 13. }))
                .text_color(rgb(muted))
                .child(tr(s))
        };
        let heading = |s: &str| div().font_weight(FontWeight::SEMIBOLD).child(tr(s));
        let card = || {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .min_w_0()
                .gap_2()
                .p_3()
                .bg(rgb(panel))
                .border_1()
                .border_color(rgb(edge))
                .rounded_xl()
        };
        let choose = |title: &str, key: OptionKey, labels: &[&str], value: usize| {
            let mut group = row();
            for (i, label) in labels.iter().enumerate() {
                group = group.child(control(Action::Change(key, i), label, i == value, title))
            }
            group
        };
        let line = |label: &str, key: OptionKey, labels: &[&str], value: usize| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(heading(label))
                .child(choose(label, key, labels, value).min_w_0())
        };
        let toggle = |s: &str, k: OptionKey, on: bool| line(s, k, &["No", "Sí"], on as usize);
        let mut content = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .p(px(if compact { 14. } else { 26. }))
            .child(
                row()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(if compact { 20. } else { 22. }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr(SECTIONS[n])),
                            )
                            .child(note(DESCRIPTIONS[n])),
                    )
                    .child(button(Action::Done, "Listo", false).flex_shrink_0()),
            );
        let mut list = div()
            .id(("settings", n))
            .track_scroll(&self.nav.settings)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3();
        list = match n {
            0 => {
                let mut appearance = list
                    .child(card().child(line("Idioma", Language, &["English", "Español"], p.spanish as usize)))
                    .child(card().child(heading("Tema de Brisa")).child(choose("Tema de Brisa", Theme, &["Automático", "Claro", "Oscuro", "AMOLED"], p.theme)).child(note(if p.theme == 3 { "AMOLED usa negro puro (#000000) para ahorrar energía en pantallas OLED." } else { "Automático sigue la apariencia del sistema." })));
                #[cfg(target_os = "macos")]
                {
                    let icon_preview = |i: usize, path: &'static str, label: &str| {
                        div()
                            .id(SharedString::from(format!("app-icon-{i}")))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .p_2()
                            .rounded_xl()
                            .border_1()
                            .border_color(if p.icon == i { glass(accent, 0xd8) } else { glass(edge, 0xb8) })
                            .bg(if p.icon == i { glass(accent, 0x1c) } else { glass(panel, 0xe8) })
                            .relative()
                            .cursor_pointer()
                            .hover(|d| d.border_color(glass(accent, 0xb0)))
                            .on_click(cx.listener(move |s, _, w, cx| s.click(Action::Change(Icon, i), w, cx)))
                            .child(self.nav.control(
                                Action::Change(Icon, i),
                                format!("{}: {}", tr("Icono de la aplicación"), tr(label)),
                                p.icon == i,
                            ))
                            .child(
                                img(ImageSource::Resource(Resource::Embedded(path.into())))
                                    .size(px(52.))
                                    .rounded_xl()
                                    .shadow_sm(),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(if p.icon == i { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                    .child(tr(label)),
                            )
                    };
                    appearance = appearance.child(
                        card()
                            .child(heading("Icono de la aplicación"))
                            .child(
                                row()
                                    .gap_2()
                                    .child(icon_preview(0, "icon-original.svg", "Original"))
                                    .child(icon_preview(1, "icon-claro.svg", "Claro"))
                                    .child(icon_preview(2, "icon-oscuro.svg", "Oscuro"))
                                    .child(icon_preview(3, "icon-monocromo.svg", "Monocromo")),
                            )
                            .child(note("Cambia el icono del Dock al instante y lo recuerda entre sesiones.")),
                    );
                }
                appearance
            }
            1 => list
                .child(card().child(toggle("Texto más grande", Large, p.large)).child(toggle("Más contraste", Contrast, p.contrast)).child(toggle("Animar los cambios de sección", Motion, p.motion)))
                .child(note("Tab y Mayús+Tab recorren los controles. Intro o Espacio activan la selección. ↑ y ↓ cambian de sección. Esc vuelve a la descarga.")),
            2 => list
                .when(!self.update.is_empty(), |d| d.child(card().child(note(&self.update))))
                .when(cfg!(target_os = "macos"), |d| {
                    d.when_some(self.pending_update.clone(), |d, version| {
                        d.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_3()
                                .p_4()
                                .rounded_xl()
                                .border_1()
                                .border_color(glass(accent, 0x99))
                                .bg(linear_gradient(
                                    135.,
                                    linear_color_stop(
                                        Hsla::from(rgba(((accent & 0x00ff_ffff) << 8) | 0xfa)),
                                        0.,
                                    ),
                                    linear_color_stop(
                                        Hsla::from(rgba(((panel & 0x00ff_ffff) << 8) | 0xf2)),
                                        1.,
                                    ),
                                ))
                                .child(logo().size(px(44.)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xffffff))
                                                .child(tr("Nueva versión disponible")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .text_color(glass(0xffffff, 0xdd))
                                                .child(format!("Brisa {version} · {}", tr("lista para instalar"))),
                                        ),
                                )
                                .child(
                                    div()
                                        .ml_auto()
                                        .id("install-update-banner")
                                        .flex()
                                        .items_center()
                                        .h(px(34.))
                                        .px_3()
                                        .rounded_lg()
                                        .bg(rgb(0xffffff))
                                        .text_color(rgb(0x172338))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_click(cx.listener(|s, _, w, cx| s.click(Action::App(true), w, cx)))
                                        .child(self.nav.control(
                                            Action::App(true),
                                            tr("Instalar actualización"),
                                            true,
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(tr("Instalar actualización")),
                                        ),
                                ),
                        )
                    })
                })
                .child(card().child(heading(concat!("Brisa  ", env!("CARGO_PKG_VERSION")))).child(row().child(button(Action::Release, "GitHub Releases ↗", false))))
                .child(
                    card()
                        .child(heading("yt-dlp, FFmpeg, FFprobe y Deno"))
                        .child(note("Brisa comprueba, instala y repara estos componentes automáticamente en tu perfil, sin permisos de administrador."))
                        .when(!self.checking, |d| d.child(row().child(button(Action::Setup, "Comprobar y reparar", true)))),
                )
                .when(APP_UPDATES, |d| {
                    d.child(
                        card()
                            .child(heading("Aplicación"))
                            .child(toggle("Buscar al abrir", App, p.auto_app))
                            .child(
                                row()
                                    .child(button(Action::App(false), "Buscar", true))
                                    .when(self.pending_update.is_some(), |d| {
                                        d.child(button(Action::App(true), "Instalar actualización", true))
                                    }),
                            )
                            .when(self.pending_update.is_some(), |d| {
                                d.child(note("Confirma para descargar, verificar e instalar la actualización. Brisa se reinicia la próxima vez que se abra."))
                            }),
                    )
                }),
            3 => list
                .child(card().child(heading("Resolución predeterminada")).child(choose("Resolución predeterminada", Resolution, &LABELS, p.resolution)).child(note("Si falta esa resolución, se elige la máxima compatible.")))
                .child(
                    card()
                        .child(line("Contenedor", Container, &["Auto", "MP4", "MKV"], p.container))
                        .child(line("Códec preferido", Codec, &CODECS, p.codec))
                        .child(line("Calidad", Compact, &["Mejor pista", "Menor tamaño"], p.compact as usize))
                        .child(toggle("Descargar vídeo sin audio", Mute, p.mute))
                        .child(note("Elimina el audio sin recodificar el vídeo cuando el formato lo permite. A igual resolución se prioriza el códec y después la calidad.")),
                ),
            4 => list
                .child(
                    card()
                        .child(line("Formato", AudioFormat, &AUDIO, p.audio))
                        .child(line("Bitrate · kb/s", Bitrate, &RATES, p.bitrate))
                        .child(note("Solo MP3 y AAC se convierten al bitrate elegido. Original copia la pista sin recodificar.")),
                )
                .child(card().child(line("Pista de origen", Economy, &["Mejor calidad", "Menor bitrate"], p.economy as usize)).child(note("Se aplica en modo Audio cuando hay varias pistas."))),
            5 => list.child(
                card()
                    .child(line("Metadatos", Strip, &["Conservar", "Eliminar"], p.strip as usize))
                    .child(note("Conservar copia las etiquetas compatibles del archivo. Eliminar descarta etiquetas y capítulos, no los datos técnicos del formato ni las marcas visibles.")),
            ),
            6 => list
                .child(
                    card()
                        .child(toggle("Ocultar el enlace en pantalla", Mask, p.mask))
                        .child(toggle("Guardar historial local", Remember, p.remember))
                        .child(note("Solo los últimos 10 títulos, nunca los enlaces. Al desactivarlo se borra esta lista, no tus archivos."))
                        .when(p.remember, |d| {
                            d.child(row().child(button(Action::History, if self.history { "Ocultar lista" } else { "Ver historial" }, true)).child(button(Action::Erase, "Borrar historial", false)))
                        }),
                )
                .when(self.history, |d| {
                    d.child(
                        card()
                            .when(p.history.is_empty(), |d| d.child(note("Todavía no hay descargas.")))
                            .children(p.history.iter().map(|t| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .size(px(5.))
                                            .rounded_full()
                                            .bg(rgb(accent))
                                            .flex_shrink_0(),
                                    )
                                    .child(div().min_w_0().truncate().child(t.clone()))
                            })),
                    )
                })
                .child(
                    card()
                        .child(heading("Datos en este equipo"))
                        .child(note("Sin analíticas ni cookies del navegador. Conexión directa: el servicio ve tu IP."))
                        .child(div().child(Settings::file().display().to_string())),
                ),
            _ => list
                .child(
                    card()
                        .child(heading("Carpeta de destino"))
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .truncate()
                                .text_color(rgb(muted))
                                .child(p.destination()),
                        )
                        .child(row().child(button(Action::Folder, "Elegir carpeta…", true))),
                )
                .child(
                    card().child(heading("Descargas simultáneas"))
                        .child(row()
                            .child(button(Action::Concurrency(-1), "−", false))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(p.concurrency.to_string()))
                            .child(button(Action::Concurrency(1), "+", false)))
                        .child(note("Entre 1 y 6 descargas a la vez. Las demás esperan en cola.")),
                )
                .child(card().child(toggle("Usar aria2c si está disponible", Aria2, p.aria2)))
                .child(
                    card()
                        .child(toggle(if cfg!(target_os = "macos") { "Mostrar en Finder al terminar" } else { "Mostrar en carpeta al terminar" }, Reveal, p.reveal))
                        .child(note("Si el nombre ya existe, Brisa añade un número sin sobrescribir el archivo anterior.")),
                ),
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
            .h_full()
            .flex_1()
            .min_w_0()
            .child(content.child(note(if self.storage_error {
                "No se guardó el cambio. Revisa settings.json y sus permisos."
            } else {
                "Los cambios se guardan automáticamente."
            })))
    }
    pub fn sidebar(
        &self,
        [muted, panel, edge, accent]: [u32; 4],
        compact: bool,
        dark: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ink = if dark { 0xf3f7fc } else { 0x172338 };
        let item = |action: Action,
                    id: &'static str,
                    name: &'static str,
                    label: &'static str,
                    active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .h(px(42.))
                .flex_shrink_0()
                .px(px(if compact { 0. } else { 8. }))
                .when(compact, |d| d.justify_center())
                .rounded_full()
                .text_color(rgb(ink))
                .when(active, |d| {
                    d.bg(glass(accent, if dark { 0x26 } else { 0x18 }))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active && self.job.is_none(), |d| {
                    d.hover(|d| d.bg(glass(edge, 0x66)))
                })
                .when(self.job.is_none(), |d| d.cursor_pointer())
                .when(self.job.is_some() && !active, |d| d.opacity(0.55))
                .on_click(cx.listener(move |s, _, w, cx| s.click(action, w, cx)))
                .when(self.job.is_none(), |d| {
                    d.child(self.nav.control(action, tr(label), active))
                })
                .child(
                    div()
                        .size(px(30.))
                        .rounded_lg()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(active, |d| d.bg(glass(accent, 0xf2)))
                        .child(
                            solid_icon(name)
                                .size(px(if active { 19. } else { 20. }))
                                .flex_shrink_0()
                                .text_color(rgb(if active { 0xffffff } else { muted })),
                        ),
                )
                .when(!compact, |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(if self.prefs.large { 15. } else { 14. }))
                            .child(tr(label)),
                    )
                })
                .when(compact, |d| {
                    let tip = tr(label);
                    d.tooltip(move |_, cx| cx.new(|_| TooltipView { text: tip.clone() }).into())
                })
                .when(
                    action == Action::Section(2)
                        && (self.checking || self.update.contains("Disponible:")),
                    |d| d.child("•"),
                )
        };
        let mut items = div()
            .id("sidebar-nav")
            .track_scroll(&self.nav.sidebar)
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(item(
                Action::Back,
                "nav-new-download",
                "new-download.svg",
                "Nueva descarga",
                self.section.is_none(),
            ))
            .when(!compact, |d| {
                d.child(
                    div()
                        .pl_3()
                        .mt_4()
                        .mb_1()
                        .text_size(px(12.))
                        .text_color(rgb(muted))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Ajustes")),
                )
            });
        const NAV_IDS: [&str; 8] = [
            "nav-appearance",
            "nav-accessibility",
            "nav-updates",
            "nav-video",
            "nav-audio",
            "nav-metadata",
            "nav-privacy",
            "nav-downloads",
        ];
        for i in TAB_ORDER {
            items = items.child(item(
                Action::Section(i),
                NAV_IDS[i],
                [
                    "appearance.svg",
                    "accessibility.svg",
                    "updates.svg",
                    "video.svg",
                    "audio.svg",
                    "metadata.svg",
                    "privacy.svg",
                    "downloads.svg",
                ][i],
                SECTIONS[i],
                self.section == Some(i),
            ));
        }
        let brand = div()
            .flex()
            .items_center()
            .gap_2()
            .mb_3()
            .when(compact, |d| d.justify_center())
            .when(!compact, |d| d.pl_1())
            .child(logo().size(px(42.)))
            .when(!compact, |d| d.child(wordmark(dark, 104.)));
        let mut nav = div()
            .w(px(if compact { SIDEBAR_COMPACT } else { SIDEBAR }))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .px(px(if compact { 8. } else { 12. }))
            .py_4()
            .gap_1()
            .bg(rgb(panel))
            .border_r_1()
            .border_color(rgb(edge))
            .child(brand)
            .child(items);
        if !compact {
            nav = nav.child(
                div()
                    .flex_shrink_0()
                    .px_3()
                    .pt_2()
                    .text_size(px(12.))
                    .text_color(rgb(muted))
                    .child(concat!("Brisa  ", env!("CARGO_PKG_VERSION"))),
            );
        }
        nav
    }
}

#[cfg(test)]
mod tests {
    use super::adjacent_section;

    #[test]
    fn arrows_follow_the_visible_sidebar_order_and_wrap() {
        let mut section = 0;
        let expected = [1, 2, 7, 3, 4, 5, 6, 0];
        for next in expected {
            section = adjacent_section(section, true);
            assert_eq!(section, next);
        }
        for next in [6, 5, 4, 3, 7, 2, 1, 0] {
            section = adjacent_section(section, false);
            assert_eq!(section, next);
        }
    }
}
