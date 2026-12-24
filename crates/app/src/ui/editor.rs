//! Editor de configuración con árbol de archivos, resaltado por formato y
//! validación al guardar mediante `cfg`.

use std::fs;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{div, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window};

use super::home::provider_label;
use super::widgets::*;
use super::*;
use crate::theme::*;

fn default_config_template(inst: &model::Instance) -> String {
    format!(
        "# config.yml de {name}\n# Se valida con cfg al guardar: YAML, JSON, TOML y .properties.\nsettings:\n  motd: \"{name}\"\n  port: {port}\n  max-players: 20\n",
        name = inst.name,
        port = inst.port
    )
}

/// True si el archivo se puede abrir y editar como texto en el editor integrado.
pub fn is_editable_text_file(path: &std::path::Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    !matches!(cfg::extension(path), cfg::Format::Unknown)
        || matches!(
            ext.as_str(),
            "txt" | "log" | "conf" | "cfg" | "ini" | "md" | "sh" | "bat" | "csv" | "env"
        )
}

/// Convierte los saltos de línea del texto al fin de línea configurado.
fn apply_eol(text: &str, eol: &str) -> String {
    if crate::prefs::normalize_eol(eol) == "crlf" {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        text.replace("\r\n", "\n")
    }
}

fn supported_file(path: &std::path::Path) -> bool {
    !matches!(cfg::extension(path), cfg::Format::Unknown)
}

impl CubeDeck {
    pub fn ensure_editor_loaded(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.state.root.clone() else {
            return;
        };
        let inst = self
            .active_instance
            .and_then(|id| self.state.board.find_instance(id).cloned())
            .or_else(|| self.state.board.instances.first().cloned());
        let Some(inst) = inst else {
            self.editor = EditorState::default();
            self.set_text(Field::Editor, "");
            return;
        };
        if self.editor.instance_id == Some(inst.id) && self.editor.path.is_some() {
            let path = self.editor.path.clone().unwrap();
            if path.is_file() {
                return;
            }
        }
        let dir = ops::resolve_dir(&root, &inst.dir);
        let path = dir.join("config.yml");
        if !path.is_file() {
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(&path, default_config_template(&inst));
        }
        self.load_editor_file(inst.id, path, cx);
    }

