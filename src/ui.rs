use super::*;
use std::time::Duration;

#[cfg(test)]
mod tests {
    use super::overlay;

    #[test]
    fn main_overlay_keeps_theme_tint_with_transparency() {
        assert_eq!(overlay(0x000000), 0x000000f2);
        assert_eq!(overlay(0x12161e), 0x12161ef2);
        assert_eq!(overlay(0xf7f9fc), 0xf7f9fcf2);
    }
}

fn overlay(bg: u32) -> u32 {
    (bg << 8) | 0xf2
}

mod tokens {
    pub const BG: u32 = 0x000000;
    pub const FOREGROUND: u32 = 0xf5f5f7;
    pub const MUTED: u32 = 0xa1a1aa;
    pub const SURFACE: u32 = 0x0a0a0a;
    pub const BORDER: u32 = 0x27272a;
    pub const ACCENT: u32 = 0x4f8cff;
    pub const TINT: u32 = 0x14223d;
    pub const MARK: u32 = 0xb3ccff;
}
pub(crate) struct TooltipView {
    pub(crate) text: String,
}

impl Render for TooltipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(460.))
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(rgb(0x18181b))
            .border_1()
            .border_color(rgb(0x3f3f46))
            .text_color(rgb(0xf4f4f5))
            .text_size(px(12.))
            .whitespace_normal()
            .child(self.text.clone())
    }
}

