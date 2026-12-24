use super::*;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

actions!(
    brisa,
    [
        About,
        SettingsPanel,
        Updates,
        Hide,
        HideOthers,
        ShowAll,
        Quit,
        NewDownload,
        ChooseFolder,
        Close,
        Cut,
        CopyLink,
        Paste,
        ClearInput,
        SelectAll,
        MainView,
        Advanced,
        FullScreen,
        Start,
        Cancel,
        Queue,
        ClearQueue,
        History,
        Reveal,
        OpenFolder,
        Minimize,
        Zoom,
        ShowWindow,
        Help,
        Releases,
        ReportIssue
    ]
);

fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("cmd-,", SettingsPanel, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-n", NewDownload, None),
        KeyBinding::new("cmd-shift-o", ChooseFolder, None),
        KeyBinding::new("cmd-w", Close, None),
        KeyBinding::new("cmd-x", Cut, None),
        KeyBinding::new("cmd-c", CopyLink, None),
        KeyBinding::new("cmd-v", Paste, None),
        KeyBinding::new("cmd-a", SelectAll, None),
        KeyBinding::new("cmd-backspace", ClearInput, None),
        KeyBinding::new("cmd-1", MainView, None),
        KeyBinding::new("cmd-ctrl-f", FullScreen, None),
        KeyBinding::new("cmd-d", Start, None),
        KeyBinding::new("cmd-.", Cancel, None),
        KeyBinding::new("cmd-j", Queue, None),
        KeyBinding::new("cmd-shift-h", History, None),
        KeyBinding::new("cmd-r", Reveal, None),
        KeyBinding::new("cmd-alt-l", OpenFolder, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-0", ShowWindow, None),
        KeyBinding::new("cmd-shift-/", Help, None),
    ]
}

pub fn install(cx: &mut App) {
    cx.bind_keys(bindings());
    cx.on_action(|_: &About, _| {
        NSApplication::sharedApplication(MainThreadMarker::new().unwrap())
            .orderFrontStandardAboutPanel(None)
    });
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &ShowWindow, cx| cx.defer(show));
    cx.on_action(|_: &Quit, cx| cx.defer(quit));
    cx.on_action(|_: &Help, cx| cx.open_url("https://github.com/idsib/Brisa#use"));
    cx.on_action(|_: &Releases, cx| cx.open_url("https://github.com/idsib/Brisa/releases"));
    cx.on_action(|_: &ReportIssue, cx| cx.open_url("https://github.com/idsib/Brisa/issues/new"));
    refresh(cx);
}