    /// Abre un archivo de texto de la instancia en el editor integrado.
    pub fn open_file_in_editor(
        &mut self,
        instance_id: i64,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !is_editable_text_file(&path) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "El archivo".into());
            self.state.toast_err(format!(
                "{name} no es un archivo de texto editable."
            ));
            cx.notify();
            return;
        }
        self.active_instance = Some(instance_id);
        if let Some(inst) = self.state.board.find_instance(instance_id) {
            if inst.project.is_some() {
                self.active_project = inst.project;
            }
        }
        self.load_editor_file(instance_id, path, cx);
        self.editor.last_error = None;
        if !self.tabs.contains(&Tab::Editor) {
            self.tabs.push(Tab::Editor);
        }
        self.active = Tab::Editor;
        self.focus_field = Some(Field::Editor);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn load_editor_file(&mut self, instance_id: i64, path: PathBuf, cx: &mut Context<Self>) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        self.editor = EditorState {
            instance_id: Some(instance_id),
            path: Some(path),
            saved: text.clone(),
            last_error: None,
            collapsed: std::collections::HashSet::new(),
        };
        self.inputs.insert(Field::Editor, InputBuf::new(text));
        self.focus_field = Some(Field::Editor);
        cx.notify();
    }

    pub fn editor_dirty(&self) -> bool {
        self.inputs
            .get(&Field::Editor)
            .map(|b| b.text != self.editor.saved)
            .unwrap_or(false)
    }

    pub fn save_editor(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.editor.path.clone() else {
            self.state.toast_err("No hay archivo abierto en el editor.");
            cx.notify();
            return false;
        };
        let text = self.text(&Field::Editor);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".into());
        match cfg::check_path(&path, &text) {
            Err(e) => {
                self.editor.last_error = Some(e.to_string());
                let message = format!("No se guardó {file_name}: {e}");
                self.state.toast_err(message);
                cx.notify();
                false
            }
            Ok(keys) => {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let out = apply_eol(&text, &self.state.prefs.editor_eol);
                match fs::write(&path, out.as_bytes()) {
                    Ok(()) => {
                        self.editor.saved = text;
                        self.editor.last_error = None;
                        self.state.log_event(
                            self.editor.instance_id,
                            "info",
                            &format!("{file_name} guardado · {keys} claves"),
                        );
                        self.state.toast_ok(format!("{file_name} guardado · {keys} claves"));
                        cx.notify();
                        true
                    }
                    Err(e) => {
                        self.state.toast_err(format!("No se pudo escribir {file_name}: {e}"));
                        cx.notify();
                        false
                    }
                }
            }
        }
    }

    /// Guardado automático silencioso tras editar, si está activado y el
    /// contenido es válido.
    pub fn autosave_editor(&mut self) {
        if !self.state.prefs.editor_autosave {
            return;
        }
        let Some(path) = self.editor.path.clone() else {
            return;
        };
        let text = self.text(&Field::Editor);
        if text == self.editor.saved {
            return;
        }
        if cfg::check_path(&path, &text).is_err() {
            return;
        }
        let out = apply_eol(&text, &self.state.prefs.editor_eol);
        if fs::write(&path, out.as_bytes()).is_ok() {
            self.editor.saved = text;
            self.editor.last_error = None;
        }
    }

    fn apply_and_reload(&mut self, cx: &mut Context<Self>) {
        if self.save_editor(cx) {
            if let Some(id) = self.editor.instance_id {
                if self.state.running.contains_key(&id) {
                    if self.state.prefs.editor_hot_reload {
                        match self.state.send_command(id, "reload confirm") {
                            Ok(()) => self.state.toast_ok("Guardado y recarga en caliente enviada (reload confirm)."),
                            Err(e) => self.state.toast_err(e),
                        }
                    } else {
                        self.state.toast_ok("Guardado. Hot-reload desactivado: los cambios se aplicarán al reiniciar.");
                    }
                } else {
                    self.state.toast_ok("Guardado. La instancia no está en marcha: se aplicará al arrancar.");
                }
            }
            cx.notify();
        }
    }

    fn editor_tree_entries(&self, inst: &model::Instance) -> Vec<(String, PathBuf, bool)> {
        let Some(root) = self.state.root.clone() else {
            return Vec::new();
        };
        let dir = ops::resolve_dir(&root, &inst.dir);
        let mut out: Vec<(String, PathBuf, bool)> = Vec::new();
        let mut top: Vec<String> = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let path = e.path();
                if path.is_file() && supported_file(&path) {
                    top.push(e.file_name().to_string_lossy().to_string());
                }
            }
        }
        top.sort();
        // config.yml primero, luego el resto.
        top.sort_by_key(|n| if n == "config.yml" { 0 } else if n == "server.properties" { 1 } else { 2 });
        for name in top {
            let path = dir.join(&name);
            let active = self.editor.path.as_ref() == Some(&path);
            out.push((name, path, active));
        }
        // config.yml de plugins: plugins/<Plugin>/config.yml
        let plugins = dir.join("plugins");
        if let Ok(rd) = fs::read_dir(&plugins) {
            let mut dirs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for pdir in dirs {
                let cfg_path = pdir.join("config.yml");
                if cfg_path.is_file() {
                    let plugin_name = pdir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let active = self.editor.path.as_ref() == Some(&cfg_path);
                    out.push((format!("plugins/{plugin_name}/config.yml"), cfg_path, active));
                }
            }
        }
        // Si el archivo abierto no está en el árbol (por ejemplo, un log o un
        // archivo abierto desde Archivos), se muestra resaltado arriba.
        if let Some(current) = &self.editor.path {
            if !out.iter().any(|(_, p, _)| p == current) {
                let label = current
                    .strip_prefix(&dir)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| {
                        current
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default()
                    });
                out.insert(0, (label, current.clone(), true));
            }
        }
        out
    }

    fn editor_line(text: &str, error_line: Option<usize>, line_no: usize) -> Div {
        let row = div()
            .flex()
            .items_start()
            .font_family(MONO)
            .text_size(fs(10.))
            .when(error_line == Some(line_no), |d| d.bg(err_bg()));
        let trimmed = text.trim_start();
        let is_comment = trimmed.starts_with('#') || trimmed.starts_with('!');
        let lead_spaces = text.len() - trimmed.len();
        if is_comment {
            return row
                .child(div().flex_none().w(px(30.)).pr(px(8.)).text_color(mute()).child(format!("{line_no:02}")))
                .child(div().flex_none().text_color(mute()).child(format!("{}{}", " ".repeat(lead_spaces), trimmed)));
        }
        // Separa clave y valor en YAML/TOML/properties.
        let mut sep_at: Option<(usize, char)> = None;
        for (i, ch) in text.char_indices() {
            if ch == ':' || ch == '=' {
                sep_at = Some((i, ch));
                break;
            }
        }
        if let Some((idx, _)) = sep_at {
            let key = text[..idx].to_string();
            let rest = text[idx..].to_string();
            row.child(div().flex_none().w(px(30.)).pr(px(8.)).text_color(mute()).child(format!("{line_no:02}")))
                .child(
                    div()
                        .flex_none()
                        .text_color(if error_line == Some(line_no) { red() } else { navy() })
                        .font_weight(FontWeight::MEDIUM)
                        .child(key),
                )
                .child(div().text_color(ink_soft()).child(rest))
        } else {
            row.child(div().flex_none().w(px(30.)).pr(px(8.)).text_color(mute()).child(format!("{line_no:02}")))
                .child(div().text_color(ink_soft()).child(if text.is_empty() { " ".to_string() } else { text.to_string() }))
        }
    }

    pub fn view_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        if self.editor.path.is_none() && self.active_instance.is_some() {
            self.ensure_editor_loaded(cx);
        }
        let Some(inst_id) = self.editor.instance_id else {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "Sin archivo que editar",
                    "Crea una instancia y abre su pestaña «config.yml» para editar y validar su configuración.",
                ));
        };
        let Some(inst) = self.state.board.find_instance(inst_id).cloned() else {
            return div().flex().flex_col().flex_1().items_center().justify_center().child(empty_state(
                "Instancia no encontrada",
                "El archivo abierto pertenece a una instancia que ya no existe.",
            ));
        };
        let Some(path) = self.editor.path.clone() else {
            return div().flex().flex_col().flex_1().items_center().justify_center().child(empty_state(
                "Sin archivo que editar",
                "Elige un archivo del árbol de la izquierda.",
            ));
        };
        let text = self.text(&Field::Editor);
        let validation: Option<Result<usize, cfg::ConfigError>> = if self.state.prefs.editor_validate_live {
            Some(cfg::check_path(&path, &text))
        } else {
            self.editor
                .last_error
                .clone()
                .map(|err| Err(cfg::ConfigError::new(None, err)))
        };
        let error_line = validation
            .as_ref()
            .and_then(|v| v.as_ref().err())
            .and_then(|e| e.line);
        let dirty = self.editor_dirty();
        let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let format = cfg::extension(&path);
        let lines: Vec<&str> = text.split('\n').collect();
        let line_count = lines.len();
        let font_size = self.state.prefs.editor_font_size.clamp(9, 24) as f32;

        // Árbol de archivos
        let tree = self.editor_tree_entries(&inst);
        let tree_rows: Vec<AnyElement> = tree
            .iter()
            .map(|(label, path, active)| {
                let p = path.clone();
                let parts: Vec<&str> = label.split('/').collect();
                let depth = parts.len().saturating_sub(1);
                let name = (*parts.last().unwrap_or(&"")).to_string();
                let parent = if depth > 0 {
                    format!("{}/", parts[..depth].join("/"))
                } else {
                    String::new()
                };
                let is_plugin = label.starts_with("plugins/");
                let indent = 10.0 + (depth.min(3) as f32) * 12.0;
                div()
                    .id(SharedString::from(format!("tree-{label}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .pl(px(indent))
                    .pr(px(8.))
                    .py(px(4.))
                    .rounded(px(3.))
                    .when(*active, |d| d.bg(paper3()).border_1().border_color(navy()))
                    .when(!*active, |d| d.cursor_pointer().hover(|s| s.bg(hover_bg())))
                    .child(div().flex_none().font_family(MONO).text_size(fs(8.5)).text_color(if *active { navy() } else { mute() }).child(if is_plugin { "◈" } else { "≡" }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .when(depth > 0, |d| {
                                d.child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(7.5))
                                        .text_color(mute())
                                        .truncate()
                                        .child(parent.clone()),
                                )
                            })
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(9.))
                                    .text_color(if *active { ink() } else { ink_soft() })
                                    .truncate()
                                    .child(name.clone()),
                            ),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if this.editor_dirty() {
                            this.state.toast_err("Hay cambios sin guardar: guarda o recarga antes de cambiar de archivo.");
                            cx.notify();
                            return;
                        }
                        this.load_editor_file(inst_id, p.clone(), cx);
                        window.focus(&this.focus, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        let left = div()
            .flex()
            .flex_col()
            .w(px(206.))
            .flex_none()
            .h_full()
            .bg(paper2())
            .border_r_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.))
                    .py(px(10.))
                    .child(label_section(format!("ARCHIVOS · {}", provider_label(&inst).to_uppercase())))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(inst.name.clone())),
            )
            .child(div().px(px(6.)).py(px(4.)).child(label_section("CONFIGURABLES")))
            .child(div().flex().flex_col().gap(px(2.)).px(px(6.)).children(tree_rows))
            .child(div().flex_1())
            .child(
                div()
                    .m(px(10.))
                    .p(px(9.))
                    .rounded(px(4.))
                    .border_1()
                    .border_dashed()
                    .border_color(rule())
                    .text_size(fs(8.5))
                    .text_color(mute())
                    .child("Formatos admitidos: .yml .yaml .json .toml .properties. El editor valida con cfg antes de escribir."),
            );

        // Cabecera del editor
        let editor_head = div()
            .flex()
            .items_center()
            .justify_between()
            .flex_none()
            .h(px(38.))
            .px(px(14.))
            .bg(paper3())
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(mute()).child(inst.name.clone()))
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(rule()).child("/"))
                    .child(div().font_family(MONO).text_size(fs(9.5)).text_color(ink()).child(file_name.clone()))
                    .when(dirty, |d| {
                        d.child(dot(red())).child(div().font_family(MONO).text_size(fs(8.)).text_color(red()).child("sin guardar"))
                    })
                    .when(!dirty, |d| {
                        d.child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("guardado"))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(format!("ESQUEMA cfg · {}", format.as_str().to_uppercase())))
                    .child(btn_secondary(
                        "editor-save",
                        "Guardar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.save_editor(cx);
                        }),
                    ))
                    .child(btn_primary(
                        "editor-apply",
                        "⇅ Aplicar y recargar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.apply_and_reload(cx)),
                    )),
            );

        // Cuerpo del editor con plegado de bloques YAML.
        let editor_buf = self.inputs.get(&Field::Editor).cloned().unwrap_or_default();
        let cursor_line = {
            let mut c = editor_buf.cursor.min(text.len());
            while c > 0 && !text.is_char_boundary(c) {
                c -= 1;
            }
            text[..c].matches('\n').count()
        };
        let caret_visible = self.focus_field == Some(Field::Editor) && self.caret_on;
        let fold_map = fold_ranges(&lines);
        let mut folded_count = 0usize;
        let mut line_els: Vec<Div> = Vec::new();
        let mut i = 0usize;
        while i < lines.len() {
            let fold_end = fold_map.get(&i).copied();
            let is_collapsed = fold_end.is_some() && self.editor.collapsed.contains(&i);
            let fold_marker: AnyElement = if let Some(end) = fold_end {
                let line_idx = i;
                let count = end - i;
                div()
                    .id(SharedString::from(format!("fold-{line_idx}")))
                    .flex_none()
                    .w(px(18.))
                    .flex()
                    .justify_center()
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .text_color(navy())
                    .cursor_pointer()
                    .hover(|s| s.text_color(ink()))
                    .child(if is_collapsed { format!("▸{count}") } else { "▾".to_string() })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if !this.editor.collapsed.remove(&line_idx) {
                            this.editor.collapsed.insert(line_idx);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            } else {
                div().flex_none().w(px(18.)).into_any_element()
            };
            let mut el = Self::editor_line(lines[i], error_line, i + 1);
            el = el.text_size(fs(font_size));
            el = el.flex_1().min_w(px(0.));
            if i == cursor_line && caret_visible && !is_collapsed {
                el = el.child(caret_bar(ink()));
            }
            line_els.push(
                div()
                    .flex()
                    .items_start()
                    .w_full()
                    .child(fold_marker)
                    .child(el),
            );
            if is_collapsed {
                if let Some(end) = fold_end {
                    let hidden = end - i;
                    folded_count += hidden;
                    line_els.push(
                        div()
                            .flex()
                            .items_center()
                            .w_full()
                            .pl(px(48.))
                            .py(px(1.))
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(format!("… {hidden} líneas plegadas (clic en ▸ para mostrar)")),
                    );
                    i = end + 1;
                    continue;
                }
            }
            i += 1;
        }
        let editor_scroll = div()
            .id("editor-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .bg(paper3())
            .overflow_y_scroll()
            .cursor_text()
            .py(px(10.))
            .children(line_els)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.focus_input(Field::Editor, window, cx);
                    }));

        let center = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .child(editor_head)
            .child(editor_scroll)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(26.))
                    .px(px(14.))
                    .bg(paper3())
                    .border_t_1()
                    .border_color(rule_soft())
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child({
                        let keys_label = validation
                            .as_ref()
                            .and_then(|v| v.as_ref().ok())
                            .map(|k| k.to_string())
                            .unwrap_or_else(|| "?".into());
                        let fold_part = if folded_count > 0 {
                            format!(" · {folded_count} líneas plegadas")
                        } else {
                            String::new()
                        };
                        format!(
                            "{line_count} líneas · {keys_label} claves{fold_part} · Ctrl+S guarda · Ctrl+V pega"
                        )
                    })
                    .child(format!("cursor: byte {}", self.inputs.get(&Field::Editor).map(|b| b.cursor).unwrap_or(0))),
            );

        // Panel de validación
        let (badge, box_el): (Div, Div) = match &validation {
            Some(Ok(keys)) => (
                pill("VÁLIDO", ok_bg(), navy()),
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(ok_bg())
                    .border_1()
                    .border_color(navy())
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(navy()).child(format!("✓ {keys} claves · sin errores de sintaxis")))
                    .child(div().text_size(fs(9.)).text_color(ink_soft()).child("El archivo se puede guardar. Al guardar se escribe en disco y se registra el evento.")),
            ),
            Some(Err(e)) => (
                pill("1 ERROR", err_bg(), red()),
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(err_bg())
                    .border_1()
                    .border_color(red())
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(red()).child(match e.line {
                        Some(l) => format!("línea {l}: {}", e.message),
                        None => e.message.clone(),
                    }))
                    .child(div().text_size(fs(9.)).text_color(ink_soft()).child("Guardar está bloqueado hasta corregir el error: no se escribe nada en disco.")),
            ),
            None => (
                pill("SIN VALIDAR", warn_bg(), amber()),
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(warn_bg())
                    .border_1()
                    .border_color(rule())
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(ink_soft()).child("Validación en vivo desactivada"))
                    .child(div().text_size(fs(9.)).text_color(mute()).child("El archivo se validará al guardar (Ctrl+S). Si hay un error, se mostrará aquí y no se escribirá nada.")),
            ),
        };
        let reload_path = path.clone();
        let schema = schema_fields(format, &text);
        let right = div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(268.))
            .flex_none()
            .h_full()
            .px(px(14.))
            .py(px(12.))
            .bg(paper())
            .border_l_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section("VALIDACIÓN"))
                    .child(badge),
            )
            .child(box_el)
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section(format!("CAMPOS DEL ESQUEMA · {}", schema.len())))
                    .when(schema.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(fs(9.))
                                .text_color(mute())
                                .child("Sin campos detectados en este documento (o el formato no es YAML, JSON, TOML o properties)."),
                        )
                    })
                    .children(schema.iter().take(14).map(|(k, v)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .w_full()
                            .py(px(1.))
                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(navy()).child(k.clone()))
                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(v.clone()))
                    })),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("ARCHIVO"))
                    .child(kv_row("Ruta", file_name.clone()))
                    .child(kv_row("Formato", format.as_str()))
                    .child(kv_row("Líneas", line_count.to_string()))
                    .child(kv_row("Guardado", if dirty { "cambios pendientes" } else { "al día" })),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("HOT-RELOAD AL GUARDAR"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .w_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(fs(9.))
                                    .text_color(ink_soft())
                                    .child("Recarga sólo el plugin (reload confirm), no el servidor"),
                            )
                            .child(
                                div()
                                    .id("editor-hot-reload")
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .w(px(36.))
                                    .h(px(18.))
                                    .rounded(px(9.))
                                    .bg(if self.state.prefs.editor_hot_reload { navy() } else { rule_soft() })
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(12.))
                                            .h(px(12.))
                                            .rounded(px(6.))
                                            .bg(paper3())
                                            .ml(if self.state.prefs.editor_hot_reload { px(21.) } else { px(3.) }),
                                    )
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.state.prefs.editor_hot_reload = !this.state.prefs.editor_hot_reload;
                                        this.state.persist_prefs();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("ATAJOS"))
                    .child(div().text_size(fs(9.5)).text_color(ink_soft()).child("Ctrl+S guarda y valida. Ctrl+V pega desde el portapapeles. Enter añade una línea; Tab inserta dos espacios. Pulsa ▾/▸ para plegar bloques.")),
            )
            .child(div().flex_1())
            .child(btn_secondary(
                "editor-reload",
                "↻ Recargar del disco",
                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.load_editor_file(inst_id, reload_path.clone(), cx);
                    this.state.toast_ok("Archivo recargado desde el disco");
                    cx.notify();
                }),
            ));

        div().flex().flex_row().flex_1().min_h(px(0.)).w_full().child(left).child(center).child(right)
    }
}

