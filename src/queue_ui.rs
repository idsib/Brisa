use super::*;

impl Brisa {
    pub fn queue_page(
        &self,
        [bg, ink, muted, panel, edge, accent, _tint, mark]: [u32; 8],
        compact: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let row = || div().flex().items_center().gap_2();
        let button = |action: Action, label: String, primary: bool| {
            let accessible = label.clone();
            row()
                .id(SharedString::from(format!("queue-{action:?}")))
                .relative()
                .h(px(32.))
                .px_3()
                .rounded_lg()
                .justify_center()
                .bg(rgb(if primary { accent } else { panel }))
                .text_color(rgb(if primary { 0xffffff } else { ink }))
                .border_1()
                .border_color(rgb(if primary { accent } else { edge }))
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.opacity(0.82))
                .on_click(cx.listener(move |s, _, w, cx| s.act(action, w, cx)))
                .child(self.nav.control(action, accessible, false))
                .child(div().min_w_0().truncate().child(label))
        };
        let (fraction, percent, done, total) = self.downloads.overall();
        let active = self.downloads.active();
        let cards = div().flex().flex_col().gap_2().w_full();
        for job in &self.downloads.jobs {
            let title = if job.title.is_empty() {
                job.url.clone()
            } else {
                job.title.clone()
            };
            let status = if job.cancelling() {
                tr("Cancelando…")
            } else {
                match job.status {
                    downloads::Status::Queued => tr("En cola"),
                    downloads::Status::Inspecting => tr("Leyendo enlace…"),
                    downloads::Status::Downloading => tr("Descargando"),
                    downloads::Status::Processing => tr("Procesando"),
                    downloads::Status::Done => tr("Completado"),
                    downloads::Status::Failed => tr("Error"),
                    downloads::Status::Cancelled => tr("Cancelado"),
                }
            };
            let status_color = match job.status {
                downloads::Status::Done => 0x238636,
                downloads::Status::Failed => 0xcf222e,
                downloads::Status::Cancelled => muted,
                _ => mark,
            };
            let details = match job.status {
                downloads::Status::Downloading => format!(
                    "{}%  ·  {}  ·  ETA {}",
                    job.progress.percent, job.progress.speed, job.progress.eta
                ),
                downloads::Status::Processing => job.progress.speed.clone(),
                downloads::Status::Done => job
                    .path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                downloads::Status::Failed => job.error.clone().unwrap_or_default(),
                downloads::Status::Queued => tr("Esperando una ranura libre"),
                downloads::Status::Inspecting => tr("Obteniendo título y miniatura"),
                downloads::Status::Cancelled => tr("Descarga detenida"),
            };
            let fraction = if job.status == downloads::Status::Done {
                1.
            } else if matches!(
                job.status,
                downloads::Status::Failed | downloads::Status::Cancelled
            ) {
                0.
            } else {
                job.progress.fraction
            };
            let thumb = div()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .w(px(if compact { 84. } else { 118. }))
                .h(px(if compact { 48. } else { 66. }))
                .rounded_lg()
                .overflow_hidden()
                .bg(rgb(bg))
                .map(|d| match &job.thumbnail {
                    Some(image) => {
                        d.child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
                    }
                    None => d.child(icon("video.svg").size(px(22.)).text_color(rgb(muted))),
                });
            let mut actions = row().flex_wrap().gap_2();
            if !job.status.terminal() && !job.cancelling() {
                actions = actions.child(button(Action::CancelJob(job.id), tr("Cancelar"), false));
            }
            if matches!(
                job.status,
                downloads::Status::Failed | downloads::Status::Cancelled
            ) {
                actions = actions.child(button(Action::RetryJob(job.id), tr("Reintentar"), true));
            }
            actions = actions.child(button(Action::RemoveJob(job.id), tr("Eliminar"), false));
            let details_row = row().flex_wrap().w_full().child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(if job.status == downloads::Status::Failed {
                        status_color
                    } else {
                        muted
                    }))
                    .child(details),
            );
            div()
                .flex()
                .gap_3()
                .p_3()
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
                            row()
                                .justify_between()
                                .w_full()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(status_color))
                                        .child(status),
                                ),
                        )
                        .child(details_row)
                        .child(
                            div()
                                .w_full()
                                .h(px(5.))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(rgb(edge))
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fraction.clamp(0., 1.)))
                                        .rounded_full()
                                        .bg(rgb(accent)),
                                ),
                        )
                        .child(actions),
                );
        }
        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(if compact { 19. } else { 24. }))
                            .font_weight(FontWeight::BOLD)
                            .child(tr("Cola de descargas")),
                    )
                    .child(
                        row()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(muted))
                                    .child(tr("Simultáneas")),
                            )
                            .child(button(Action::Concurrency(-1), "−".into(), false))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.prefs.concurrency.to_string()),
                            )
                            .child(button(Action::Concurrency(1), "+".into(), false)),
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
                    .justify_between()
                    .child(div().text_size(px(14.)).text_color(rgb(ink)).child(format!(
                        "{} / {}  ·  {}%  ·  {} {}",
                        done,
                        total,
                        percent,
                        active,
                        tr("activas")
                    )))
                    .child(button(Action::ClearQueue, tr("Vaciar terminadas"), false))
                    .child(button(Action::Back, tr("Nueva descarga"), false)),
            );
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
            .child(
                div()
                    .id("queue-scroll")
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .w_full()
                    .child(cards),
            )
    }
}