fn menus() -> Vec<Menu> {
    let menu = |title: &str, items| Menu {
        name: tr(title).into(),
        items,
    };
    vec![
        menu(
            "Brisa",
            vec![
                MenuItem::action(tr("Acerca de Brisa"), About),
                MenuItem::action(tr("Buscar actualizaciones…"), Updates),
                MenuItem::separator(),
                MenuItem::action(tr("Ajustes…"), SettingsPanel),
                MenuItem::separator(),
                MenuItem::os_submenu(tr("Servicios"), SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action(tr("Ocultar Brisa"), Hide),
                MenuItem::action(tr("Ocultar las demás"), HideOthers),
                MenuItem::action(tr("Mostrar todo"), ShowAll),
                MenuItem::separator(),
                MenuItem::action(tr("Salir de Brisa"), Quit),
            ],
        ),
        menu(
            "Archivo",
            vec![
                MenuItem::action(tr("Nueva descarga"), NewDownload),
                MenuItem::action(tr("Elegir carpeta de descarga…"), ChooseFolder),
                MenuItem::separator(),
                MenuItem::action(tr("Cerrar ventana"), Close),
            ],
        ),
        menu(
            "Edición",
            vec![
                MenuItem::os_action(tr("Cortar"), Cut, OsAction::Cut),
                MenuItem::os_action(tr("Copiar"), CopyLink, OsAction::Copy),
                MenuItem::os_action(tr("Pegar"), Paste, OsAction::Paste),
                MenuItem::action(tr("Borrar enlace"), ClearInput),
                MenuItem::separator(),
                MenuItem::os_action(tr("Seleccionar todo"), SelectAll, OsAction::SelectAll),
            ],
        ),
        menu(
            "Visualización",
            vec![
                MenuItem::action(tr("Vista de descargas"), MainView),
                MenuItem::action(tr("Alternar opciones avanzadas"), Advanced),
                MenuItem::separator(),
                MenuItem::action(tr("Alternar pantalla completa"), FullScreen),
            ],
        ),
        menu(
            "Descargas",
            vec![
                MenuItem::action(tr("Iniciar descarga"), Start),
                MenuItem::action(tr("Cancelar tarea"), Cancel),
                MenuItem::separator(),
                MenuItem::action(tr("Alternar cola"), Queue),
                MenuItem::action(tr("Quitar enlaces pendientes"), ClearQueue),
                MenuItem::action(tr("Ver historial"), History),
                MenuItem::separator(),
                MenuItem::action(tr("Ver en Finder"), Reveal),
                MenuItem::action(tr("Abrir carpeta de descargas"), OpenFolder),
            ],
        ),
        menu(
            "Ventana",
            vec![
                MenuItem::action(tr("Minimizar"), Minimize),
                MenuItem::action(tr("Zoom"), Zoom),
                MenuItem::separator(),
                MenuItem::action(tr("Mostrar Brisa"), ShowWindow),
            ],
        ),
        menu(
            "Ayuda",
            vec![
                MenuItem::action(tr("Ayuda de Brisa"), Help),
                MenuItem::action(tr("Notas de las versiones"), Releases),
                MenuItem::action(tr("Informar de un problema…"), ReportIssue),
            ],
        ),
    ]
}

pub fn refresh(cx: &App) {
    cx.set_menus(menus());
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    if let Some(bar) = app.mainMenu() {
        let submenu = |i| bar.itemAtIndex(i).and_then(|item| item.submenu());
        app.setWindowsMenu(submenu(5).as_deref());
        app.setHelpMenu(submenu(6).as_deref());
    }
}

pub fn close() {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    if let Some(window) = app.mainWindow() {
        window.orderOut(None);
    }
}

pub fn show(cx: &mut App) {
    cx.activate(true);
    if let Some(window) = cx.windows().first() {
        let _ = window.update(cx, |_, w, _| w.activate_window());
    }
}

fn quit(cx: &mut App) {
    let Some(handle) = cx.windows().into_iter().find_map(|w| w.downcast::<Brisa>()) else {
        cx.quit();
        return;
    };
    let _ = handle.update(cx, |s, w, cx| {
        if s.job.is_none() {
            cx.quit();
        } else if !s.closing {
            w.activate_window();
            let answer = w.prompt(
                PromptLevel::Warning,
                &tr("¿Cancelar la tarea y salir de Brisa?"),
                Some(&tr("Se descartarán los enlaces pendientes.")),
                &[
                    PromptButton::cancel(tr("Continuar")),
                    PromptButton::new(tr("Cancelar y salir")),
                ],
                cx,
            );
            cx.spawn(async move |view, cx| {
                if answer.await == Ok(1) {
                    let _ = view.update(cx, |s, cx| {
                        if s.job.is_some() {
                            s.closing = true;
                            s.cancel();
                        } else {
                            cx.quit();
                        }
                    });
                }
            })
            .detach();
        }
    });
}

impl Brisa {
    fn can_edit_link(&self) -> bool {
        self.section.is_none()
            && !self.closing
            && (self.job.is_none() || (self.title.is_empty() && self.batch.is_none()))
    }

    pub fn menu_actions(&self, base: Div, cx: &Context<Self>) -> Div {
        let idle = self.job.is_none();
        let main = self.section.is_none();
        let edit = self.can_edit_link();
        let preview = idle && main && self.saved.is_none() && !self.title.is_empty();
        base.on_action(|_: &Close, _, _| close())
            .on_action(|_: &Minimize, w, _| w.minimize_window())
            .on_action(|_: &Zoom, w, _| w.zoom_window())
            .on_action(|_: &FullScreen, w, _| w.toggle_fullscreen())
            .on_action(cx.listener(|s, _: &OpenFolder, _, cx| cx.open_with_system(&s.prefs.folder)))
            .when(idle, |d| {
                d.on_action(
                    cx.listener(|s, _: &SettingsPanel, w, cx| s.act(Action::Settings, w, cx)),
                )
                .on_action(cx.listener(|s, _: &ChooseFolder, w, cx| s.act(Action::Folder, w, cx)))
                .on_action(cx.listener(|s, _: &NewDownload, w, cx| {
                    s.section = None;
                    s.act(Action::Clear, w, cx)
                }))
            })
            .when(idle && !self.checking, |d| {
                d.on_action(cx.listener(|s, _: &Updates, w, cx| {
                    s.act(Action::Section(2), w, cx);
                    s.act(
                        if MANAGED {
                            Action::App(false)
                        } else {
                            Action::Release
                        },
                        w,
                        cx,
                    )
                }))
            })
            .when(!main, |d| {
                d.on_action(cx.listener(|s, _: &MainView, w, cx| s.act(Action::Back, w, cx)))
            })
            .when(edit, |d| {
                d.on_action(cx.listener(|s, _: &Paste, w, cx| {
                    if s.can_edit_link() {
                        s.paste(w, cx);
                    }
                }))
            })
            .when(edit && !self.input.is_empty(), |d| {
                d.on_action(cx.listener(|s, _: &ClearInput, w, cx| s.clear_input(w, cx)))
                    .on_action(cx.listener(|s, _: &SelectAll, _, cx| {
                        s.selected = true;
                        cx.notify();
                    }))
            })
            .when(edit && self.selected && !self.input.is_empty(), |d| {
                d.on_action(cx.listener(|s, _: &CopyLink, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(s.input.clone()))
                }))
                .on_action(cx.listener(|s, _: &Cut, w, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(s.input.clone()));
                    s.clear_input(w, cx);
                }))
            })
            .when(preview && !self.catalog.is_gif(), |d| {
                d.on_action(cx.listener(|s, _: &Advanced, w, cx| s.act(Action::Advanced, w, cx)))
            })
            .when(preview && self.included.contains(&true), |d| {
                d.on_action(cx.listener(|s, _: &Start, w, cx| {
                    if s.job.is_none() && s.saved.is_none() {
                        s.act(Action::Primary, w, cx);
                    }
                }))
            })
            .when(!idle && !self.closing, |d| {
                d.on_action(cx.listener(|s, _: &Cancel, _, _| s.cancel()))
            })
            .when(main && idle && !self.queue.is_empty(), |d| {
                d.on_action(cx.listener(|s, _: &Queue, w, cx| s.act(Action::Queue, w, cx)))
                    .on_action(cx.listener(|s, _: &ClearQueue, _, cx| {
                        if s.job.is_none() {
                            s.queue.clear();
                            s.queue_open = false;
                            cx.notify();
                        }
                    }))
            })
            .when(idle && self.prefs.remember, |d| {
                d.on_action(cx.listener(|s, _: &History, w, cx| {
                    s.act(Action::Section(6), w, cx);
                    s.act(Action::History, w, cx);
                }))
            })
            .when(self.saved.is_some(), |d| {
                d.on_action(cx.listener(|s, _: &Reveal, _, cx| {
                    if let Some(path) = &s.saved {
                        cx.reveal_path(path);
                    }
                }))
            })
    }

    fn clear_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit_link() {
            return;
        }
        self.cancel();
        self.job = None;
        self.act(Action::Clear, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{MenuItem, bindings, menus};

    #[test]
    fn native_shortcuts_are_unique_and_have_menu_items() {
        let menus = menus();
        assert_eq!(menus.len(), 7);
        let bindings = bindings();
        for (index, binding) in bindings.iter().enumerate() {
            assert_eq!(binding.keystrokes().len(), 1);
            assert!(
                bindings[..index]
                    .iter()
                    .all(|b| b.keystrokes() != binding.keystrokes())
            );
            let matches = menus.iter().flat_map(|m| &m.items).filter(|item| {
                matches!(item, MenuItem::Action { action, .. } if action.partial_eq(binding.action()))
            });
            assert_eq!(matches.count(), 1, "{}", binding.action().name());
        }
    }
}