/// Rangos plegables de un documento YAML: líneas que abren un bloque `clave:`
/// con al menos una línea hija más indentada.
fn fold_ranges(lines: &[&str]) -> std::collections::HashMap<usize, usize> {
    fn indent_of(line: &str) -> usize {
        line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
    }
    let mut map = std::collections::HashMap::new();
    for i in 0..lines.len() {
        let trimmed = lines[i].trim();
        if !trimmed.ends_with(':') || trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let base = indent_of(lines[i]);
        let mut end = i;
        for (j, l) in lines.iter().enumerate().skip(i + 1) {
            if l.trim().is_empty() {
                continue;
            }
            if indent_of(l) > base {
                end = j;
            } else {
                break;
            }
        }
        if end > i {
            map.insert(i, end);
        }
    }
    map
}

fn short_value(raw: &str) -> String {
    let cleaned = raw.replace('\n', " ");
    let trimmed = cleaned.trim();
    let mut out: String = trimmed.chars().take(22).collect();
    if trimmed.chars().count() > 22 {
        out.push('…');
    }
    out
}

/// Campos del documento (rutas de clave y valor actual) para el panel de
/// esquema del editor. No pretende validar el esquema de cada plugin.
fn schema_fields(format: cfg::Format, text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    match format {
        cfg::Format::Yaml | cfg::Format::Yml => {
            if let Ok(serde_yaml::Value::Mapping(map)) =
                serde_yaml::from_str::<serde_yaml::Value>(text)
            {
                for (k, v) in map {
                    let key = match k {
                        serde_yaml::Value::String(s) => s,
                        other => format!("{other:?}"),
                    };
                    collect_schema_yaml(&key, &v, &mut out, 1);
                }
            }
        }
        cfg::Format::Json => {
            if let Ok(serde_json::Value::Object(map)) =
                serde_json::from_str::<serde_json::Value>(text)
            {
                for (k, v) in map {
                    collect_schema_json(&k, &v, &mut out, 1);
                }
            }
        }
        cfg::Format::Toml => {
            if let Ok(toml::Value::Table(table)) = toml::from_str::<toml::Value>(text) {
                for (k, v) in table {
                    collect_schema_toml(&k, &v, &mut out, 1);
                }
            }
        }
        cfg::Format::Properties => {
            for (k, v) in mc::Properties::parse(text).entries() {
                out.push((k.to_string(), short_value(v)));
            }
        }
        cfg::Format::Unknown => {}
    }
    out.truncate(30);
    out
}