fn row() -> Div {
    div().flex().items_center().gap_2().min_w_0()
}
fn fade(view: Div, enabled: bool, id: (&'static str, usize)) -> AnyElement {
    if enabled {
        view.with_animation(id, Animation::new(Duration::from_millis(155)), |d, t| {
            d.opacity(1. - 0.65 * (1. - t).powi(2))
        })
        .into_any_element()
    } else {
        view.into_any_element()
    }
}
pub(crate) fn indicator(
    value: Option<f32>,
    motion: bool,
    active: bool,
    edge: u32,
    accent: u32,
    id: (&'static str, u64),
) -> Div {
    let bar = div().h_full().rounded_full().bg(rgb(accent));
    div()
        .w_full()
        .h(px(6.))
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(edge))
        .child(match value {
            Some(percent) => {
                let fill = bar.w(relative(percent.clamp(0., 1.)));
                if motion && active && percent > 0. && percent < 1. {
                    fill.with_animation(
                        id,
                        Animation::new(Duration::from_millis(900)).repeat(),
                        |d, t| {
                            let pulse = 0.78 + 0.22 * (t * std::f32::consts::PI).sin();
                            d.opacity(pulse)
                        },
                    )
                    .into_any_element()
                } else {
                    fill.into_any_element()
                }
            }
            None if motion => bar
                .w(relative(0.28))
                .with_animation(
                    id,
                    Animation::new(Duration::from_millis(1700)).repeat(),
                    |d, t| d.ml(relative(0.36 * (1. - (t * std::f32::consts::TAU).cos()))),
                )
                .into_any_element(),
            None => bar.w_full().opacity(0.4).into_any_element(),
        })
}
impl Render for Brisa {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "qa")]
        qa::count_render();
        self.nav.controls.borrow_mut().clear();
        self.accessibility_tree(w, cx);
        let amoled = self.prefs.theme == 3;
        let dark = amoled
            || self.prefs.theme == 2
            || self.prefs.theme == 0
                && matches!(
                    w.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
        let view = w.viewport_size();
        let width = f32::from(view.width);
        let inset = if w.is_fullscreen() { 0. } else { TITLEBAR };
        let height = f32::from(view.height) - inset;
        let compact = width < WIDE || (self.prefs.large && width < 830.);

        let narrow = width < 530.;
        let main_width = (width - if compact { SIDEBAR_COMPACT } else { SIDEBAR }).max(0.);
        let short = height < 440.;
        let dense = short && self.media.len() > 1;
        let pad = if narrow {
            12.
        } else if short || compact {
            18.
        } else {
            26.
        };
        let editor_narrow = main_width - pad * 2. < 440.;
        let (bg, ink, muted, panel, edge, accent, tint, mark) = if amoled {
            (
                tokens::BG,
                tokens::FOREGROUND,
                tokens::MUTED,
                tokens::SURFACE,
                tokens::BORDER,
                tokens::ACCENT,
                tokens::TINT,
                tokens::MARK,
            )
        } else if dark {
            (
                0x12161e, 0xf3f7fc, 0xadbacc, 0x1d2430, 0x303b4c, 0x295fcd, 0x223859, 0x9fc9ff,
            )
        } else {
            (
                0xf7f9fc, 0x172338, 0x55657c, 0xffffff, 0xdfe6f0, 0x245ad0, 0xe5efff, 0x194bae,
            )
        };
        let (muted, edge) = if self.prefs.contrast {
            (ink, ink)
        } else {
            (muted, edge)
        };
        self.nav.ring = [accent, if dark { 0xffffff } else { 0x091730 }];
        let base = div()
            .size_full()
            .pt(px(inset))
            .flex()
            .bg(rgba(0x00000000))
            .text_color(rgb(ink))
            .font_family("Inter")
            .text_size(px(if self.prefs.large { 16. } else { 14. }))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(Self::files_dropped))
            .child(self.sidebar([muted, panel, edge, accent], compact, dark, cx));
        let base = if inset > 0. {
            base.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(inset))
                    .bg(rgb(bg)),
            )
        } else {
            base
        };
        #[cfg(target_os = "macos")]
        let base = self.menu_actions(base, cx);
        let main_bg = rgba(overlay(bg));
        if let Some(section) = self.section {
            return base.child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .bg(main_bg)
                    .child(self.preferences(
                        section,
                        [ink, muted, panel, edge, accent],
                        compact,
                        cx,
                    )),
            );
        }
        if !self.downloads.is_empty() && !self.queue_hidden {
            return base.child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .bg(main_bg)
                    .child(self.queue_page(
                        [bg, ink, muted, panel, edge, accent, tint, mark],
                        compact,
                        width,
                        cx,
                    )),
            );
        }

        let busy = self.job.is_some();
        let preview = !self.title.is_empty() && self.saved.is_none();
        let home =
            self.ready && !preview && self.saved.is_none() && !busy && self.message.is_empty();
        let gif = self.catalog.is_gif();
        let motion = self.prefs.motion;
        let button = |a: Action, label: String, active: bool| {
            let primary = a == Action::Primary || a == Action::Setup;
            let solid = primary || (active && self.prefs.contrast);
            let disabled = (busy && a != Action::Primary) || (self.checking && a == Action::Setup);
            let name = match a {
                Action::Clear => tr("Borrar enlace"),
                Action::EditLink(i) => {
                    format!("{} {}", tr("Editar enlace"), i + 1)
                }
                Action::RemoveLink(i) => {
                    format!("{} {}", tr("Quitar enlace"), i + 1)
                }
                Action::DownloadDraft => tr("Descargar enlaces"),
                Action::RemoveQueued(i) => {
                    format!("{} {}", tr("Quitar de la cola"), self.link_number + i + 1)
                }
                Action::Folder => format!("{}: {}", tr("Destino"), self.prefs.destination()),
                _ => tr(&label),
            };
            let icon_only = label == "×";
            let height = if dense {
                27.
            } else if short {
                30.
            } else {
                34.
            };
            row()
                .id(SharedString::from(format!("{a:?}")))
                .justify_center()
                .h(px(height))
                .when(icon_only, |d| {
                    d.w(px(height))
                        .text_size(px(20.))
                        .line_height(px(height - 2.))
                })
                .px(px(if icon_only { 0. } else { 8. }))
                .rounded_lg()
                .max_w_full()
                .bg(if solid {
                    glass(accent, 0xf2)
                } else if active {
                    glass(tint, 0xf2)
                } else {
                    glass(panel, 0xe8)
                })
                .text_color(rgb(if solid {
                    0xffffff
                } else if active {
                    mark
                } else {
                    ink
                }))
                .font_weight(if active || solid {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .border_1()
                .border_color(if solid {
                    glass(0xffffff, 0x24)
                } else {
                    glass(if active { mark } else { edge }, 0xb8)
                })
                .when(!disabled, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.border_color(glass(if solid { 0xffffff } else { mark }, 0xd0)))
                        .on_click(cx.listener(move |s, _, w, cx| s.click(a, w, cx)))
                        .child(self.nav.control(a, name, active && !primary))
                })
                .when(disabled, |d| d.opacity(0.65))
                .child(div().min_w_0().truncate().child(tr(&label)))
        };
        let checkbox = |a: Action, label: String, checked: bool| {
            row()
                .id(SharedString::from(format!("check-{a:?}")))
                .gap_2()
                .h(px(30.))
                .px_2()
                .rounded_lg()
                .cursor_pointer()
                .when(checked, |d| d.bg(glass(tint, 0xcc)))
                .hover(|d| d.bg(glass(panel, 0xd8)))
                .on_click(cx.listener(move |s, _, w, cx| s.click(a, w, cx)))
                .child(
                    div()
                        .size(px(17.))
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if checked {
                            glass(accent, 0xf2)
                        } else {
                            glass(panel, 0xe8)
                        })
                        .border_1()
                        .border_color(if checked {
                            glass(accent, 0xf2)
                        } else {
                            glass(muted, 0x88)
                        })
                        .when(checked, |d| {
                            d.child(
                                div()
                                    .text_color(rgb(0xffffff))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("✓"),
                            )
                        }),
                )
                .child(
                    div()
                        .text_color(rgb(if checked { ink } else { muted }))
                        .child(tr(&label)),
                )
                .child(self.nav.control(a, tr(&label), checked))
        };
        let label = if self.batch_edit {
            "Aplicar"
        } else if self.editing_link.is_some() {
            "Guardar"
        } else if self.job.is_some() {
            "Cancelar"
        } else if self.saved.is_some() {
            if cfg!(target_os = "macos") {
                "Ver en Finder"
            } else {
                "Ver en carpeta"
            }
        } else if self.title.is_empty() {
            if self.input.is_empty() && self.draft.is_empty() {
                if cfg!(target_os = "macos") {
                    "Pegar  ⌘V"
                } else {
                    "Pegar  Ctrl+V"
                }
            } else {
                "Descargar"
            }
        } else if !self.queue.is_empty() || self.included.iter().filter(|&&v| v).count() > 1 {
            "Descargar cola"
        } else if gif {
            "Descargar GIF"
        } else if self.catalog.has_photo() {
            "Descargar foto"
        } else {
            "Descargar  ↓"
        };

        let input_height = 44. + ((self.input.len() as f32 / 64.).floor().min(4.)) * 18.;
        let field = row()
            .flex_1()
            .min_w_0()
            .min_h(px(44.))
            .h(px(input_height))
            .overflow_hidden()
            .bg(rgb(panel))
            .border_1()
            .border_color(rgb(if self.selected { mark } else { muted }))
            .rounded_xl()
            .pl_3()
            .pr_1()
            .when(!busy, |d| {
                d.child(self.nav.control(
                    Action::Input,
                    if self.prefs.mask && !self.input.is_empty() {
                        tr("Enlace oculto")
                    } else {
                        tr("Pega un enlace público")
                    },
                    false,
                ))
            })
            .when(!narrow, |d| {
                d.child(
                    icon("link.svg")
                        .size(px(18.))
                        .flex_shrink_0()
                        .text_color(rgb(muted)),
                )
            })
            .child(
                div()
                    .id("link-input")
                    .cursor_text()
                    .on_click(cx.listener(|s, _, w, cx| s.click(Action::Input, w, cx)))
                    .min_w_0()
                    .line_clamp(4)
                    .flex_1()
                    .text_color(rgb(if self.input.is_empty() { muted } else { ink }))
                    .child(if self.input.is_empty() {
                        tr("Pega un enlace público")
                    } else if self.prefs.mask {
                        tr("Enlace oculto")
                    } else {
                        self.input.clone()
                    }),
            )
            .when(!self.input.is_empty() && !busy, |d| {
                d.child(
                    button(Action::Clear, "×".into(), false)
                        .text_size(px(19.))
                        .flex_shrink_0(),
                )
            });
        let editor = if self.batch_edit {
            row()
                .w_full()
                .flex_shrink_0()
                .justify_end()
                .child(button(Action::CancelEdit, "Cancelar".into(), false))
                .child(
                    button(Action::Primary, label.into(), true)
                        .flex_shrink_0()
                        .h(px(if editor_narrow { 36. } else { 44. }))
                        .rounded_xl()
                        .when(!narrow, |d| d.px_4()),
                )
        } else if editor_narrow {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .flex_shrink_0()
                .min_w_0()
                .child(field)
                .child(
                    button(Action::Primary, label.into(), true)
                        .w_full()
                        .h(px(38.))
                        .rounded_xl(),
                )
        } else {
            row().w_full().flex_shrink_0().min_w_0().child(field).child(
                button(Action::Primary, label.into(), true)
                    .flex_shrink_0()
                    .h(px(44.))
                    .rounded_xl()
                    .when(!narrow, |d| d.px_4()),
            )
        };
        let draft_section = || {
            let mut list = div().w_full().flex().flex_col().gap_2().pt_1();
            if self.draft.is_empty() {
                return list;
            }
            list = list.child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ink))
                            .child(format!("{} · {}", tr("Enlaces"), self.draft.len())),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .child(button(
                                Action::BatchEdit,
                                "Opciones en lote".into(),
                                self.batch_edit,
                            ))
                            .child(button(Action::DownloadDraft, tr("Descargar enlaces"), true)),
                    ),
            );
            if self.batch_edit || self.editing_link.is_some() {
                let title = if self.batch_edit {
                    tr("Opciones en lote")
                } else {
                    format!(
                        "{} {}",
                        tr("Editar opciones"),
                        self.editing_link.map(|i| i + 1).unwrap_or_default()
                    )
                };
                let mut qualities = row().flex_wrap().gap_1().child(
                    div()
                        .text_color(rgb(muted))
                        .mr_1()
                        .child(tr("Calidad de vídeo")),
                );
                for (n, label) in LABELS.iter().enumerate() {
                    qualities = qualities.child(button(
                        Action::DraftQuality(n),
                        (*label).to_string(),
                        !self.edit_audio && self.edit_quality == n,
                    ));
                }
                let mut formats = row().flex_wrap().gap_1().child(
                    div()
                        .text_color(rgb(muted))
                        .mr_1()
                        .child(tr("Formato de audio")),
                );
                for (n, label) in AUDIO.iter().enumerate() {
                    formats = formats.child(button(
                        Action::DraftAudioFormat(n),
                        (*label).to_string(),
                        self.edit_audio && self.edit_audio_format == n,
                    ));
                }
                list = list.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded_xl()
                        .bg(glass(panel, 0xf0))
                        .border_1()
                        .border_color(glass(edge, 0xc8))
                        .child(
                            row()
                                .justify_between()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ink))
                                        .child(title),
                                )
                                .child(button(Action::CancelEdit, "Cancelar".into(), false)),
                        )
                        .child(
                            row()
                                .flex_wrap()
                                .gap_2()
                                .child(checkbox(
                                    Action::DraftAudio(!self.edit_audio),
                                    "Audio".into(),
                                    self.edit_audio,
                                ))
                                .when(self.batch_edit, |d| {
                                    d.child(div().text_size(px(12.)).text_color(rgb(muted)).child(
                                        format!(
                                            "{} {}",
                                            tr("Se aplicará a los enlaces:"),
                                            self.draft.len()
                                        ),
                                    ))
                                })
                                .when(!self.batch_edit, |d| {
                                    d.child(checkbox(
                                        Action::DraftApplyAll(!self.edit_apply_all),
                                        "Aplicar a todos los enlaces".into(),
                                        self.edit_apply_all,
                                    ))
                                }),
                        )
                        .child(qualities)
                        .child(formats),
                );
            }
            for (i, link) in self.draft.iter().enumerate() {
                let summary = if link.options.audio {
                    format!(
                        "{} · {}",
                        tr("Audio"),
                        tr(AUDIO[link.options.audio_format.min(AUDIO.len() - 1)])
                    )
                } else {
                    format!(
                        "{} · {}",
                        tr("Vídeo"),
                        tr(LABELS[link.options.quality.min(LABELS.len() - 1)])
                    )
                };
                let make_url = || -> AnyElement {
                    if self.prefs.mask {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(ink))
                            .child(tr("Enlace oculto"))
                            .into_any_element()
                    } else {
                        let tip = link.url.clone();
                        div()
                            .id(SharedString::from(format!("draft-url-{i}")))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .truncate()
                            .text_color(rgb(ink))
                            .child(link.url.clone())
                            .tooltip(move |_, cx| {
                                cx.new(|_| TooltipView { text: tip.clone() }).into()
                            })
                            .into_any_element()
                    }
                };
                let platform_badge = div()
                    .px_2()
                    .py(px(2.))
                    .rounded_md()
                    .bg(glass(tint, 0xf2))
                    .text_color(rgb(mark))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_shrink_0()
                    .child(queue::platform(&link.url));
                let options_badge = div()
                    .px_2()
                    .py(px(2.))
                    .rounded_md()
                    .bg(glass(panel, 0xf0))
                    .border_1()
                    .border_color(glass(edge, 0x80))
                    .text_color(rgb(muted))
                    .text_size(px(11.))
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .child(summary);
                let edit = button(
                    Action::EditLink(i),
                    "Editar".into(),
                    self.editing_link == Some(i),
                )
                .flex_shrink_0();
                let remove = button(Action::RemoveLink(i), "×".into(), false).flex_shrink_0();
                let card = div()
                    .w_full()
                    .min_w_0()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(glass(panel, 0xee))
                    .border_1()
                    .border_color(glass(edge, 0xb8));
                list = list.child(if editor_narrow {
                    card.flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            row()
                                .flex_wrap()
                                .w_full()
                                .child(platform_badge)
                                .child(options_badge)
                                .child(edit)
                                .child(remove),
                        )
                        .child(make_url())
                } else {
                    card.flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(platform_badge)
                        .child(make_url())
                        .child(options_badge)
                        .child(edit)
                        .child(remove)
                });
            }
            list
        };
        let destination = row()
            .w_full()
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(edge))
            .py(px(if short { 6. } else { 14. }))
            .child(icon("downloads.svg").flex_shrink_0().text_color(rgb(muted)))
            .when(!narrow, |d| {
                d.child(div().text_color(rgb(muted)).child(tr("Destino")))
            })
            .child({
                let path = self.prefs.destination();
                let tip = path.clone();
                div()
                    .id("destination-path")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(path)
                    .tooltip(move |_, cx| cx.new(|_| TooltipView { text: tip.clone() }).into())
            })
            .child(button(Action::Folder, "Cambiar…".into(), false).flex_shrink_0());
        let mut page = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .max_w(px(780.))
            .min_w_0()
            .overflow_x_hidden()
            .px(px(pad));
        let mut content = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .overflow_x_hidden()
            .flex_shrink_0()
            .gap(px(if dense {
                5.
            } else if short {
                7.
            } else {
                10.
            }))
            .py(px(if short { 6. } else { 14. }));
        if home {
            content = content
                .flex_grow()
                .justify_center()
                .items_center()
                .when(!short, |d| {
                    d.child(
                        row()
                            .gap_3()
                            .child(logo().size(px(if narrow { 50. } else { 68. })))
                            .child(wordmark(dark, if narrow { 135. } else { 186. })),
                    )
                })
                .when(short, |d| d.child(wordmark(dark, 116.)))
                .child(
                    div()
                        .text_center()
                        .text_color(rgb(muted))
                        .text_size(px(if self.prefs.large { 16. } else { 14. }))
                        .child(tr(
                            "Pega uno o varios enlaces, incluso mezclados con texto.",
                        )),
                )
                .child(editor.mt_2())
                .child(draft_section())
                .when(!self.downloads.is_empty(), |d| {
                    d.child(
                        button(
                            Action::ShowQueue,
                            format!("{}  {}", tr("Ver cola"), self.downloads.len()),
                            false,
                        )
                        .px_3(),
                    )
                })
                .when(!short, |d| {
                    d.child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(if self.prefs.large { 14. } else { 12. }))
                            .text_color(rgb(muted))
                            .child(tr("All your favorite platforms. One place to download.")),
                    )
                });
        } else {
            let queued = !self.queue.is_empty() || self.link_number > 1;
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .flex_shrink_0()
                    .pt(px(pad))
                    .when(!short || queued, |d| {
                        d.child(
                            row()
                                .justify_between()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(if narrow || short { 18. } else { 24. }))
                                        .child(tr(if self.saved.is_some() {
                                            "Descarga completada"
                                        } else {
                                            "Nueva descarga"
                                        })),
                                )
                                .when(queued, |d| {
                                    d.child(
                                        button(
                                            Action::Queue,
                                            format!(
                                                "{}  {}/{}{}",
                                                tr("En cola"),
                                                self.link_number,
                                                self.link_number + self.queue.len(),
                                                if self.queue.is_empty() {
                                                    ""
                                                } else if self.queue_open {
                                                    "  −"
                                                } else {
                                                    "  +"
                                                }
                                            ),
                                            self.queue_open,
                                        )
                                        .flex_shrink_0(),
                                    )
                                }),
                        )
                    })
                    .child(editor)
                    .child(draft_section()),
            );
        }
        if self.queue_open {
            for (i, link) in self.queue.iter().enumerate() {
                content = content.child(
                    row()
                        .w_full()
                        .child(
                            div()
                                .text_color(rgb(muted))
                                .child(format!("{:02}", self.link_number + i + 1)),
                        )
                        .child(if self.prefs.mask {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(tr("Enlace oculto"))
                                .into_any_element()
                        } else {
                            let tip = link.clone();
                            div()
                                .id(SharedString::from(format!("queued-url-{i}")))
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .truncate()
                                .child(link.clone())
                                .tooltip(move |_, cx| {
                                    cx.new(|_| TooltipView { text: tip.clone() }).into()
                                })
                                .into_any_element()
                        })
                        .child(button(Action::RemoveQueued(i), "×".into(), false).flex_shrink_0()),
                );
            }
        }
        if !home && !preview {
            content = content.flex_grow().justify_center().items_center();
            if !self.ready {
                let detail = if MANAGED {
                    tr(
                        "Instala yt-dlp, FFmpeg, FFprobe y Deno desde sus proveedores. Brisa verificará cada descarga antes de usarla.",
                    )
                } else {
                    tr(
                        "Instala yt-dlp, FFmpeg, FFprobe y Deno en el PATH del sistema. Después comprueba los componentes.",
                    )
                };
                content = content
                    .when(!short, |d| d.child(logo().size(px(64.))))
                    .child(
                        div()
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(19.))
                            .child(tr("Prepara Brisa para descargar")),
                    )
                    .child(div().text_center().text_color(rgb(muted)).child(detail))
                    .child(
                        button(
                            Action::Setup,
                            if self.checking {
                                "Verificando…"
                            } else if MANAGED {
                                "Instalar componentes"
                            } else {
                                "Comprobar componentes"
                            }
                            .into(),
                            true,
                        )
                        .px_3(),
                    )
                    .when(!self.update.is_empty(), |d| {
                        d.child(
                            div()
                                .text_center()
                                .text_size(px(13.))
                                .text_color(rgb(muted))
                                .child(tr(&self.update)),
                        )
                    });
            } else if busy {
                let skeleton = row()
                    .w_full()
                    .gap_3()
                    .child(
                        div()
                            .w(px(if narrow { 72. } else { 144. }))
                            .h(px(if narrow { 46. } else { 81. }))
                            .rounded_lg()
                            .bg(rgb(edge)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_2()
                            .child(
                                div()
                                    .w(relative(0.82))
                                    .h(px(14.))
                                    .rounded_md()
                                    .bg(rgb(edge)),
                            )
                            .child(
                                div()
                                    .w(relative(0.55))
                                    .h(px(10.))
                                    .rounded_md()
                                    .bg(rgb(edge)),
                            ),
                    );
                content = content.child(fade(skeleton, motion, ("loading", 0)));
            } else {
                let completed = self.saved.is_some();
                let completed_icon = div()
                    .relative()
                    .child(logo().size(px(if short { 58. } else { 68. })))
                    .child(
                        div()
                            .absolute()
                            .right(px(0.))
                            .bottom(px(0.))
                            .size(px(24.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(glass(accent, 0xf2))
                            .border_2()
                            .border_color(rgb(panel))
                            .child(
                                solid_icon("downloads.svg")
                                    .size(px(13.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    );
                content = content
                    .when(completed, |d| d.child(completed_icon))
                    .when(!completed && !short, |d| d.child(logo().size(px(68.))))
                    .child(
                        div()
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .child(if completed {
                                tr("Descarga completada")
                            } else {
                                tr(&self.message)
                            }),
                    );
            }
        }
        if preview {
            let mut picker = div().flex().flex_wrap().items_center().gap_2();
            if self.media.len() > 1 {
                for (i, &included) in self.included.iter().enumerate() {
                    picker = picker.child(button(
                        Action::Show(i),
                        format!(
                            "{}{}{}",
                            i + 1,
                            if self.media[i].is_gif() { " GIF" } else { "" },
                            if included { " ✓" } else { "" }
                        ),
                        self.showing == i,
                    ));
                }
                picker = picker.child(button(
                    Action::Include,
                    if self.included[self.showing] {
                        "Excluir"
                    } else {
                        "Incluir"
                    }
                    .into(),
                    false,
                ));
            }

            let thumb_w = if dense {
                68.
            } else if narrow || short {
                84.
            } else if self.advanced {
                134.
            } else {
                160.
            };
            let thumb = div()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .w(px(thumb_w))
                .h(px(thumb_w * 9. / 16.))
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(bg))
                .map(|d| match &self.thumbnails[self.showing] {
                    Some(image) => d.child(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
                    None => d.child(
                        icon(if self.audio && !gif {
                            "audio.svg"
                        } else {
                            "video.svg"
                        })
                        .text_color(rgb(muted)),
                    ),
                });
            let summary = row()
                .w_full()
                .gap_3()
                .bg(rgb(panel))
                .rounded_xl()
                .border_1()
                .border_color(rgb(edge))
                .p(px(if dense {
                    4.
                } else if short {
                    6.
                } else {
                    10.
                }))
                .child(thumb)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .w_full()
                                .line_clamp(if short { 1 } else { 2 })
                                .text_size(px(if narrow || short { 15. } else { 17. }))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.title.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(if self.prefs.large { 15. } else { 13. }))
                                .text_color(rgb(muted))
                                .child(tr(&self.info)),
                        ),
                );
            content = content
                .when(self.media.len() > 1, |d| d.child(picker))
                .child(fade(summary, motion, ("media", self.showing)));
            if self.catalog.has_photo() {
                let detail = self
                    .catalog
                    .photo()
                    .map(|s| {
                        if s.width.min(s.height) > 0 {
                            format!("{} × {}", s.width, s.height)
                        } else {
                            tr("Foto")
                        }
                    })
                    .unwrap_or_else(|| tr("Foto"));
                content = content.child(
                    row()
                        .flex_wrap()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .bg(rgb(tint))
                                .text_color(rgb(mark))
                                .rounded_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Foto")),
                        )
                        .child(div().text_color(rgb(muted)).child(detail)),
                );
            } else if gif {
                let choice = self.catalog.video(&self.prefs, 0);
                content = content.child(
                    row()
                        .flex_wrap()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .bg(rgb(tint))
                                .text_color(rgb(mark))
                                .rounded_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("GIF animado")),
                        )
                        .when_some(choice.filter(|s| s.width.min(s.height) > 0), |d, s| {
                            d.child(format!("{} × {}", s.width, s.height))
                        })
                        .child(div().text_color(rgb(muted)).child(tr("Bucle infinito"))),
                );
            } else {
                let mut modes = div().flex().flex_wrap().items_center().gap_2();
                if self.video_allowed {
                    modes = modes.child(button(Action::Video, "Vídeo".into(), !self.audio))
                }
                if self.has_audio {
                    modes = modes.child(button(Action::Audio, "Audio".into(), self.audio))
                }
                let mut choices = row().flex_wrap().gap_1().child(
                    div().text_color(rgb(muted)).mr_1().child(tr(if self.audio {
                        "Formato"
                    } else {
                        "Calidad"
                    })),
                );
                let detail = if self.audio {
                    for (n, label) in AUDIO.iter().enumerate() {
                        choices = choices.child(button(
                            Action::Quality(n),
                            label.to_string(),
                            self.audio_format == n,
                        ))
                    }
                    if self.audio_format == 0 {
                        "Sin conversión".into()
                    } else if self.audio_format == 3 {
                        "WAV PCM".into()
                    } else {
                        format!("{} kb/s", settings::RATES[self.prefs.bitrate])
                    }
                } else {
                    for &n in &self.resolutions {
                        choices = choices.child(button(
                            Action::Quality(n),
                            LABELS[n].to_string(),
                            self.quality == n,
                        ))
                    }
                    self.catalog
                        .video(&self.prefs, self.quality)
                        .map(|s| {
                            let format = ["MP4 / MKV", "MP4", "MKV"][self.prefs.container];
                            let detail = s.detail();
                            if detail.is_empty() {
                                format.to_owned()
                            } else if width < 510. {
                                detail
                            } else {
                                format!("{detail}  ·  {format}")
                            }
                        })
                        .unwrap_or_else(|| "Sin pistas MP4 · Cambia a Auto en Ajustes".into())
                };
                modes = modes.child(
                    div()
                        .ml_auto()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .max_w_full()
                        .overflow_hidden()
                        .text_size(px(13.))
                        .text_color(rgb(muted))
                        .child(tr(&detail)),
                );
                let technical = if self.audio {
                    self.catalog.audio(&self.prefs)
                } else {
                    self.catalog.video(&self.prefs, self.quality)
                }
                .map(|s| self.catalog.details(&s))
                .unwrap_or_default();
                let advanced = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(button(
                        Action::Advanced,
                        if self.advanced {
                            "Menos opciones"
                        } else {
                            "Opciones avanzadas"
                        }
                        .into(),
                        self.advanced,
                    ))
                    .children(technical.split(" · ").filter(|v| !v.is_empty()).map(|v| {
                        div()
                            .flex_shrink_0()
                            .max_w_full()
                            .truncate()
                            .text_color(rgb(muted))
                            .text_size(px(12.))
                            .child(v.to_owned())
                    }));

                content =
                    content
                        .child(modes)
                        .child(choices)
                        .child(advanced)
                        .when(self.advanced, |d| {
                            let options =
                                |label: &str, key: OptionKey, names: &[&str], selected: usize| {
                                    let mut line =
                                        div().flex().items_center().flex_wrap().gap_2().child(
                                            div()
                                                .flex_shrink_0()
                                                .whitespace_nowrap()
                                                .text_color(rgb(muted))
                                                .child(tr(label)),
                                        );
                                    for (i, name) in names.iter().enumerate() {
                                        line = line.child(button(
                                            Action::Change(key, i),
                                            (*name).into(),
                                            selected == i,
                                        ));
                                    }
                                    line
                                };
                            if self.audio {
                                d.child(options(
                                    "Bitrate · kb/s",
                                    OptionKey::Bitrate,
                                    &settings::RATES,
                                    self.prefs.bitrate,
                                ))
                            } else {
                                d.child(options(
                                    "Contenedor",
                                    OptionKey::Container,
                                    &["Auto", "MP4", "MKV"],
                                    self.prefs.container,
                                ))
                                .child(options(
                                    "Códec preferido",
                                    OptionKey::Codec,
                                    &settings::CODECS,
                                    self.prefs.codec,
                                ))
                            }
                        });
            }
        }

        page = page.child(
            div()
                .id("main-scroll")
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .min_w_0()
                .min_h_0()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .child(content),
        );
        let status = if self.storage_error && self.message.is_empty() {
            Some("No se guardaron los ajustes.")
        } else if !self.message.is_empty()
            && (busy
                || preview
                || self.saved.is_some()
                || !self.ready
                || !self.draft.is_empty()
                || self.editing_link.is_some()
                || (!self.input.is_empty() && !home))
        {
            Some(self.message.as_str())
        } else {
            None
        };
        page = page.when_some(status, |d, msg| {
            d.child(
                div()
                    .flex_shrink_0()
                    .pb_2()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(busy, |d| {
                        d.child(indicator(
                            progress(msg),
                            motion,
                            busy,
                            edge,
                            accent,
                            ("main-progress", 0),
                        ))
                    })
                    .child(
                        div()
                            .line_clamp(2)
                            .text_size(px(if self.prefs.large { 15. } else { 13. }))
                            .text_color(rgb(if busy { ink } else { muted }))
                            .child(tr(msg)),
                    ),
            )
        });
        base.child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .justify_center()
                .bg(main_bg)
                .child(page.child(destination)),
        )
    }
}
