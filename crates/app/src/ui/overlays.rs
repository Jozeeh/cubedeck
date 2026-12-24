//! Modales: nuevo proyecto, asistente de instancia, confirmaciones, búsqueda
//! y avisos. También el widget de entrada de texto.

use std::fs;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{div, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window};

use super::*;
use crate::theme::*;

impl CubeDeck {
    /// Campo de texto de una línea controlado por `Field`.
    pub fn render_input(
        &self,
        field: Field,
        placeholder: &str,
        width: f32,
        mono: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focused = self.focus_field(&field);
        let buf = self.inputs.get(&field).cloned().unwrap_or_default();
        let value = buf.text;
        let empty = value.is_empty();
        let caret_visible = focused && self.caret_on;
        let collapse = |s: &str| -> String {
            if mono {
                s.replace('\n', " ↵ ")
            } else {
                s.replace('\n', " ")
            }
        };
        let mut content = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap();
        if empty {
            if caret_visible {
                content = content.child(caret_bar(navy()));
            }
            content = content.child(div().flex_none().text_color(mute()).child(placeholder.to_string()));
        } else if focused {
            let (before, after) = caret_split(&value, buf.cursor);
            if !before.is_empty() {
                content = content.child(div().flex_none().text_color(ink()).child(collapse(&before)));
            }
            if caret_visible {
                content = content.child(caret_bar(ink()));
            }
            if !after.is_empty() {
                content = content.child(div().flex_none().text_color(ink()).child(collapse(&after)));
            }
        } else {
            content = content.child(div().flex_none().text_color(ink()).child(collapse(&value)));
        }
        let click_field = field.clone();
        let el = div()
            .id(SharedString::from(format!("input-{field:?}")))
            .flex()
            .items_center()
            .h(px(30.))
            .px(px(9.))
            .rounded(px(4.))
            .bg(paper3())
            .border_1()
            .border_color(if focused { navy() } else { rule() })
            .text_size(fs(if mono { 10. } else { 10.5 }))
            .cursor_text()
            .when(focused, |d| d.bg(field_bg()))
            .child(content)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.focus_input(click_field.clone(), window, cx);
            }));
        if width <= 0.0 {
            el.w_full().into_any_element()
        } else {
            el.w(px(width)).into_any_element()
        }
    }

    pub fn checkbox(&self, checked: bool, label: &str, id: &'static str, cx: &mut Context<Self>, on_toggle: impl Fn(&mut CubeDeck) + 'static) -> AnyElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(15.))
                    .h(px(15.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if checked { navy() } else { rule() })
                    .bg(if checked { navy() } else { paper3() })
                    .text_color(paper3())
                    .text_size(fs(9.))
                    .child(if checked { "✓" } else { "" }),
            )
            .child(div().text_size(fs(10.)).text_color(ink_soft()).child(label.to_string()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                on_toggle(this);
                cx.notify();
            }))
            .into_any_element()
    }

    fn modal_title_bar(&self, title_text: &str, subtitle: &str, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_start()
            .justify_between()
            .w_full()
            .px(px(22.))
            .pt(px(18.))
            .pb(px(14.))
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(eyebrow(subtitle.to_string(), navy()))
                    .child(title(title_text, 20.)),
            )
            .child(
                div()
                    .id("modal-close-x")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(24.))
                    .h(px(24.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(glyph("✕", mute(), 12.))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx))),
            )
    }

    fn modal_footer(&self, left: AnyElement, right: Vec<AnyElement>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .px(px(22.))
            .py(px(12.))
            .border_t_1()
            .border_color(rule_soft())
            .bg(paper2())
            .rounded_b(px(8.))
            .child(left)
            .child(div().flex().items_center().gap_2().children(right))
    }

    pub fn view_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let modal = self.modal.clone()?;
        let card = match modal {
            Modal::NewProject => self.modal_new_project(window, cx),
            Modal::Wizard => self.modal_wizard(window, cx),
            Modal::ConfirmExit { live } => self.modal_confirm_exit(live, window, cx),
            Modal::ConfirmStart { instance_id, warnings } => {
                self.modal_confirm_start(instance_id, warnings, window, cx)
            }
            Modal::ConfirmRestore { instance_id, zip, name } => {
                self.modal_confirm_restore(instance_id, zip, name, window, cx)
            }
            Modal::ConfirmDeleteFile { instance_id, path, is_dir } => {
                self.modal_confirm_delete(instance_id, path, is_dir, cx)
            }
            Modal::ConfirmVacuum { instance_id, path } => {
                self.modal_confirm_vacuum(instance_id, path, cx)
            }
            Modal::Prompt { title: title_text, hint, action } => {
                self.modal_prompt(title_text, hint, action, window, cx)
            }
            Modal::Search => self.modal_search(window, cx),
            Modal::PickInstanceToDuplicate => self.modal_pick_instance(false, window, cx),
            Modal::PickInstanceToDeploy => self.modal_pick_instance(true, window, cx),
            Modal::Info { title: title_text, message } => self.modal_info(title_text, message, cx),
        };
        Some(card)
    }

    fn modal_new_project(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let name_input = self.render_input(Field::NewProjectName, "aurora-network", 0., false, cx);
        let desc_input = self.render_input(Field::NewProjectDesc, "Descripción corta del proyecto", 0., false, cx);
        div()
            .flex()
            .flex_col()
            .w(px(480.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar("Nuevo proyecto", "PROYECTO · CARPETA COMPARTIDA", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p(px(22.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label_section("NOMBRE"))
                            .child(name_input),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label_section("DESCRIPCIÓN"))
                            .child(desc_input),
                    )
                    .child(
                        div()
                            .text_size(fs(9.5))
                            .text_color(mute())
                            .child("El proyecto crea una carpeta con sus instancias, una biblioteca de plugins compartida, consolas unificadas y backups."),
                    ),
            )
            .child(self.modal_footer(
                div().child(eyebrow("ENTER PARA CREAR", rule())).into_any_element(),
                vec![
                    btn_secondary(
                        "np-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_primary(
                        "np-create",
                        "Crear proyecto",
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.create_project_from_modal(Some(window), cx)
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    pub fn create_project_from_modal(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let name = self.text(&Field::NewProjectName);
        let desc = self.text(&Field::NewProjectDesc);
        match self.state.create_project(&name, &desc) {
            Ok(id) => {
                self.modal = None;
                self.focus_field = None;
                self.open_project(id, ProjectSub::Instancias, cx);
                self.state.toast_ok(format!("Proyecto {} creado", name.trim()));
            }
            Err(e) => {
                self.state.toast_err(e);
            }
        }
        let _ = window;
        cx.notify();
    }

    fn modal_confirm_exit(&mut self, live: usize, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let stop_all = self.state.board.settings.stop_all_on_close;
        div()
            .flex()
            .flex_col()
            .w(px(460.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar("Cerrar CubeDeck", "INSTANCIAS EN MARCHA", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(22.))
                    .child(
                        div()
                            .text_size(fs(11.))
                            .text_color(ink_soft())
                            .child(format!(
                                "Hay {live} {} en marcha. Si cierras ahora se detendrán antes de salir.",
                                if live == 1 { "instancia" } else { "instancias" }
                            )),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .child(if stop_all {
                                "stop_all_on_close = true · se enviará «stop» a cada proceso"
                            } else {
                                "stop_all_on_close = false · se forzará la detención"
                            }),
                    ),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![
                    btn_secondary(
                        "exit-cancel",
                        "Seguir aquí",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_danger(
                        "exit-confirm",
                        "Detener y salir",
                        cx.listener(|this, _: &ClickEvent, window, cx| this.confirm_exit(window, cx)),
                    )
                    .into_any_element(),
                ],
            ))
    }

    fn modal_confirm_start(&mut self, instance_id: i64, warnings: Vec<Warning>, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let name = self.instance_name(instance_id);
        let rows = warnings.iter().map(|w| {
            div()
                .flex()
                .items_start()
                .gap_2()
                .py(px(5.))
                .child(glyph("!", red(), 15.))
                .child(div().text_size(fs(10.5)).text_color(ink_soft()).child(w.message.clone()))
        });
        div()
            .flex()
            .flex_col()
            .w(px(560.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar(&format!("Antes de arrancar {name}"), "AVISOS DE PREFLIGHT", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p(px(22.))
                    .children(rows)
                    .child(
                        div()
                            .mt_2()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(4.))
                            .bg(warn_bg())
                            .text_size(fs(9.5))
                            .text_color(mute())
                            .child("Puedes arrancar de todos modos, pero algunos avisos harán que el servidor falle o se caiga."),
                    ),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![
                    btn_secondary(
                        "start-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_primary(
                        "start-force",
                        "Arrancar de todos modos",
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.modal = None;
                            this.focus_field = None;
                            let outcome = this.state.start_confirm(instance_id);
                            this.apply_start_outcome(outcome, window, cx);
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    fn modal_confirm_restore(&mut self, instance_id: i64, zip: PathBuf, name: String, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let inst_name = self.instance_name(instance_id);
        let _ = window;
        div()
            .flex()
            .flex_col()
            .w(px(520.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar("Restaurar backup", "SE SUSTITUYE EL CONTENIDO ACTUAL", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(22.))
                    .child(
                        div()
                            .text_size(fs(11.))
                            .text_color(ink_soft())
                            .child(format!(
                                "Se borrará el contenido actual de {inst_name} y se extraerá {name} en su lugar. Esta acción no se puede deshacer."
                            )),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .child("Se recomienda detener la instancia antes de restaurar."),
                    ),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![
                    btn_secondary(
                        "restore-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_danger(
                        "restore-confirm",
                        "Restaurar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.restore_backup_now(instance_id, zip.clone(), cx);
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    pub fn restore_backup_now(&mut self, instance_id: i64, zip: PathBuf, cx: &mut Context<Self>) {
        if self.state.running.contains_key(&instance_id) {
            self.state.toast_err("Detén la instancia antes de restaurar un backup.");
            return;
        }
        let Some(root) = self.state.root.clone() else {
            return;
        };
        let Some(inst) = self.state.board.find_instance(instance_id).cloned() else {
            return;
        };
        let dir = ops::resolve_dir(&root, &inst.dir);
        match ops::restore_backup(&zip, &dir) {
            Ok(()) => {
                self.modal = None;
                let file = zip.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.state.log_event(Some(instance_id), "backup", &format!("Backup restaurado en {}: {file}", inst.name));
                self.state.toast_ok(format!("Backup restaurado en {}", inst.name));
            }
            Err(e) => self.state.toast_err(format!("No se pudo restaurar: {e}")),
        }
        cx.notify();
    }

    fn modal_confirm_delete(&mut self, instance_id: i64, path: PathBuf, is_dir: bool, cx: &mut Context<Self>) -> Div {
        let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .w(px(460.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar("Borrar archivo", "ESTA ACCIÓN NO SE PUEDE DESHACER", cx))
            .child(
                div()
                    .p(px(22.))
                    .text_size(fs(11.))
                    .text_color(ink_soft())
                    .child(format!(
                        "¿Borrar {} {file_name}?",
                        if is_dir { "la carpeta" } else { "el archivo" }
                    )),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![
                    btn_secondary(
                        "del-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_danger(
                        "del-confirm",
                        "Borrar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let result = if is_dir {
                                fs::remove_dir_all(&path)
                            } else {
                                fs::remove_file(&path)
                            };
                            match result {
                                Ok(()) => {
                                    this.modal = None;
                                    this.state.log_event(Some(instance_id), "info", &format!("Borrado: {file_name}"));
                                    this.state.toast_ok(format!("Borrado: {file_name}"));
                                }
                                Err(e) => this.state.toast_err(format!("No se pudo borrar: {e}")),
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    fn modal_confirm_vacuum(&mut self, instance_id: i64, path: PathBuf, cx: &mut Context<Self>) -> Div {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let live = self.state.running.contains_key(&instance_id)
            || self
                .state
                .board
                .find_instance(instance_id)
                .map(|i| i.busy())
                .unwrap_or(false);
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        div()
            .flex()
            .flex_col()
            .w(px(480.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar("Compactar base SQLite", "VACUUM · REESCRIBE EL ARCHIVO", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(22.))
                    .child(
                        div()
                            .text_size(fs(11.))
                            .text_color(ink_soft())
                            .child(format!(
                                "¿Compactar {file_name} ({}) con VACUUM?",
                                crate::state::format_bytes(size)
                            )),
                    )
                    .child(
                        div()
                            .text_size(fs(9.5))
                            .text_color(mute())
                            .child("VACUUM reescribe la base de datos para recuperar el espacio de las filas borradas. Es una escritura en disco: si la instancia está en marcha el archivo puede estar bloqueado."),
                    )
                    .when(live, |d| {
                        d.child(
                            div()
                                .p(px(9.))
                                .rounded(px(4.))
                                .bg(warn_bg())
                                .border_1()
                                .border_color(amber())
                                .text_size(fs(9.))
                                .text_color(ink_soft())
                                .child("La instancia está en marcha. Deténla antes de compactar para evitar bloqueos."),
                        )
                    }),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![
                    btn_secondary(
                        "vacuum-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_primary(
                        "vacuum-confirm",
                        "Compactar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if this.state.running.contains_key(&instance_id) {
                                this.state.toast_err("Detén la instancia antes de compactar la base.");
                                cx.notify();
                                return;
                            }
                            match dbview::vacuum_file(&path) {
                                Ok((before, after)) => {
                                    this.modal = None;
                                    this.state.log_event(
                                        Some(instance_id),
                                        "info",
                                        &format!(
                                            "Base compactada: {file_name} ({} → {})",
                                            crate::state::format_bytes(before),
                                            crate::state::format_bytes(after)
                                        ),
                                    );
                                    this.state.toast_ok(format!(
                                        "Compactada: {} → {}",
                                        crate::state::format_bytes(before),
                                        crate::state::format_bytes(after)
                                    ));
                                    if this.db_view.path.as_ref() == Some(&path) {
                                        this.db_view.refresh_tables();
                                    }
                                }
                                Err(e) => {
                                    this.state.toast_err(format!("No se pudo compactar: {e}"));
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    fn modal_prompt(&mut self, title_text: String, hint: String, action: PromptAction, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = self.render_input(Field::ModalInput, "Escribe aquí…", 0., false, cx);
        let _ = window;
        div()
            .flex()
            .flex_col()
            .w(px(480.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar(&title_text, "CUBEDECK", cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(22.))
                    .child(div().text_size(fs(10.)).text_color(mute()).child(hint))
                    .child(input),
            )
            .child(self.modal_footer(
                div().child(eyebrow("ENTER PARA CONFIRMAR", rule())).into_any_element(),
                vec![
                    btn_secondary(
                        "prompt-cancel",
                        "Cancelar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                    )
                    .into_any_element(),
                    btn_primary(
                        "prompt-ok",
                        "Confirmar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.confirm_prompt_with(action.clone(), cx)
                        }),
                    )
                    .into_any_element(),
                ],
            ))
    }

    pub fn confirm_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Prompt { action, .. }) = self.modal.clone() else {
            return;
        };
        self.confirm_prompt_with(action, cx);
    }

    fn confirm_prompt_with(&mut self, action: PromptAction, cx: &mut Context<Self>) {
        let value = self.text(&Field::ModalInput).trim().to_string();
        if value.is_empty() {
            self.state.toast_err("Escribe un nombre.");
            cx.notify();
            return;
        }
        if value.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
            self.state.toast_err("El nombre contiene caracteres no permitidos.");
            cx.notify();
            return;
        }
        match action {
            PromptAction::RenameFile { instance_id, path } => {
                let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                let target = parent.join(&value);
                if target.exists() {
                    self.state.toast_err(format!("Ya existe {value}."));
                } else {
                    match fs::rename(&path, &target) {
                        Ok(()) => {
                            self.modal = None;
                            self.state.log_event(Some(instance_id), "info", &format!("Renombrado a {value}"));
                            self.state.toast_ok(format!("Renombrado a {value}"));
                        }
                        Err(e) => self.state.toast_err(format!("No se pudo renombrar: {e}")),
                    }
                }
            }
            PromptAction::NewFile { instance_id, dir } => {
                let target = dir.join(&value);
                if target.exists() {
                    self.state.toast_err(format!("Ya existe {value}."));
                } else {
                    match fs::write(&target, b"") {
                        Ok(()) => {
                            self.modal = None;
                            self.state.log_event(Some(instance_id), "info", &format!("Archivo creado: {value}"));
                            self.state.toast_ok(format!("Archivo creado: {value}"));
                        }
                        Err(e) => self.state.toast_err(format!("No se pudo crear: {e}")),
                    }
                }
            }
            PromptAction::NewFolder { instance_id, dir } => {
                let target = dir.join(&value);
                match fs::create_dir_all(&target) {
                    Ok(()) => {
                        self.modal = None;
                        self.state.log_event(Some(instance_id), "info", &format!("Carpeta creada: {value}"));
                        self.state.toast_ok(format!("Carpeta creada: {value}"));
                    }
                    Err(e) => self.state.toast_err(format!("No se pudo crear: {e}")),
                }
            }
            PromptAction::AddVariable { instance_id } => {
                let (key, value) = match value.split_once('=').or_else(|| value.split_once(':')) {
                    Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
                    None => (value.clone(), String::new()),
                };
                if key.is_empty()
                    || !key
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                {
                    self.state.toast_err("Usa clave=valor con una clave de letras, números, punto, guion o guion bajo.");
                    cx.notify();
                    return;
                }
                let Some(root) = self.state.root.clone() else {
                    return;
                };
                let Some(inst) = self.state.board.find_instance(instance_id).cloned() else {
                    return;
                };
                let path = ops::resolve_dir(&root, &inst.dir).join("server.properties");
                let text = fs::read_to_string(&path).unwrap_or_default();
                let mut props = mc::Properties::parse(&text);
                props.set(&key, &value);
                match fs::write(&path, props.render()) {
                    Ok(()) => {
                        self.launch_for = None;
                        self.modal = None;
                        self.state.log_event(Some(instance_id), "info", &format!("Variable añadida: {key}={value}"));
                        self.state.toast_ok(format!("Variable añadida: {key}"));
                    }
                    Err(e) => self.state.toast_err(format!("No se pudo escribir server.properties: {e}")),
                }
            }
            PromptAction::DeployTarget => {
                let _path = PathBuf::from(&value);
                if !self.state.prefs.deploy_targets.iter().any(|t| t == &value) {
                    self.state.prefs.deploy_targets.push(value.clone());
                    self.state.persist_prefs();
                }
                self.modal = None;
                self.state.toast_ok(format!("Destino de despliegue añadido: {value}"));
            }
        }
        cx.notify();
    }

    fn search_results(&self) -> Vec<(Tab, String, String, Option<SettingsSection>)> {
        let q = self.text(&Field::Search).to_lowercase();
        let q = q.trim();
        let mut out: Vec<(Tab, String, String, Option<SettingsSection>)> = Vec::new();
        for p in &self.state.board.projects {
            if q.is_empty() || p.name.to_lowercase().contains(q) {
                out.push((Tab::Project(p.id), p.name.clone(), "proyecto".to_string(), None));
            }
        }
        for i in &self.state.board.instances {
            if q.is_empty() || i.name.to_lowercase().contains(q) {
                out.push((
                    Tab::Instance(i.id),
                    i.name.clone(),
                    format!("instancia · {} · :{}", i.state.label(), i.port),
                    None,
                ));
            }
        }
        if q.is_empty() {
            out.push((
                Tab::Settings,
                "Ajustes".to_string(),
                "preferencias".to_string(),
                None,
            ));
        } else {
            let settings_query = "ajustes".starts_with(q) || q.starts_with("ajustes");
            for (sec, label, _) in SETTINGS_SECTIONS {
                let name_match = label.to_lowercase().contains(q);
                if settings_query || name_match {
                    out.push((
                        Tab::Settings,
                        format!("Ajustes › {label}"),
                        "sección de ajustes".to_string(),
                        Some(sec),
                    ));
                }
            }
        }
        out
    }

    fn modal_search(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let results = self.search_results();
        let rows: Vec<AnyElement> = results
            .iter()
            .take(10)
            .enumerate()
            .map(|(idx, (tab, label, sub, section))| {
                let tab = *tab;
                let section = *section;
                let label = label.clone();
                let sub = sub.clone();
                div()
                    .id(SharedString::from(format!("search-row-{idx}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(glyph(Self::tab_icon(&tab), navy(), 13.))
                            .child(div().text_size(fs(11.)).font_weight(FontWeight::MEDIUM).text_color(ink()).child(label)),
                    )
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(sub))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.modal = None;
                        this.focus_field = None;
                        if let Some(sec) = section {
                            this.open_settings(sec, cx);
                        } else {
                            match tab {
                                Tab::Project(id) => this.open_project(id, ProjectSub::Instancias, cx),
                                Tab::Instance(id) => this.open_instance(id, InstSub::Resumen, window, cx),
                                other => this.open_tab(other, window, cx),
                            }
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let input = self.render_input(Field::Search, "Buscar proyecto, instancia o ajuste…", 0., false, cx);
        div()
            .flex()
            .flex_col()
            .w(px(560.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p(px(14.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(glyph("⌕", mute(), 14.))
                    .child(div().flex_1().child(input)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p(px(10.))
                    .min_h(px(90.))
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(12.)).text_size(fs(10.)).text_color(mute()).child("Sin resultados para esa búsqueda."))
                    })
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(16.))
                    .py(px(8.))
                    .border_t_1()
                    .border_color(rule_soft())
                    .bg(paper2())
                    .child(eyebrow("ENTER ABRE EL PRIMER RESULTADO", mute()))
                    .child(eyebrow("ESC CIERRA", mute())),
            )
    }

    pub fn open_first_search_result(&mut self, cx: &mut Context<Self>) {
        if let Some((tab, _, _, section)) = self.search_results().into_iter().next() {
            self.modal = None;
            self.focus_field = None;
            if let Some(sec) = section {
                self.open_settings(sec, cx);
            } else {
                match tab {
                    Tab::Project(id) => self.open_project(id, ProjectSub::Instancias, cx),
                    Tab::Instance(id) => self.activate_instance(id, InstSub::Resumen, cx),
                    other => self.activate_tab(other, cx),
                }
            }
            cx.notify();
        }
    }

    fn modal_info(&mut self, title_text: String, message: String, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .w(px(460.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar(&title_text, "CUBEDECK", cx))
            .child(div().p(px(22.)).text_size(fs(11.)).text_color(ink_soft()).child(message))
            .child(self.modal_footer(
                div().into_any_element(),
                vec![btn_primary(
                    "info-ok",
                    "Entendido",
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                )
                .into_any_element()],
            ))
    }

    fn modal_pick_instance(&mut self, deploy: bool, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let instances = self.state.board.instances.clone();
        let rows: Vec<AnyElement> = instances
            .iter()
            .map(|inst| {
                let id = inst.id;
                let name = inst.name.clone();
                let state_label = inst.state.label().to_string();
                let sub = format!(":{} · {state_label}", inst.port);
                div()
                    .id(SharedString::from(format!("pick-inst-{id}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(glyph("▤", navy(), 13.))
                            .child(div().text_size(fs(11.)).text_color(ink()).child(name)),
                    )
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(sub))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if deploy {
                            this.modal = None;
                            this.deploy_instance_to_targets(id, cx);
                        } else {
                            match this.state.duplicate_instance(id) {
                                Ok(new_id) => {
                                    this.modal = None;
                                    this.state.toast_ok(format!("Instancia duplicada: {}", this.instance_name(new_id)));
                                    this.activate_instance(new_id, InstSub::Resumen, cx);
                                }
                                Err(e) => this.state.toast_err(e),
                            }
                        }
                        let _ = window;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .w(px(520.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar(
                if deploy { "Desplegar instancia" } else { "Duplicar instancia" },
                if deploy { "Elige la instancia a copiar a los destinos configurados" } else { "ELIGE LA INSTANCIA ORIGINAL" },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p(px(12.))
                    .min_h(px(90.))
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(12.)).text_size(fs(10.)).text_color(mute()).child("Todavía no hay instancias."))
                    })
                    .children(rows),
            )
            .child(self.modal_footer(
                div().into_any_element(),
                vec![btn_secondary(
                    "pick-cancel",
                    "Cancelar",
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.close_modal(cx)),
                )
                .into_any_element()],
            ))
    }

    // -----------------------------------------------------------------
    // Asistente «Nueva instancia»
    // -----------------------------------------------------------------

    pub fn start_new_wizard(&mut self) {
        let settings = self.state.board.settings.clone();
        let kind = if settings.default_kind.trim().is_empty() {
            "paper".to_string()
        } else {
            settings.default_kind.trim().to_lowercase()
        };
        self.wizard = WizardState {
            step: 1,
            kind: kind.clone(),
            jar_tab: 0,
            own_jar: None,
            // El asistente parte con el EULA marcado, como el diseño de Pencil;
            // el usuario puede desmarcarlo antes de crear la instancia.
            accepts_eula: true,
            project_id: self.active_project,
            error: None,
        };
        self.set_text(Field::WizardVersion, settings.default_version.clone());
        self.set_text(Field::WizardBuild, "");
        self.set_text(Field::WizardMemory, settings.default_memory_mb.to_string());
        self.set_text(Field::WizardFlags, settings.default_flags.clone());
        self.set_text(Field::WizardJava, settings.default_java.clone());
        let port = self.state.board.next_free_port();
        self.set_text(Field::WizardPort, port.to_string());
        let suggested = match kind.as_str() {
            "velocity" => "velocity-proxy",
            "fabric" => "fabric-1",
            "purpur" => "purpur-1",
            "vanilla" => "vanilla-1",
            _ => "paper-1",
        };
        let existing: Vec<String> = self.state.board.instances.iter().map(|i| i.name.clone()).collect();
        let unique = ops::unique_name(&existing, suggested);
        self.set_text(Field::WizardName, unique);
    }

    fn wizard_destination(&self) -> String {
        let root = self.state.root.clone().unwrap_or_default();
        let slug = ops::slugify(&self.text(&Field::WizardName));
        match self.wizard.project_id.and_then(|pid| self.state.board.find_project(pid)) {
            Some(p) => root.join(&p.dir).join(slug).to_string_lossy().to_string(),
            None => root.join("instances").join(slug).to_string_lossy().to_string(),
        }
    }

    pub fn wizard_next(&mut self, cx: &mut Context<Self>) {
        self.wizard.error = None;
        match self.wizard.step {
            1 => {
                if self.text(&Field::WizardName).trim().is_empty() {
                    self.wizard.error = Some("Ponle un nombre a la instancia.".into());
                } else if self.wizard.jar_tab == 0 && self.text(&Field::WizardVersion).trim().is_empty() {
                    self.wizard.error = Some("Indica la versión de Minecraft a descargar.".into());
                } else if self.wizard.jar_tab == 1 && self.wizard.own_jar.is_none() {
                    self.wizard.error = Some("Elige el archivo .jar que quieres usar.".into());
                } else if jars::provider(&self.wizard.kind).is_none() {
                    self.wizard.error = Some("Tipo de servidor desconocido.".into());
                } else {
                    self.wizard.step = 2;
                }
            }
            2 => {
                let port_text = self.text(&Field::WizardPort);
                let port = port_text.trim().parse::<u16>().ok().filter(|p| *p > 0);
                let memory = self.text(&Field::WizardMemory).trim().parse::<u32>().ok();
                match (port, memory) {
                    (None, _) => self.wizard.error = Some("El puerto debe ser un número entre 1 y 65535.".into()),
                    (_, None) => self.wizard.error = Some("La memoria debe ser un número en MB.".into()),
                    (Some(p), Some(m)) => {
                        if let Some(other) = self.state.board.instances.iter().find(|i| i.port == p) {
                            self.wizard.error = Some(format!(
                                "El puerto {p} ya lo usa {}. Prueba con {} o pulsa «Siguiente libre».",
                                other.name,
                                self.state.board.next_free_port()
                            ));
                        } else if m < 256 {
                            self.wizard.error = Some("La memoria mínima es 256 MB.".into());
                        } else if m > self.state.board.settings.max_memory_mb {
                            self.wizard.error = Some(format!(
                                "El límite configurado es {} MB (Ajustes › Java).",
                                self.state.board.settings.max_memory_mb
                            ));
                        } else if self.text(&Field::WizardFlags).contains('\n') {
                            self.wizard.error = Some("Los flags deben ir en una sola línea.".into());
                        } else {
                            self.wizard.step = 3;
                        }
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn wizard_back(&mut self, cx: &mut Context<Self>) {
        self.wizard.error = None;
        if self.wizard.step > 1 {
            self.wizard.step -= 1;
        }
        cx.notify();
    }

    pub fn wizard_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.text(&Field::WizardName).trim().to_string();
        let port = self.text(&Field::WizardPort).trim().parse::<u16>().unwrap_or(25565);
        let memory = self.text(&Field::WizardMemory).trim().parse::<u32>().unwrap_or(2048);
        let version = self.text(&Field::WizardVersion).trim().to_string();
        let build_text = self.text(&Field::WizardBuild).trim().to_string();
        let build = if build_text.is_empty() { None } else { Some(build_text) };
        let flags = self.text(&Field::WizardFlags).trim().to_string();
        let java = self.text(&Field::WizardJava).trim().to_string();
        let own_jar = if self.wizard.jar_tab == 1 { self.wizard.own_jar.clone() } else { None };
        let kind = self.wizard.kind.clone();
        let req = NewInstanceRequest {
            name,
            kind,
            version: if own_jar.is_some() { String::new() } else { version.clone() },
            build: if own_jar.is_some() { None } else { build },
            memory_mb: memory,
            port,
            project_id: self.wizard.project_id,
            accept_eula: self.wizard.accepts_eula,
            own_jar,
            flags: Some(flags),
            java: Some(java),
        };
        match self.state.create_instance(&req) {
            Ok(id) => {
                self.modal = None;
                self.focus_field = None;
                let label = format!("Instancia {} creada", self.instance_name(id));
                self.state.toast_ok(label);
                self.open_instance(id, InstSub::Resumen, window, cx);
            }
            Err(e) => {
                self.wizard.error = Some(e);
            }
        }
        cx.notify();
    }

    fn modal_wizard(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let step = self.wizard.step;
        let step_titles = ["Tipo y versión", "Java, memoria y puerto", "Carpeta y plugins"];
        let title_text = step_titles[(step as usize).saturating_sub(1).min(2)];
        let subtitle = format!("NUEVA INSTANCIA · PASO {} DE III", ["I", "II", "III"][(step as usize).saturating_sub(1).min(2)]);

        let indicators = (0..3usize)
            .map(|i| {
                let n = i + 1;
                let labels = ["Tipo y versión", "Java y memoria", "Carpeta y plugins"];
                let active = n == step as usize;
                let done = n < step as usize;
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(18.))
                            .h(px(18.))
                            .rounded(px(9.))
                            .bg(if active || done { navy() } else { paper2() })
                            .text_color(if active || done { paper3() } else { mute() })
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .child(if done { "✓".to_string() } else { n.to_string() }),
                    )
                    .child(
                        div()
                            .text_size(fs(10.))
                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if active { ink() } else { mute() })
                            .child(labels[i]),
                    )
                    .when(i < 2, |d| d.child(div().flex_1().h(px(1.)).bg(rule_soft())))
            })
            .collect::<Vec<_>>();

        let body: AnyElement = match step {
            1 => self.wizard_step_one(cx).into_any_element(),
            2 => self.wizard_step_two(cx).into_any_element(),
            _ => self.wizard_step_three(cx).into_any_element(),
        };

        let mut footer_buttons: Vec<AnyElement> = Vec::new();
        if step > 1 {
            footer_buttons.push(
                btn_secondary(
                    "wiz-back",
                    "Atrás",
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.wizard_back(cx)),
                )
                .into_any_element(),
            );
        }
        if step < 3 {
            footer_buttons.push(
                btn_primary(
                    "wiz-next",
                    if step == 2 { "Continuar a carpeta →" } else { "Continuar" },
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.wizard_next(cx)),
                )
                .into_any_element(),
            );
        } else {
            footer_buttons.push(
                btn_primary(
                    "wiz-create",
                    "Crear instancia",
                    cx.listener(|this, _: &ClickEvent, window, cx| this.wizard_create(window, cx)),
                )
                .into_any_element(),
            );
        }

        let error_box: Option<Div> = self.wizard.error.clone().map(|e| {
            div()
                .mx(px(22.))
                .mt(px(10.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(4.))
                .bg(err_bg())
                .text_color(red())
                .text_size(fs(10.))
                .child(e)
        });

        div()
            .flex()
            .flex_col()
            .w(px(900.))
            .max_h(px(780.))
            .bg(paper())
            .border_1()
            .border_color(rule())
            .rounded(px(8.))
            .overflow_hidden()
            .child(self.modal_title_bar(title_text, &subtitle, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .w_full()
                    .px(px(22.))
                    .py(px(12.))
                    .bg(paper2())
                    .border_b_1()
                    .border_color(rule_soft())
                    .children(indicators),
            )
                    .child(
                        div()
                            .id("wizard-body")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .pb(px(12.))
                            .child(body),
                    )
            .children(error_box)
            .child(self.modal_footer(
                div()
                    .child(eyebrow(
                        format!(
                            "PASO {} DE III",
                            ["I", "II", "III"][(step as usize).saturating_sub(1).min(2)]
                        ),
                        mute(),
                    ))
                    .into_any_element(),
                footer_buttons,
            ))
    }

    fn wizard_step_one(&mut self, cx: &mut Context<Self>) -> Div {
        let name_input = self.render_input(Field::WizardName, "paper-1", 0., false, cx);
        let version_input = self.render_input(Field::WizardVersion, "1.21.4", 0., true, cx);
        let build_input = self.render_input(Field::WizardBuild, "última", 0., true, cx);
        let providers_rows: Vec<AnyElement> = jars::providers()
            .into_iter()
            .map(|p| {
                let id = p.id.to_string();
                let active = self.wizard.kind == p.id;
                let label = p.label.to_string();
                let api = format!("{} · {}", p.api, if p.supports_plugins { "plugins" } else { "mods" });
                div()
                    .id(SharedString::from(format!("wiz-kind-{}", p.id)))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_w(px(120.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if active { navy() } else { rule() })
                    .bg(if active { ok_bg() } else { paper3() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(fs(11.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(label))
                            .child(div().text_color(navy()).child(if active { "●" } else { "" })),
                    )
                    .child(div().font_family(MONO).text_size(fs(7.5)).text_color(mute()).child(api))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.wizard.kind = id.clone();
                        this.wizard.error = None;
                        let suggested = match id.as_str() {
                            "velocity" => "velocity-proxy",
                            "fabric" => "fabric-1",
                            "purpur" => "purpur-1",
                            "vanilla" => "vanilla-1",
                            _ => "paper-1",
                        };
                        let existing: Vec<String> = this.state.board.instances.iter().map(|i| i.name.clone()).collect();
                        let unique = ops::unique_name(&existing, suggested);
                        this.set_text(Field::WizardName, unique);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let quick_versions: Vec<AnyElement> = ["1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1"]
            .iter()
            .map(|v| {
                let version = v.to_string();
                let selected = self.text(&Field::WizardVersion) == *v;
                div()
                    .id(SharedString::from(format!("wiz-ver-{v}")))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if selected { navy() } else { rule_soft() })
                    .bg(if selected { ok_bg() } else { paper3() })
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .text_color(if selected { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child(version.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_text(Field::WizardVersion, version.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let tab_download = self.wizard.jar_tab == 0;
        let api_line = jars::provider(&self.wizard.kind)
            .map(|p| format!("Se descarga desde la API oficial de {} ({}). Sin mirrors ni jars de terceros.", p.label, p.api))
            .unwrap_or_default();
        let own_jar_name = self
            .wizard
            .own_jar
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Ningún jar elegido".to_string());

        let projects_rows: Vec<AnyElement> = {
            let mut rows: Vec<AnyElement> = Vec::new();
            let none_active = self.wizard.project_id.is_none();
            rows.push(
                div()
                    .id("wiz-proj-none")
                    .px(px(9.))
                    .py(px(5.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if none_active { navy() } else { rule_soft() })
                    .bg(if none_active { ok_bg() } else { paper3() })
                    .text_size(fs(9.5))
                    .text_color(if none_active { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .child("Sin proyecto")
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.wizard.project_id = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            for p in self.state.board.projects.clone() {
                let pid = p.id;
                let active = self.wizard.project_id == Some(pid);
                let pname = p.name.clone();
                rows.push(
                    div()
                        .id(SharedString::from(format!("wiz-proj-{pid}")))
                        .px(px(9.))
                        .py(px(5.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(if active { navy() } else { rule_soft() })
                        .bg(if active { ok_bg() } else { paper3() })
                        .text_size(fs(9.5))
                        .text_color(if active { navy() } else { ink_soft() })
                        .cursor_pointer()
                        .child(pname)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.wizard.project_id = Some(pid);
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
            rows
        };

        let accepts = self.wizard.accepts_eula;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(22.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label_section("NOMBRE DE LA INSTANCIA"))
                    .child(name_input),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label_section("TIPO DE SERVIDOR"))
                    .child(div().flex().flex_wrap().gap_2().children(providers_rows)),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .child(label_section("VERSIÓN DE MINECRAFT"))
                            .child(version_input)
                            .child(div().flex().flex_wrap().gap_1().pt(px(2.)).children(quick_versions)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .w(px(180.))
                            .child(label_section("BUILD (OPCIONAL)"))
                            .child(build_input)
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("Vacío = última build")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label_section("ORIGEN DEL JAR"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(
                                div()
                                    .id("wiz-tab-download")
                                    .pb(px(5.))
                                    .text_size(fs(10.))
                                    .font_weight(if tab_download { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                    .text_color(if tab_download { navy() } else { mute() })
                                    .border_b(px(2.))
                                    .border_color(if tab_download { navy() } else { rgba(0x00000000) })
                                    .cursor_pointer()
                                    .child("Descargar servidor")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.wizard.jar_tab = 0;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("wiz-tab-own")
                                    .pb(px(5.))
                                    .text_size(fs(10.))
                                    .font_weight(if !tab_download { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                    .text_color(if !tab_download { navy() } else { mute() })
                                    .border_b(px(2.))
                                    .border_color(if !tab_download { navy() } else { rgba(0x00000000) })
                                    .cursor_pointer()
                                    .child("Usar un jar propio")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.wizard.jar_tab = 1;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(tab_download, |d| {
                        d.child(
                            div()
                                .mt_1()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(4.))
                                .bg(paper2())
                                .text_size(fs(9.5))
                                .text_color(ink_soft())
                                .child(api_line),
                        )
                    })
                    .when(!tab_download, |d| {
                        d.child(
                            div()
                                .mt_1()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(btn_secondary(
                                    "wiz-pick-jar",
                                    "Elegir un .jar del disco…",
                                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.pick_file("Elegir jar", cx, |this, file, _cx| {
                                            this.wizard.own_jar = Some(file);
                                            this.wizard.error = None;
                                        });
                                    }),
                                ))
                                .child(div().font_family(MONO).text_size(fs(9.)).text_color(mute()).child(own_jar_name)),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label_section("PROYECTO (OPCIONAL)"))
                    .child(div().flex().flex_wrap().gap_2().children(projects_rows)),
            )
            .child(self.checkbox(
                accepts,
                "Aceptar el EULA de Mojang por mí (escribe eula=true en eula.txt)",
                "wiz-eula",
                cx,
                |this| this.wizard.accepts_eula = !this.wizard.accepts_eula,
            ))
    }

    fn wizard_step_two(&mut self, cx: &mut Context<Self>) -> Div {
        let version_now = self.text(&Field::WizardVersion);
        let build_now = self.text(&Field::WizardBuild);
        let version_input = self.render_input(Field::WizardVersion, "1.21.4", 0., true, cx);
        let build_input = self.render_input(Field::WizardBuild, "última", 0., true, cx);
        let java_input = self.render_input(Field::WizardJava, "java", 0., true, cx);
        let flags_input = self.render_input(Field::WizardFlags, "-XX:+UseG1GC", 0., true, cx);
        let memory_input = self.render_input(Field::WizardMemory, "2048", 0., true, cx);
        let port_input = self.render_input(Field::WizardPort, "25565", 0., true, cx);
        let tab_download = self.wizard.jar_tab == 0;

        let java_chips: Vec<AnyElement> = self
            .state
            .javas
            .iter()
            .take(4)
            .map(|j| {
                let path = j.path.clone();
                let label = j.label();
                let selected = self.text(&Field::WizardJava) == j.path;
                div()
                    .id(SharedString::from(format!("wiz2-java-{}", j.path)))
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if selected { navy() } else { rule_soft() })
                    .bg(if selected { ok_bg() } else { paper3() })
                    .font_family(MONO)
                    .text_size(fs(7.5))
                    .text_color(if selected { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_text(Field::WizardJava, path.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let api_line = jars::provider(&self.wizard.kind)
            .map(|p| {
                format!(
                    "Se descarga desde la API oficial de {} ({}): sin mirrors ni jars de terceros.",
                    p.label, p.api
                )
            })
            .unwrap_or_default();
        let own_jar_name = self
            .wizard
            .own_jar
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Elegir un .jar del disco…".to_string());

        let provider_cards: Vec<AnyElement> = jars::providers()
            .into_iter()
            .map(|p| {
                let id = p.id.to_string();
                let active = self.wizard.kind == p.id;
                let label = p.label.to_string();
                let api = format!("{} · {}", p.api, if p.supports_plugins { "plugins" } else { "mods" });
                div()
                    .id(SharedString::from(format!("wiz2-kind-{}", p.id)))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_w(px(0.))
                    .px(px(7.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if active { navy() } else { rule() })
                    .bg(if active { ok_bg() } else { paper3() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(fs(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink())
                                    .child(label),
                            )
                            .child(div().text_color(navy()).text_size(fs(8.)).child(if active { "●" } else { "" })),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w(px(0.))
                            .truncate()
                            .font_family(MONO)
                            .text_size(fs(6.5))
                            .text_color(mute())
                            .child(api),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.wizard.kind = id.clone();
                        this.wizard.error = None;
                        let suggested = match id.as_str() {
                            "velocity" => "velocity-proxy",
                            "fabric" => "fabric-1",
                            "purpur" => "purpur-1",
                            "vanilla" => "vanilla-1",
                            _ => "paper-1",
                        };
                        let existing: Vec<String> = this.state.board.instances.iter().map(|i| i.name.clone()).collect();
                        let unique = ops::unique_name(&existing, suggested);
                        this.set_text(Field::WizardName, unique);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let version_rows: Vec<AnyElement> = ["1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1"]
            .iter()
            .map(|v| {
                let version = v.to_string();
                let selected = version_now == *v;
                let stem = jars::jar_file_name(&self.wizard.kind, v, "");
                let detail = format!("{} · última build", stem.trim_end_matches(".jar"));
                div()
                    .id(SharedString::from(format!("wiz2-ver-{v}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(3.))
                    .when(selected, |d| d.bg(paper2()))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(
                        div()
                            .w(px(12.))
                            .font_family(MONO)
                            .text_size(fs(9.))
                            .text_color(if selected { navy() } else { mute() })
                            .child(if selected { "◉" } else { "○" }),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(9.))
                            .text_color(if selected { ink() } else { ink_soft() })
                            .child(version.clone()),
                    )
                    .child(div().flex_1())
                    .child(div().font_family(MONO).text_size(fs(7.5)).text_color(mute()).child(detail))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_text(Field::WizardVersion, version.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let file_name = if build_now.trim().is_empty() {
            jars::jar_file_name(&self.wizard.kind, &version_now, "")
        } else {
            jars::jar_file_name(&self.wizard.kind, &version_now, build_now.trim())
        };
        let api_host = jars::provider(&self.wizard.kind)
            .map(|p| p.api.to_string())
            .unwrap_or_default();
        let max_memory = self.state.board.settings.max_memory_mb;
        let accepts = self.wizard.accepts_eula;

        let left = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w(px(0.))
            .p(px(22.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .w_full()
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(
                        div()
                            .id("wiz2-tab-download")
                            .pb(px(5.))
                            .text_size(fs(10.))
                            .font_weight(if tab_download { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if tab_download { navy() } else { mute() })
                            .border_b(px(2.))
                            .border_color(if tab_download { navy() } else { rgba(0x00000000) })
                            .cursor_pointer()
                            .child("Descargar servidor")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.wizard.jar_tab = 0;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("wiz2-tab-own")
                            .pb(px(5.))
                            .text_size(fs(10.))
                            .font_weight(if !tab_download { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if !tab_download { navy() } else { mute() })
                            .border_b(px(2.))
                            .border_color(if !tab_download { navy() } else { rgba(0x00000000) })
                            .cursor_pointer()
                            .child("Usar un .jar propio")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.wizard.jar_tab = 1;
                                cx.notify();
                            })),
                    ),
            )
            .when(tab_download, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(label_section("TIPO DE SERVIDOR"))
                        .child(div().flex().gap_2().w_full().children(provider_cards))
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(4.))
                                .bg(paper2())
                                .text_size(fs(9.))
                                .text_color(ink_soft())
                                .child(api_line),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .w_full()
                                .child(label_section("VERSIÓN DE MINECRAFT"))
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(7.5))
                                        .text_color(mute())
                                        .child(format!("{} versiones", version_rows.len())),
                                ),
                        )
                        .child(div().flex().flex_col().children(version_rows))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .pt(px(4.))
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(7.5))
                                        .text_color(mute())
                                        .child("Otra versión:"),
                                )
                                .child(div().w(px(100.)).child(version_input))
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(7.5))
                                        .text_color(mute())
                                        .child("build:"),
                                )
                                .child(div().w(px(84.)).child(build_input)),
                        ),
                )
            })
            .when(!tab_download, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(label_section("¿YA TIENES EL .JAR?"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .px(px(10.))
                                .py(px(8.))
                                .rounded(px(4.))
                                .border_1()
                                .border_dashed()
                                .border_color(rule())
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .truncate()
                                        .font_family(MONO)
                                        .text_size(fs(8.5))
                                        .text_color(if self.wizard.own_jar.is_some() { ink() } else { mute() })
                                        .child(own_jar_name.clone()),
                                )
                                .child(btn_secondary(
                                    "wiz2-pick-jar",
                                    "Elegir un .jar del disco…",
                                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.pick_file("Elegir jar", cx, |this, file, _cx| {
                                            this.wizard.own_jar = Some(file);
                                            this.wizard.error = None;
                                        });
                                    }),
                                )),
                        )
                        .child(
                            div()
                                .text_size(fs(8.5))
                                .text_color(mute())
                                .child("Si eliges un .jar propio, CubeDeck no descarga nada: sólo lo copia y crea la estructura de carpetas."),
                        ),
                )
            });

        let right = div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(360.))
            .flex_none()
            .p(px(22.))
            .bg(paper2())
            .border_l_1()
            .border_color(rule_soft())
            .child(label_section("JAVA Y RECURSOS"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("Java"))
                    .child(java_input)
                    .when(!java_chips.is_empty(), |d| {
                        d.child(div().flex().flex_wrap().gap_1().children(java_chips))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("Flags JVM"))
                    .child(flags_input),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(format!("MEMORIA ASIGNADA · LÍMITE {max_memory} MB")),
                    )
                    .child(memory_input)
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(7.5))
                            .text_color(mute())
                            .child("Se aplica como -Xms y -Xmx en el arranque."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("PUERTO"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(port_input))
                            .child(btn_ghost(
                                "wiz-free-port",
                                "Siguiente libre",
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let p = this.state.board.next_free_port();
                                    this.set_text(Field::WizardPort, p.to_string());
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(self.checkbox(
                accepts,
                "Aceptar el EULA de Mojang por mí",
                "wiz-eula",
                cx,
                |this| this.wizard.accepts_eula = !this.wizard.accepts_eula,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(paper3())
                    .border_1()
                    .border_color(rule_soft())
                    .child(label_section("SE DESCARGARÁ"))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(ink_soft())
                            .child(if tab_download {
                                format!("{file_name} · {api_host} (o el .jar que elijas)")
                            } else {
                                format!("{own_jar_name} (no se descarga nada)")
                            }),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(paper())
                    .border_1()
                    .border_color(navy())
                    .child(label_section("LO PROPIO DE CUBEDECK"))
                    .child(
                        div()
                            .text_size(fs(8.5))
                            .text_color(ink_soft())
                            .child("Si eliges una carpeta de proyecto, la instancia nace dentro y usa los jars que ya tiene el proyecto."),
                    ),
            );

        div()
            .flex()
            .flex_row()
            .items_stretch()
            .w_full()
            .min_h(px(520.))
            .child(left)
            .child(right)
    }

    fn wizard_step_three(&mut self, _cx: &mut Context<Self>) -> Div {
        let destination = self.wizard_destination();
        let name = self.text(&Field::WizardName);
        let slug = ops::slugify(&name);
        let project_name = self
            .wizard
            .project_id
            .and_then(|pid| self.state.board.find_project(pid))
            .map(|p| p.name.clone());
        let version = self.text(&Field::WizardVersion);
        let build = self.text(&Field::WizardBuild);
        let file_name = if self.wizard.jar_tab == 0 {
            jars::jar_file_name(&self.wizard.kind, &version, if build.trim().is_empty() { "" } else { build.trim() })
        } else {
            self.wizard
                .own_jar
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "jar propio".into())
        };
        let rows = [
            ("Carpeta", destination.clone()),
            ("Slug", slug),
            ("Proyecto", project_name.unwrap_or_else(|| "Sin proyecto (instancia suelta)".into())),
            ("Tipo", format!("{} {}", jars::provider(&self.wizard.kind).map(|p| p.label).unwrap_or("?"), version)),
            ("Jar", file_name),
            ("Memoria", format!("{} MB · {}", self.text(&Field::WizardMemory), self.text(&Field::WizardFlags))),
            ("Java", self.text(&Field::WizardJava)),
            ("Puerto", self.text(&Field::WizardPort)),
            ("EULA", if self.wizard.accepts_eula { "eula=true" } else { "eula=false (tendrás que aceptarlo)" }.into()),
        ];
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(22.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rule())
                    .bg(paper3())
                    .child(label_section("RESUMEN DE LA NUEVA INSTANCIA"))
                    .children(rows.into_iter().map(|(k, v)| kv_row(k, v))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(4.))
                    .bg(ok_bg())
                    .child(label_section("LO PROPIO DE CUBEDECK"))
                    .child(
                        div()
                            .text_size(fs(10.))
                            .text_color(ink_soft())
                            .child("Se crearán server.properties, eula.txt, config.yml, plugins/ y la fila en SQLite. Si hay proyecto, la instancia nace dentro de su carpeta y comparte su biblioteca de plugins."),
                    ),
            )
    }
}