fn collect_schema_yaml(
    prefix: &str,
    value: &serde_yaml::Value,
    out: &mut Vec<(String, String)>,
    depth: usize,
) {
    match value {
        serde_yaml::Value::Mapping(m) if depth < 3 => {
            for (k, v) in m {
                let key = match k {
                    serde_yaml::Value::String(s) => s.clone(),
                    other => format!("{other:?}"),
                };
                collect_schema_yaml(&format!("{prefix}.{key}"), v, out, depth + 1);
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            if seq.iter().any(|x| x.is_mapping() || x.is_sequence()) {
                for item in seq.iter().take(4) {
                    collect_schema_yaml(&format!("{prefix}.*"), item, out, depth + 1);
                }
            } else {
                out.push((prefix.to_string(), format!("[{}]", seq.len())));
            }
        }
        serde_yaml::Value::String(s) => out.push((prefix.to_string(), short_value(s))),
        serde_yaml::Value::Bool(b) => out.push((prefix.to_string(), b.to_string())),
        serde_yaml::Value::Number(n) => out.push((prefix.to_string(), n.to_string())),
        serde_yaml::Value::Null => out.push((prefix.to_string(), "null".to_string())),
        other => out.push((prefix.to_string(), short_value(&format!("{other:?}")))),
    }
}

fn collect_schema_json(
    prefix: &str,
    value: &serde_json::Value,
    out: &mut Vec<(String, String)>,
    depth: usize,
) {
    match value {
        serde_json::Value::Object(m) if depth < 3 => {
            for (k, v) in m {
                collect_schema_json(&format!("{prefix}.{k}"), v, out, depth + 1);
            }
        }
        serde_json::Value::Array(items) => {
            if items.iter().any(|x| x.is_object() || x.is_array()) {
                for item in items.iter().take(4) {
                    collect_schema_json(&format!("{prefix}.*"), item, out, depth + 1);
                }
            } else {
                out.push((prefix.to_string(), format!("[{}]", items.len())));
            }
        }
        serde_json::Value::String(s) => out.push((prefix.to_string(), short_value(s))),
        other => out.push((prefix.to_string(), short_value(&other.to_string()))),
    }
}

fn collect_schema_toml(
    prefix: &str,
    value: &toml::Value,
    out: &mut Vec<(String, String)>,
    depth: usize,
) {
    match value {
        toml::Value::Table(t) if depth < 3 => {
            for (k, v) in t {
                collect_schema_toml(&format!("{prefix}.{k}"), v, out, depth + 1);
            }
        }
        toml::Value::Array(items) => {
            if items.iter().any(|x| x.is_table() || x.is_array()) {
                for item in items.iter().take(4) {
                    collect_schema_toml(&format!("{prefix}.*"), item, out, depth + 1);
                }
            } else {
                out.push((prefix.to_string(), format!("[{}]", items.len())));
            }
        }
        other => out.push((prefix.to_string(), short_value(&other.to_string()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editable_text_files_include_configs_and_logs() {
        assert!(is_editable_text_file(std::path::Path::new("config.yml")));
        assert!(is_editable_text_file(std::path::Path::new("server.properties")));
        assert!(is_editable_text_file(std::path::Path::new("settings.json")));
        assert!(is_editable_text_file(std::path::Path::new("logs/latest.log")));
        assert!(is_editable_text_file(std::path::Path::new("notes.txt")));
        assert!(!is_editable_text_file(std::path::Path::new("plugin.jar")));
        assert!(!is_editable_text_file(std::path::Path::new("world/level.dat")));
        assert!(!is_editable_text_file(std::path::Path::new("data.db")));
    }

    #[test]
    fn eol_conversion_switches_between_lf_and_crlf() {
        assert_eq!(apply_eol("a\nb\n", "lf"), "a\nb\n");
        assert_eq!(apply_eol("a\r\nb\r\n", "lf"), "a\nb\n");
        assert_eq!(apply_eol("a\nb\n", "crlf"), "a\r\nb\r\n");
        assert_eq!(apply_eol("a\r\nb", "crlf"), "a\r\nb");
    }
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    #[test]
    fn fold_ranges_detect_yaml_blocks() {
        let text = "settings:\n  velocity:\n    enabled: true\n  paper:\n    max-players: 20\nplayers:\n  - alias: Alex\n    rank: admin\nmotd: hola\n";
        let lines: Vec<&str> = text.lines().collect();
        let ranges = fold_ranges(&lines);
        assert_eq!(ranges.get(&0), Some(&4));
        assert_eq!(ranges.get(&1), Some(&2));
        assert_eq!(ranges.get(&3), Some(&4));
        assert_eq!(ranges.get(&5), Some(&7));
        assert_eq!(ranges.get(&8), None);
        assert_eq!(ranges.get(&9), None);
    }

    #[test]
    fn schema_fields_lists_yaml_json_and_properties() {
        let yaml = "settings:\n  velocity:\n    enabled: true\nstorage:\n  type: sqlite\nrewards:\n  tiers:\n    bronze: 120\n    gold: 480\n";
        let fields = schema_fields(cfg::Format::Yaml, yaml);
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"settings.velocity.enabled"));
        assert!(keys.contains(&"storage.type"));
        assert!(keys.contains(&"rewards.tiers.bronze"));
        let bronze = fields.iter().find(|(k, _)| k == "rewards.tiers.bronze").unwrap();
        assert_eq!(bronze.1, "120");

        let json = r#"{"a": {"b": 1}, "list": [{"x": "y"}]}"#;
        let fields = schema_fields(cfg::Format::Json, json);
        let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"a.b"));
        assert!(keys.contains(&"list.*.x"));

        let props = schema_fields(cfg::Format::Properties, "motd=Hola\nserver-port=25565\n");
        assert_eq!(props, vec![("motd".into(), "Hola".into()), ("server-port".into(), "25565".into())]);
    }
}
