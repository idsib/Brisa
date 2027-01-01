use super::*;
use crate::ui::{TooltipView, indicator};
use downloads::{JobView, Status};

const ROW_HEIGHT: f32 = 156.;

impl Brisa {
    pub fn queue_page(
        &self,
        [bg, ink, muted, panel, edge, accent, _tint, mark]: [u32; 8],
        compact: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = [bg, ink, muted, panel, edge, accent, _tint, mark];
        let row = || div().flex().items_center().gap_2();
        let button = |action: Action, label: String, accessible: String, primary: bool| {
            self.queue_button(action, label, accessible, primary, colors, cx)
        };
        let (fraction, percent, done, total) = self.downloads.overall();
        let active = self.downloads.active();
        let list = uniform_list(
            "queue-list",
            total,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                this.downloads
                    .rows(range)
                    .iter()
                    .map(|job| this.queue_row(job, colors, compact, cx))
                    .collect()
            }),
        )
        .track_scroll(self.queue_scroll.clone())
        .size_full();
        let input = row()
            .child(
                div()
                    .id("queue-link-input")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(edge))
                    .bg(rgb(panel))
                    .cursor_text()
                    .on_click(cx.listener(|s, _, w, cx| s.click(Action::Input, w, cx)))
                    .child(
                        self.nav
                            .control(Action::Input, tr("Pega un enlace público"), false),
                    )
                    .child(div().truncate().child(if self.input.is_empty() {
                        tr("Pega uno o varios enlaces")
                    } else if self.prefs.mask {
                        tr("Enlace oculto")
                    } else {
                        self.input.clone()
                    })),
            )
            .child(button(
                Action::AddLinks,
                tr("Añadir"),
                tr("Añadir enlaces"),
                true,
            ));
        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(if compact { 19. } else { 24. }))
                            .font_weight(FontWeight::BOLD)
                            .child(tr("Cola de descargas")),
                    )
                    .child(
                        row()
                            .flex_shrink_0()
                            .gap_1()
                            .child(
                                div()
                                    .mr_1()
                                    .text_size(px(13.))
                                    .text_color(rgb(muted))
                                    .child(tr("Simultáneas")),
                            )
                            .child(button(
                                Action::Concurrency(-1),
                                "−".into(),
                                tr("Menos descargas simultáneas"),
                                false,
                            ))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.prefs.concurrency.to_string()),
                            )
                            .child(button(
                                Action::Concurrency(1),
                                "+".into(),
                                tr("Más descargas simultáneas"),
                                false,
                            )),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(8.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(rgb(edge))
                    .child(
                        div()
                            .h_full()
                            .w(relative(fraction.clamp(0., 1.)))
                            .rounded_full()
                            .bg(rgb(mark)),
                    ),
            )
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .child(div().text_size(px(14.)).text_color(rgb(ink)).child(format!(
                        "{} / {}  ·  {}%  ·  {} {}",
                        done,
                        total,
                        percent,
                        active,
                        tr("activas")
                    )))
                    .child(button(
                        Action::ClearQueue,
                        tr("Vaciar terminadas"),
                        tr("Vaciar terminadas"),
                        false,
                    ))
                    .child(button(
                        Action::Back,
                        tr("Nueva descarga"),
                        tr("Nueva descarga"),
                        false,
                    )),
            )
            .child(input)
            .when(!self.message.is_empty(), |d| {
                d.child(div().truncate().text_size(px(12.)).child(tr(&self.message)))
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(if width < 530. { 12. } else { 26. }))
            .py_4()
            .gap_3()
            .child(header)
            .child(div().relative().flex_1().min_h_0().w_full().child(list))
    }

    fn queue_row(
        &self,
        job: &JobView,
        [bg, ink, muted, panel, edge, accent, _tint, mark]: [u32; 8],
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let row = || div().flex().items_center().gap_2();
        let button = |action: Action, label: String, accessible: String, primary: bool| {
            self.queue_button(
                action,
                label,
                accessible,
                primary,
                [bg, ink, muted, panel, edge, accent, _tint, mark],
                cx,
            )
        };
        let arrow = |action: Action, glyph: &'static str, accessible: String| {
            div()
                .id(SharedString::from(format!("queue-{action:?}")))
                .relative()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .bg(rgb(panel))
                .border_1()
                .border_color(rgb(edge))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.opacity(0.82))
                .on_click(cx.listener(move |s, _, w, cx| s.act(action, w, cx)))
                .child(self.nav.control(action, accessible, false))
                .child(glyph)
        };
        let title = if job.title.is_empty() {
            if self.prefs.mask {
                tr("Enlace oculto")
            } else {
                job.url.clone()
            }
        } else {
            job.title.clone()
        };
        let status = if job.cancelling {
            tr("Cancelando…")
        } else {
            match job.status {
                Status::Queued => tr("En cola"),
                Status::Inspecting => tr("Leyendo enlace…"),
                Status::Downloading => tr("Descargando"),
                Status::Processing => tr("Procesando"),
                Status::Verifying => tr("Verificando archivo…"),
                Status::Done => tr("Completado"),
                Status::Failed => tr("Error"),
                Status::Cancelled => tr("Cancelado"),
            }
        };
        let status_color = match job.status {
            Status::Done => 0x238636,
            Status::Failed => 0xcf222e,
            Status::Cancelled => muted,
            _ => mark,
        };
        let details = match job.status {
            Status::Downloading => format!(
                "{}%  ·  {}  ·  ETA {}  ·  {}",
                job.progress.percent, job.progress.speed, job.progress.eta, job.progress.size
            ),
            Status::Processing => job.progress.speed.clone(),
            Status::Verifying => tr("Verificando archivo…"),
            Status::Done => job
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| format!("{}  ·  {}", name.to_string_lossy(), job.progress.size))
                .unwrap_or_default(),
            Status::Failed => job.error.as_deref().map(tr).unwrap_or_default(),
            Status::Queued if !self.ready => tr("Esperando componentes"),
            Status::Queued => tr("Esperando una ranura libre"),
            Status::Inspecting => tr("Obteniendo título y miniatura"),
            Status::Cancelled => tr("Descarga detenida"),
        };
        let fraction = match job.status {
            Status::Done => 1.,
            Status::Failed | Status::Cancelled => 0.,
            _ => job.progress.fraction,
        };
        let thumb = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .w(px(if compact { 50. } else { 118. }))
            .h(px(if compact { 48. } else { 66. }))
            .rounded_lg()
            .overflow_hidden()
            .bg(rgb(bg))
            .map(|d| match self.download_thumbs.get(&job.id) {
                Some(image) => d.child(img(image.clone()).size_full().object_fit(ObjectFit::Cover)),
                None => d.child(icon("video.svg").size(px(22.)).text_color(rgb(muted))),
            });
        let mut actions = row().flex_wrap().gap_2();
        if job.status == Status::Queued && !job.cancelling {
            actions = actions
                .child(arrow(
                    Action::MoveJob(job.id, -1),
                    "↑",
                    tr("Subir descarga"),
                ))
                .child(arrow(Action::MoveJob(job.id, 1), "↓", tr("Bajar descarga")));
        }
        if !job.status.terminal() && !job.cancelling {
            actions = actions.child(button(
                Action::CancelJob(job.id),
                tr("Cancelar"),
                tr("Cancelar"),
                false,
            ));
        }
        if matches!(job.status, Status::Failed | Status::Cancelled) {
            actions = actions.child(button(
                Action::RetryJob(job.id),
                tr("Reintentar"),
                tr("Reintentar"),
                true,
            ));
        }
        if job.status == Status::Queued || job.status.terminal() {
            actions = actions.child(button(
                Action::RemoveJob(job.id),
                tr("Eliminar"),
                tr("Eliminar"),
                false,
            ));
        }
        let details_row = row().flex_wrap().w_full().child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .text_color(rgb(if job.status == Status::Failed {
                    status_color
                } else {
                    muted
                }))
                .child(details),
        );
        let title_box = if self.prefs.mask {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
                .into_any_element()
        } else {
            let tip = job.url.clone();
            div()
                .id(SharedString::from(format!("queue-title-{}", job.id)))
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
                .tooltip(move |_, cx| cx.new(|_| TooltipView { text: tip.clone() }).into())
                .into_any_element()
        };
        div().h(px(ROW_HEIGHT)).pb_2().w_full().child(
            div()
                .flex()
                .gap_3()
                .p_3()
                .h_full()
                .overflow_hidden()
                .rounded_xl()
                .border_1()
                .border_color(rgb(edge))
                .bg(rgb(panel))
                .child(thumb)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            row().justify_between().w_full().child(title_box).child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(status_color))
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_md()
                                    .bg(glass(
                                        match job.status {
                                            Status::Done => 0x238636,
                                            Status::Failed => 0xcf222e,
                                            _ => accent,
                                        },
                                        0x24,
                                    ))
                                    .child(status),
                            ),
                        )
                        .child(details_row)
                        .child(indicator(
                            Some(fraction),
                            self.prefs.motion,
                            !job.status.terminal() && !job.cancelling,
                            edge,
                            match job.status {
                                Status::Done => 0x238636,
                                Status::Failed => 0xcf222e,
                                _ => accent,
                            },
                            ("queue-progress", job.id),
                        ))
                        .child(actions),
                ),
        )
    }
    fn queue_button(
        &self,
        action: Action,
        label: String,
        accessible: String,
        primary: bool,
        [ink, _muted, panel, edge, accent, ..]: [u32; 8],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .id(SharedString::from(format!("queue-{action:?}")))
            .relative()
            .h(px(32.))
            .px_3()
            .rounded_lg()
            .justify_center()
            .bg(if primary {
                glass(accent, 0xf2)
            } else {
                glass(panel, 0xe8)
            })
            .text_color(rgb(if primary { 0xffffff } else { ink }))
            .border_1()
            .border_color(if primary {
                glass(0xffffff, 0x24)
            } else {
                glass(edge, 0xb8)
            })
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.))
            .cursor_pointer()
            .hover(|d| {
                if primary {
                    d.opacity(0.88)
                } else {
                    d.bg(glass(edge, 0x88))
                }
            })
            .on_click(cx.listener(move |s, _, w, cx| s.act(action, w, cx)))
            .child(self.nav.control(action, accessible, false))
            .child(div().min_w_0().truncate().child(label))
    }
}
