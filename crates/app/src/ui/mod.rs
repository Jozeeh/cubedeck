//! Interfaz GPUI de CubeDeck: cromo, pestañas, puerta de carpeta raíz y
//! enrutado de vistas.

pub mod dbview;
pub mod editor;
pub mod home;
pub mod instance;
pub mod logs;
pub mod overlays;
pub mod project;
pub mod settings;
pub mod widgets;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    div, rgba, AnyElement, App, Bounds, ClickEvent, Context, Div, FocusHandle,
    FontWeight, KeyDownEvent, MouseButton, PathPromptOptions, Render, ScrollHandle,
    SharedString, Task, TitlebarOptions, Window, WindowBounds, WindowOptions, size,
};

static UI_SCALE_MILLI: AtomicU32 = AtomicU32::new(1000);
static TEXT_SCALE_MILLI: AtomicU32 = AtomicU32::new(1000);

/// Factor de escala global de la interfaz (se cambia en Ajustes).
pub fn ui_scale() -> f32 {
    UI_SCALE_MILLI.load(Ordering::Relaxed) as f32 / 1000.0
}

/// Aplica el factor de escala global; todas las medidas `px()` de la UI lo usan.
pub fn set_ui_scale(scale: f32) {
    let clamped = crate::prefs::clamp_ui_scale(scale);
    UI_SCALE_MILLI.store((clamped * 1000.0).round() as u32, Ordering::Relaxed);
}

/// Píxeles lógicos escalados por la preferencia `ui_scale`.
pub fn px(value: f32) -> gpui::Pixels {
    gpui::px(value * ui_scale())
}

/// Factor global de tamaño de texto (se cambia en Ajustes › Apariencia).
pub fn text_scale() -> f32 {
    TEXT_SCALE_MILLI.load(Ordering::Relaxed) as f32 / 1000.0
}

/// Aplica el factor de tamaño de texto a todas las medidas `fs()` de la UI.
pub fn set_text_scale(scale: f32) {
    let clamped = crate::prefs::clamp_text_scale(scale);
    TEXT_SCALE_MILLI.store((clamped * 1000.0).round() as u32, Ordering::Relaxed);
}

/// Píxeles de texto: escala de interfaz × tamaño de texto.
pub fn fs(value: f32) -> gpui::Pixels {
    px(value * text_scale())
}

/// Divide el texto en (antes, después) del cursor en un límite de carácter.
pub fn caret_split(text: &str, cursor: usize) -> (String, String) {
    let mut idx = cursor.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    (text[..idx].to_string(), text[idx..].to_string())
}

/// Barra de cursor parpadeante que se dibuja en los campos editables.
pub fn caret_bar(color: gpui::Rgba) -> gpui::Div {
    div()
        .flex_none()
        .w(px(1.5))
        .h(px(13.))
        .mx(px(1.))
        .rounded(px(0.5))
        .bg(color)
}

use crate::ops::{self, Warning};
use crate::schedule::ScheduleKind;
use crate::state::{AppState, NewInstanceRequest, StartOutcome, APP_VERSION};
use crate::theme::*;
use model::{Instance, State};
use widgets::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Home,
    Project(i64),
    Instance(i64),
    Editor,
    Logs,
    ProjectPlugins,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstSub {
    Resumen,
    Consola,
    Archivos,
    Plugins,
    Backups,
    Programaciones,
    Red,
    Arranque,
    Actividad,
}

pub const INST_SUBS: [(InstSub, &str); 9] = [
    (InstSub::Resumen, "Resumen"),
    (InstSub::Consola, "Consola"),
    (InstSub::Archivos, "Archivos"),
    (InstSub::Plugins, "Plugins"),
    (InstSub::Backups, "Backups"),
    (InstSub::Programaciones, "Programaciones"),
    (InstSub::Red, "Red"),
    (InstSub::Arranque, "Arranque"),
    (InstSub::Actividad, "Actividad"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectSub {
    Instancias,
    Biblioteca,
    Consolas,
    Plugins,
    Backups,
    Red,
    Actividad,
    Ajustes,
}

pub const PROJECT_SUBS: [(ProjectSub, &str); 8] = [
    (ProjectSub::Instancias, "Instancias"),
    (ProjectSub::Biblioteca, "Biblioteca"),
    (ProjectSub::Consolas, "Consolas"),
    (ProjectSub::Plugins, "Plugins"),
    (ProjectSub::Backups, "Backups"),
    (ProjectSub::Red, "Red"),
    (ProjectSub::Actividad, "Actividad"),
    (ProjectSub::Ajustes, "Ajustes"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Apariencia,
    General,
    Java,
    Instancias,
    Plugins,
    Editor,
    Despliegue,
    Consola,
    Actualizaciones,
}

pub const SETTINGS_SECTIONS: [(SettingsSection, &str, &str); 9] = [
    (SettingsSection::General, "Almacenamiento", "Almacenamiento"),
    (SettingsSection::Java, "Java", "Java"),
    (SettingsSection::Instancias, "Instancias", "Instancias"),
    (SettingsSection::Plugins, "Plugins", "Plugins"),
    (SettingsSection::Editor, "Editor", "Editor"),
    (SettingsSection::Despliegue, "Despliegue", "Despliegue"),
    (SettingsSection::Consola, "Consola", "Consola"),
    (SettingsSection::Actualizaciones, "Actualizaciones", "Actualizaciones"),
    (SettingsSection::Apariencia, "Apariencia", "Apariencia"),
];

#[derive(Clone, Debug)]
pub enum PromptAction {
    RenameFile { instance_id: i64, path: PathBuf },
    NewFile { instance_id: i64, dir: PathBuf },
    NewFolder { instance_id: i64, dir: PathBuf },
    DeployTarget,
    AddVariable { instance_id: i64 },
}

#[derive(Clone, Debug)]
pub enum Modal {
    NewProject,
    Wizard,
    ConfirmExit { live: usize },
    ConfirmStart { instance_id: i64, warnings: Vec<Warning> },
    ConfirmRestore { instance_id: i64, zip: PathBuf, name: String },
    ConfirmDeleteFile { instance_id: i64, path: PathBuf, is_dir: bool },
    ConfirmVacuum { instance_id: i64, path: PathBuf },
    Prompt { title: String, hint: String, action: PromptAction },
    Search,
    PickInstanceToDuplicate,
    PickInstanceToDeploy,
    Info { title: String, message: String },
}

#[derive(Clone, Debug)]
pub struct WizardState {
    pub step: u8,
    pub kind: String,
    pub jar_tab: u8,
    pub own_jar: Option<PathBuf>,
    pub accepts_eula: bool,
    pub project_id: Option<i64>,
    pub error: Option<String>,
}

impl Default for WizardState {
    fn default() -> Self {
        WizardState {
            step: 1,
            kind: "paper".to_string(),
            jar_tab: 0,
            own_jar: None,
            accepts_eula: false,
            project_id: None,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EditorState {
    pub instance_id: Option<i64>,
    pub path: Option<PathBuf>,
    pub saved: String,
    pub last_error: Option<String>,
    pub collapsed: std::collections::HashSet<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    GateRoot,
    WizardName,
    WizardVersion,
    WizardBuild,
    WizardPort,
    WizardMemory,
    WizardFlags,
    WizardJava,
    LaunchJava,
    LaunchFlags,
    LaunchMemory,
    LaunchPort,
    LaunchMaxPlayers,
    LaunchJar,
    LaunchOnlineMode,
    LaunchViewDistance,
    LaunchDifficulty,
    LaunchMotd,
    NewProjectName,
    NewProjectDesc,
    ProjectName,
    ProjectDesc,
    ConsoleInput,
    ConsoleInput2,
    FilesFilter,
    LogFilter,
    DbQuery,
    Editor,
    ModalInput,
    Search,
    ScheduleHour,
    ScheduleMinute,
    SettingsDefaultJava,
    SettingsDefaultVersion,
    SettingsDefaultFlags,
    SettingsMaxMemory,
    SettingsDefaultMemory,
    SettingsSuffixPlugin,
    SettingsSuffixMod,
}

#[derive(Clone, Debug, Default)]
pub struct InputBuf {
    pub text: String,
    pub cursor: usize,
}

impl InputBuf {
    pub fn new(text: impl Into<String>) -> InputBuf {
        let text = text.into();
        let cursor = text.len();
        InputBuf { text, cursor }
    }

    pub fn set(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.len();
    }

    fn clamp(&mut self) {
        if self.cursor > self.text.len() {
            self.cursor = self.text.len();
        }
        while self.cursor > 0 && !self.text.is_char_boundary(self.cursor) {
            self.cursor -= 1;
        }
    }

    pub fn insert(&mut self, ch: char) {
        self.clamp();
        self.text.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    pub fn insert_str(&mut self, s: &str) {
        self.clamp();
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
    }

    pub fn backspace(&mut self) {
        self.clamp();
        if self.cursor == 0 {
            return;
        }
        let prev = self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.text.replace_range(prev..self.cursor, "");
        self.cursor = prev;
    }

    pub fn delete(&mut self) {
        self.clamp();
        if self.cursor >= self.text.len() {
            return;
        }
        let next = self.text[self.cursor..]
            .char_indices()
            .nth(1)
            .map(|(i, _)| self.cursor + i)
            .unwrap_or(self.text.len());
        self.text.replace_range(self.cursor..next, "");
    }

    pub fn left(&mut self) {
        self.clamp();
        if self.cursor > 0 {
            self.cursor = self.text[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    pub fn right(&mut self) {
        self.clamp();
        if self.cursor < self.text.len() {
            self.cursor = self.text[self.cursor..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.cursor + i)
                .unwrap_or(self.text.len());
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.text.len();
    }
}

pub struct CubeDeck {
    pub state: AppState,
    pub focus: FocusHandle,
    pub focus_field: Option<Field>,
    pub inputs: HashMap<Field, InputBuf>,
    pub tabs: Vec<Tab>,
    pub active: Tab,
    pub active_project: Option<i64>,
    pub active_instance: Option<i64>,
    pub project_sub: ProjectSub,
    pub inst_sub: InstSub,
    pub settings_section: SettingsSection,
    pub modal: Option<Modal>,
    pub wizard: WizardState,
    pub editor: EditorState,
    pub db_view: dbview::DbView,
    pub files_rel: String,
    pub log_instance: Option<i64>,
    pub log_levels: [bool; 3],
    pub schedule_kind: ScheduleKind,
    pub schedule_days: [bool; 7],
    pub schedule_error: Option<String>,
    pub schedule_form_open: bool,
    pub schedule_runs_open: bool,
    pub console_scroll: ScrollHandle,
    pub console_split: bool,
    pub console_menu: bool,
    pub split_instance: Option<i64>,
    pub console_scroll2: ScrollHandle,
    pub history_idx: Option<usize>,
    pub split_history_idx: Option<usize>,
    pub caret_on: bool,
    caret_tick: Instant,
    pub gate_error: Option<String>,
    pub launch_for: Option<i64>,
    pub launch_online_mode: bool,
    pub launch_tab: u8,
    restore_size: Option<(f32, f32)>,
    close_hook: bool,
    allow_close: bool,
    last_log_len: usize,
    _task: Task<()>,
}

impl CubeDeck {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut state = AppState::new();
        set_ui_scale(state.prefs.ui_scale);
        set_text_scale(state.prefs.text_scale);
        crate::theme::apply_theme(&state.prefs.theme);
        if state.prefs.check_updates_on_start {
            state.spawn_update_check();
        }
        let task = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let updated = this.update(cx, |this, cx| {
                if this.tick() {
                    cx.notify();
                }
            });
            if updated.is_err() {
                break;
            }
        });
        let mut inputs = HashMap::new();
        let default_root = default_root_suggestion();
        inputs.insert(Field::GateRoot, InputBuf::new(default_root));
        inputs.insert(Field::FilesFilter, InputBuf::default());
        inputs.insert(Field::LogFilter, InputBuf::default());
        inputs.insert(Field::Search, InputBuf::default());
        inputs.insert(Field::ConsoleInput, InputBuf::default());
        inputs.insert(Field::ConsoleInput2, InputBuf::default());
        inputs.insert(Field::Editor, InputBuf::default());
        inputs.insert(Field::NewProjectName, InputBuf::default());
        inputs.insert(Field::NewProjectDesc, InputBuf::default());
        inputs.insert(Field::ModalInput, InputBuf::default());
        inputs.insert(Field::WizardName, InputBuf::default());
        inputs.insert(Field::WizardVersion, InputBuf::new(state.board.settings.default_version.clone()));
        inputs.insert(Field::WizardBuild, InputBuf::default());
        inputs.insert(Field::WizardMemory, InputBuf::new(state.board.settings.default_memory_mb.to_string()));
        inputs.insert(Field::WizardFlags, InputBuf::new(state.board.settings.default_flags.clone()));
        inputs.insert(Field::WizardJava, InputBuf::new(state.board.settings.default_java.clone()));
        inputs.insert(Field::LaunchJava, InputBuf::default());
        inputs.insert(Field::LaunchFlags, InputBuf::default());
        inputs.insert(Field::LaunchMemory, InputBuf::default());
        inputs.insert(Field::LaunchPort, InputBuf::default());
        inputs.insert(Field::LaunchMaxPlayers, InputBuf::default());
        inputs.insert(Field::LaunchJar, InputBuf::default());
        inputs.insert(Field::LaunchOnlineMode, InputBuf::default());
        inputs.insert(Field::LaunchViewDistance, InputBuf::default());
        inputs.insert(Field::LaunchDifficulty, InputBuf::default());
        inputs.insert(Field::LaunchMotd, InputBuf::default());
        inputs.insert(Field::ScheduleHour, InputBuf::new("04"));
        inputs.insert(Field::ScheduleMinute, InputBuf::new("00"));
        {
            let s = &state.board.settings;
            inputs.insert(Field::SettingsDefaultJava, InputBuf::new(s.default_java.clone()));
            inputs.insert(Field::SettingsDefaultVersion, InputBuf::new(s.default_version.clone()));
            inputs.insert(Field::SettingsDefaultFlags, InputBuf::new(s.default_flags.clone()));
            inputs.insert(Field::SettingsMaxMemory, InputBuf::new(s.max_memory_mb.to_string()));
            inputs.insert(Field::SettingsDefaultMemory, InputBuf::new(s.default_memory_mb.to_string()));
            inputs.insert(Field::SettingsSuffixPlugin, InputBuf::new(s.disable_suffix_plugin.clone()));
            inputs.insert(Field::SettingsSuffixMod, InputBuf::new(s.disable_suffix_mod.clone()));
        }
        let focus_field = if state.has_root() { None } else { Some(Field::GateRoot) };
        CubeDeck {
            state,
            focus: cx.focus_handle(),
            focus_field,
            inputs,
            tabs: vec![Tab::Home],
            active: Tab::Home,
            active_project: None,
            active_instance: None,
            project_sub: ProjectSub::Instancias,
            inst_sub: InstSub::Resumen,
            settings_section: SettingsSection::General,
            modal: None,
            wizard: WizardState::default(),
            editor: EditorState::default(),
            db_view: dbview::DbView::default(),
            files_rel: String::new(),
            log_instance: None,
            log_levels: [true, true, true],
            schedule_kind: ScheduleKind::Backup,
            schedule_days: [true, true, true, true, true, true, true],
            schedule_error: None,
            schedule_form_open: false,
            schedule_runs_open: true,
            console_scroll: ScrollHandle::new(),
            console_split: false,
            console_menu: false,
            split_instance: None,
            console_scroll2: ScrollHandle::new(),
            history_idx: None,
            split_history_idx: None,
            caret_on: true,
            caret_tick: Instant::now(),
            gate_error: None,
            launch_for: None,
            launch_online_mode: true,
            launch_tab: 0,
            restore_size: None,
            close_hook: false,
            allow_close: false,
            last_log_len: 0,
            _task: task,
        }
    }

    fn tick(&mut self) -> bool {
        let mut changed = self.state.poll();
        // Parpadeo del cursor en el campo enfocado.
        if self.focus_field.is_some() {
            if self.caret_tick.elapsed() >= Duration::from_millis(530) {
                self.caret_tick = Instant::now();
                self.caret_on = !self.caret_on;
                changed = true;
            }
        } else if !self.caret_on {
            self.caret_on = true;
            changed = true;
        }
        if self.state.log.len() != self.last_log_len {
            self.last_log_len = self.state.log.len();
            if self.state.prefs.console_autoscroll {
                self.console_scroll.scroll_to_bottom();
                self.console_scroll2.scroll_to_bottom();
            }
        }
        changed
    }

    // -----------------------------------------------------------------
    // Entradas de texto
    // -----------------------------------------------------------------

    pub fn text(&self, field: &Field) -> String {
        self.inputs
            .get(field)
            .map(|b| b.text.clone())
            .unwrap_or_default()
    }

    pub fn set_text(&mut self, field: Field, text: impl Into<String>) {
        self.inputs.insert(field, InputBuf::new(text));
    }

    pub fn focus_field(&self, field: &Field) -> bool {
        self.focus_field.as_ref() == Some(field)
    }

    fn focus_input(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_field.as_ref() != Some(&field) {
            self.history_idx = None;
            self.split_history_idx = None;
        }
        self.focus_field = Some(field);
        self.caret_on = true;
        self.caret_tick = Instant::now();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        if ctrl && ks.key.eq_ignore_ascii_case("k") {
            self.open_modal(Modal::Search, window, cx);
            return;
        }
        if ctrl && self.modal.is_none() {
            if let Some(digit) = ks.key.chars().next().and_then(|c| c.to_digit(10)) {
                let idx = digit.saturating_sub(1) as usize;
                if let Some(tab) = self.tabs.get(idx).copied() {
                    self.activate_tab(tab, cx);
                    window.focus(&self.focus, cx);
                    cx.notify();
                    return;
                }
            }
        }
        let Some(field) = self.focus_field.clone() else {
            return;
        };
        let multiline = field == Field::Editor;
        if ctrl && ks.key.eq_ignore_ascii_case("s") && multiline {
            self.save_editor(cx);
            return;
        }
        if ctrl && ks.key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                let cleaned: String = if multiline {
                    text.replace("\r\n", "\n")
                } else {
                    text.replace(['\r', '\n'], " ")
                };
                self.input_mut(&field).insert_str(&cleaned);
                cx.notify();
            }
            return;
        }
        if ctrl {
            return;
        }
        let mut handled = true;
        match ks.key.as_str() {
            "backspace" => self.input_mut(&field).backspace(),
            "delete" => self.input_mut(&field).delete(),
            "left" => self.input_mut(&field).left(),
            "right" => self.input_mut(&field).right(),
            "home" => self.input_mut(&field).home(),
            "end" => self.input_mut(&field).end(),
            "up" if !multiline => self.recall_history(&field, true),
            "down" if !multiline => self.recall_history(&field, false),
            "enter" => {
                if multiline {
                    self.input_mut(&field).insert('\n');
                } else {
                    self.submit_field(&field, window, cx);
                }
            }
            "tab" => {
                if multiline {
                    self.input_mut(&field).insert_str("  ");
                } else {
                    handled = false;
                }
            }
            "escape" => {
                if self.modal.is_some() {
                    self.close_modal(cx);
                } else {
                    self.focus_field = None;
                    self.console_menu = false;
                }
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    if multiline {
                        let clean: String = ch.chars().filter(|c| !c.is_control() || *c == '\t').collect();
                        self.input_mut(&field).insert_str(&clean);
                    } else {
                        let clean: String = ch.chars().filter(|c| !c.is_control()).collect();
                        self.input_mut(&field).insert_str(&clean);
                    }
                } else {
                    handled = false;
                }
            }
        }
        if !handled {
            return;
        }
        if field == Field::Editor {
            self.autosave_editor();
        }
        cx.notify();
    }

    pub fn input_mut(&mut self, field: &Field) -> &mut InputBuf {
        self.inputs.entry(field.clone()).or_default()
    }

    fn submit_field(&mut self, field: &Field, window: &mut Window, cx: &mut Context<Self>) {
        match field {
            Field::GateRoot => self.confirm_root(cx),
            Field::NewProjectName | Field::NewProjectDesc => {
                self.create_project_from_modal(Some(window), cx)
            }
            Field::ModalInput => self.confirm_prompt(cx),
            Field::ConsoleInput => self.send_console_input(window, cx),
            Field::ConsoleInput2 => self.send_console_input2(window, cx),
            Field::DbQuery => {
                self.db_view.query = self.text(&Field::DbQuery);
                self.db_view.run_query_text();
            }
            Field::Search => self.open_first_search_result(cx),
            Field::ProjectName | Field::ProjectDesc
                if self.active == Tab::Project(0) => {
                    // no-op; el botón Guardar del proyecto hace el cambio
                }
            _ => {}
        }
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        self.wizard.error = None;
        if self.focus_field == Some(Field::ModalInput)
            || self.focus_field == Some(Field::Search)
            || self.focus_field == Some(Field::NewProjectName)
            || self.focus_field == Some(Field::NewProjectDesc)
        {
            self.focus_field = None;
        }
        cx.notify();
    }

    pub fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_field = None;
        match &modal {
            Modal::NewProject => {
                self.set_text(Field::NewProjectName, "");
                self.set_text(Field::NewProjectDesc, "");
                self.focus_field = Some(Field::NewProjectName);
            }
            Modal::Search => {
                self.set_text(Field::Search, "");
                self.focus_field = Some(Field::Search);
            }
            Modal::Prompt { .. } => {
                self.set_text(Field::ModalInput, "");
                self.focus_field = Some(Field::ModalInput);
            }
            _ => {}
        }
        self.modal = Some(modal);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Abre el diálogo nativo de GPUI para elegir una ruta y entrega el
    /// resultado en el hilo de la interfaz. El diálogo corre en su propio hilo
    /// con COM STA, así que no bloquea ni reentra el bucle de eventos.
    pub fn pick_path(
        &mut self,
        options: PathPromptOptions,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut CubeDeck, PathBuf, &mut Context<CubeDeck>) + 'static,
    ) {
        let receiver = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => None,
                Ok(Err(e)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.state
                            .toast_err(format!("No se pudo abrir el diálogo: {e}"));
                        cx.notify();
                    });
                    None
                }
                Err(_) => None,
            };
            if let Some(path) = picked {
                let _ = this.update(cx, |this, cx| {
                    on_pick(this, path, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn pick_folder(
        &mut self,
        prompt: &'static str,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut CubeDeck, PathBuf, &mut Context<CubeDeck>) + 'static,
    ) {
        self.pick_path(
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(SharedString::from(prompt)),
            },
            cx,
            on_pick,
        );
    }

    pub fn pick_file(
        &mut self,
        prompt: &'static str,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut CubeDeck, PathBuf, &mut Context<CubeDeck>) + 'static,
    ) {
        self.pick_path(
            PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(SharedString::from(prompt)),
            },
            cx,
            on_pick,
        );
    }

    // -----------------------------------------------------------------
    // Raíz
    // -----------------------------------------------------------------

    pub fn confirm_root(&mut self, cx: &mut Context<Self>) {
        let raw = self.text(&Field::GateRoot).trim().to_string();
        if raw.is_empty() {
            self.gate_error = Some("Escribe o elige una carpeta raíz.".into());
            cx.notify();
            return;
        }
        match self.state.open_root(PathBuf::from(&raw)) {
            Ok(()) => {
                self.gate_error = None;
                self.focus_field = None;
                self.state.toast_ok(format!("Carpeta raíz lista: {raw}"));
                self.sync_project_inputs();
                self.sync_settings_inputs();
                self.tabs = vec![Tab::Home];
                self.active = Tab::Home;
            }
            Err(e) => {
                self.gate_error = Some(e);
            }
        }
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Pestañas y contexto
    // -----------------------------------------------------------------

    pub fn open_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        match tab {
            Tab::Project(id) => {
                self.active_project = Some(id);
                if self.project_sub_for_changed(id) {
                    self.project_sub = ProjectSub::Instancias;
                }
                self.sync_project_inputs();
                self.focus_field = None;
            }
            Tab::Instance(id) => {
                self.active_instance = Some(id);
                self.files_rel = String::new();
                self.focus_field = Some(Field::ConsoleInput);
                if let Some(inst) = self.state.board.find_instance(id) {
                    if inst.project.is_some() {
                        self.active_project = inst.project;
                    }
                }
                self.sync_project_inputs();
                window.focus(&self.focus, cx);
            }
            Tab::Editor => {
                self.ensure_editor_loaded(cx);
                self.focus_field = Some(Field::Editor);
                window.focus(&self.focus, cx);
            }
            Tab::ProjectPlugins => {
                if self.active_project.is_none() {
                    self.active_project = self
                        .active_instance
                        .and_then(|id| self.state.board.find_instance(id))
                        .and_then(|i| i.project);
                }
                self.focus_field = None;
            }
            Tab::Logs => {
                self.focus_field = Some(Field::LogFilter);
                window.focus(&self.focus, cx);
            }
            Tab::Settings => {
                self.focus_field = None;
            }
            Tab::Home => {
                self.focus_field = None;
            }
        }
        if !self.tabs.contains(&tab) {
            self.tabs.push(tab);
        }
        self.active = tab;
        cx.notify();
    }

    fn project_sub_for_changed(&mut self, id: i64) -> bool {
        // El subtab se mantiene por proyecto abierto; al cambiar de proyecto se reinicia.
        if self.active == Tab::Project(id) {
            return false;
        }
        self.tabs.retain(|t| *t != Tab::Project(id) || *t == self.active);
        true
    }

    pub fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == 0 || index >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(index);
        if self.active == tab {
            let next = if index > 0 && index - 1 < self.tabs.len() {
                self.tabs[index - 1]
            } else {
                Tab::Home
            };
            self.active = next;
            if tab == Tab::Editor {
                self.focus_field = None;
            }
        }
        cx.notify();
    }

    pub fn activate_project(&mut self, id: i64, sub: ProjectSub, cx: &mut Context<Self>) {
        if self.active_project != Some(id) || self.active != Tab::Project(id) {
            self.project_sub = sub;
        }
        self.tabs.retain(|t| !matches!(t, Tab::Project(p) if *p != id));
        self.active_project = Some(id);
        self.sync_project_inputs();
        if !self.tabs.contains(&Tab::Project(id)) {
            self.tabs.push(Tab::Project(id));
        }
        self.active = Tab::Project(id);
        self.focus_field = None;
        let _ = cx;
    }

    pub fn open_project(&mut self, id: i64, sub: ProjectSub, cx: &mut Context<Self>) {
        self.activate_project(id, sub, cx);
        cx.notify();
    }

    pub fn activate_instance(&mut self, id: i64, sub: InstSub, cx: &mut Context<Self>) {
        self.inst_sub = sub;
        if let Some(inst) = self.state.board.find_instance(id) {
            if inst.project.is_some() {
                self.active_project = inst.project;
            }
        }
        self.active_instance = Some(id);
        self.files_rel = String::new();
        self.launch_for = None;
        if !self.tabs.contains(&Tab::Instance(id)) {
            self.tabs.push(Tab::Instance(id));
        }
        self.active = Tab::Instance(id);
        if sub == InstSub::Consola {
            self.console_split = self.state.prefs.console_default_split;
        }
        self.focus_field = if sub == InstSub::Consola {
            Some(Field::ConsoleInput)
        } else {
            None
        };
        self.sync_project_inputs();
        let _ = cx;
    }

    pub fn open_instance(&mut self, id: i64, sub: InstSub, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_instance(id, sub, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn activate_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        match tab {
            Tab::Project(id) => self.activate_project(id, ProjectSub::Instancias, cx),
            Tab::Instance(id) => self.activate_instance(id, InstSub::Resumen, cx),
            other => {
                if !self.tabs.contains(&other) {
                    self.tabs.push(other);
                }
                self.active = other;
                self.focus_field = None;
            }
        }
    }

    pub fn open_db_view(&mut self, instance_id: i64, path: PathBuf, cx: &mut Context<Self>) {
        self.db_view.load(instance_id, &path);
        self.focus_field = None;
        cx.notify();
    }

    pub fn close_db_view(&mut self, cx: &mut Context<Self>) {
        self.db_view.close();
        self.focus_field = None;
        cx.notify();
    }

    pub fn open_settings(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        self.settings_section = section;
        self.sync_settings_inputs();
        if !self.tabs.contains(&Tab::Settings) {
            self.tabs.push(Tab::Settings);
        }
        self.active = Tab::Settings;
        self.focus_field = None;
        cx.notify();
    }

    fn sync_project_inputs(&mut self) {
        if let Some(pid) = self.active_project {
            if let Some(project) = self.state.board.find_project(pid).cloned() {
                self.set_text(Field::ProjectName, project.name);
                self.set_text(Field::ProjectDesc, project.description);
            }
        }
    }

    // -----------------------------------------------------------------
    // Arranque de instancias
    // -----------------------------------------------------------------

    pub fn apply_start_outcome(&mut self, outcome: StartOutcome, window: &mut Window, cx: &mut Context<Self>) {
        match outcome {
            StartOutcome::Started(id) => {
                if self.state.board.settings.open_console_on_start {
                    self.open_instance(id, InstSub::Consola, window, cx);
                }
            }
            StartOutcome::Restarting(id) => {
                self.state.toast_ok(format!("Reiniciando {}…", self.instance_name(id)));
            }
            StartOutcome::NeedsConfirm { id, warnings } => {
                self.open_modal(Modal::ConfirmStart { instance_id: id, warnings }, window, cx);
            }
            StartOutcome::AlreadyBusy => {
                self.state.toast_ok("La instancia ya está en marcha.");
            }
            StartOutcome::Failed(msg) => {
                self.state.toast_err(msg);
            }
        }
        cx.notify();
    }

    pub fn start_instance(&mut self, id: i64, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.state.try_start(id, force);
        self.apply_start_outcome(outcome, window, cx);
    }

    pub fn restart_instance(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.state.restart_instance(id, false);
        self.apply_start_outcome(outcome, window, cx);
    }

    pub fn toggle_instance(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.board.find_instance(id).map(|i| i.state);
        if self.state.running.contains_key(&id) || matches!(state, Some(State::Starting)) {
            self.stop_instance(id, window, cx);
        } else {
            self.start_instance(id, false, window, cx);
        }
    }

    pub fn stop_instance(&mut self, id: i64, _window: &mut Window, cx: &mut Context<Self>) {
        if self.state.stop_instance(id, false) {
            self.state.toast_ok(format!("Deteniendo {}…", self.instance_name(id)));
        }
        cx.notify();
    }

    /// Recorre el historial de comandos enviados a una instancia con ↑ y ↓.
    fn recall_history(&mut self, field: &Field, up: bool) {
        let id = if *field == Field::ConsoleInput2 {
            self.split_instance
        } else if *field == Field::ConsoleInput {
            self.console_target()
        } else {
            return;
        };
        let Some(id) = id else {
            return;
        };
        let hist = self
            .state
            .console_history
            .get(&id)
            .cloned()
            .unwrap_or_default();
        if hist.is_empty() {
            return;
        }
        let is_split = *field == Field::ConsoleInput2;
        let idx = if is_split {
            self.split_history_idx
        } else {
            self.history_idx
        };
        let next = match (up, idx) {
            (true, None) => Some(hist.len().saturating_sub(1)),
            (true, Some(i)) => Some(i.saturating_sub(1)),
            (false, Some(i)) if i + 1 < hist.len() => Some(i + 1),
            (false, _) => None,
        };
        if is_split {
            self.split_history_idx = next;
        } else {
            self.history_idx = next;
        }
        let text = match next {
            Some(i) => hist.get(i).cloned().unwrap_or_default(),
            None => String::new(),
        };
        self.set_text(field.clone(), text);
    }

    pub fn send_console_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.console_target() else {
            return;
        };
        self.send_console_to(id, Field::ConsoleInput, window, cx);
    }

    pub fn send_console_input2(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.split_instance else {
            return;
        };
        self.send_console_to(id, Field::ConsoleInput2, window, cx);
    }

    fn send_console_to(&mut self, id: i64, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let command = self.text(&field);
        if command.trim().is_empty() {
            return;
        }
        match self.state.send_command(id, &command) {
            Ok(()) => {
                self.set_text(field.clone(), "");
                if field == Field::ConsoleInput2 {
                    self.split_history_idx = None;
                } else {
                    self.history_idx = None;
                }
            }
            Err(e) => self.state.toast_err(e),
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn console_target(&self) -> Option<i64> {
        match self.active {
            Tab::Instance(id) => Some(id),
            Tab::Editor => self.editor.instance_id.or(self.active_instance),
            Tab::Project(id) => self
                .state
                .board
                .instances_of(id)
                .first()
                .map(|i| i.id),
            _ => self.active_instance,
        }
    }

    pub fn instance_name(&self, id: i64) -> String {
        self.state
            .board
            .find_instance(id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("#{id}"))
    }

    pub fn project_name_of(&self, inst: &Instance) -> Option<String> {
        inst.project
            .and_then(|pid| self.state.board.find_project(pid))
            .map(|p| p.name.clone())
    }

    // -----------------------------------------------------------------
    // Ventana
    // -----------------------------------------------------------------

    /// Alterna entre maximizada y tamaño de ventana normal.
    ///
    /// `Window::zoom_window` en Windows sólo maximiza, así que al volver a
    /// pulsar se restaura con Win32 y se devuelve el tamaño previo.
    fn toggle_maximize(&mut self, window: &mut Window) {
        if window.is_fullscreen() {
            window.toggle_fullscreen();
            return;
        }
        if window.is_maximized() {
            restore_window(window);
            let (w, h) = self.restore_size.unwrap_or((1440.0, 900.0));
            window.resize(size(gpui::px(w), gpui::px(h)));
        } else {
            let bounds = window.bounds();
            self.restore_size = Some((
                bounds.size.width.as_f32(),
                bounds.size.height.as_f32(),
            ));
            window.zoom_window();
        }
    }

    // -----------------------------------------------------------------
    // Cierre de ventana
    // -----------------------------------------------------------------

    fn on_should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.allow_close {
            return true;
        }
        let live = self.state.live_count();
        if live == 0 {
            self.state.shutdown();
            return true;
        }
        self.modal = Some(Modal::ConfirmExit { live });
        self.focus_field = None;
        window.focus(&self.focus, cx);
        cx.notify();
        false
    }

    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.on_should_close(window, cx) {
            window.remove_window();
        }
    }

    pub fn confirm_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.board.settings.stop_all_on_close {
            // El apagado ordenado se hace en shutdown(); aquí solo se cierra.
            let _ = cx;
        }
        self.allow_close = true;
        self.state.shutdown();
        window.remove_window();
    }

    // -----------------------------------------------------------------
    // Cromo
    // -----------------------------------------------------------------

    pub fn crumb(&self) -> String {
        if !self.state.has_root() {
            return "primer arranque · carpeta raíz".to_string();
        }
        match self.active {
            Tab::Home => "inicio · servidores locales".to_string(),
            Tab::Project(id) => {
                let name = self
                    .state
                    .board
                    .find_project(id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "proyecto".into());
                format!("{name} · proyecto")
            }
            Tab::Instance(id) => {
                let inst = self.state.board.find_instance(id);
                match inst {
                    Some(i) => match self.project_name_of(i) {
                        Some(p) => format!("{p} / {}", i.name),
                        None => format!("instancia / {}", i.name),
                    },
                    None => "instancia".into(),
                }
            }
            Tab::Editor => {
                let fname = self
                    .editor
                    .path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "config.yml".into());
                match self.editor.instance_id {
                    Some(id) => format!("{} / {fname}", self.instance_name(id)),
                    None => fname,
                }
            }
            Tab::Logs => {
                if let Some(id) = self.log_instance {
                    format!("{} / logs", self.instance_name(id))
                } else {
                    "logs · sesión".to_string()
                }
            }
            Tab::ProjectPlugins => match self.active_project {
                Some(pid) => format!(
                    "{} / plugins",
                    self.state
                        .board
                        .find_project(pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "proyecto".into())
                ),
                None => "plugins · proyecto".to_string(),
            },
            Tab::Settings => format!(
                "inicio · ajustes {}",
                SETTINGS_SECTIONS
                    .iter()
                    .find(|(s, _, _)| *s == self.settings_section)
                    .map(|(_, _, title)| title.to_lowercase())
                    .unwrap_or_default()
            ),
        }
    }

    pub fn tab_label(&self, tab: &Tab) -> String {
        match tab {
            Tab::Home => "Inicio".to_string(),
            Tab::Project(id) => self
                .state
                .board
                .find_project(*id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "proyecto".into()),
            Tab::Instance(id) => self.instance_name(*id),
            Tab::Editor => "config.yml".to_string(),
            Tab::Logs => "logs".to_string(),
            Tab::ProjectPlugins => "plugins".to_string(),
            Tab::Settings => "ajustes".to_string(),
        }
    }

    fn tab_icon(tab: &Tab) -> &'static str {
        match tab {
            Tab::Home => "⌂",
            Tab::Project(_) => "▦",
            Tab::Instance(_) => "▤",
            Tab::Editor => "≡",
            Tab::Logs => "☰",
            Tab::ProjectPlugins => "⬡",
            Tab::Settings => "⚙",
        }
    }

    pub fn view_title_bar(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let crumb = self.crumb();
        let maximized = _window.is_maximized() || _window.is_fullscreen();
        let search = div()
            .id("search-box")
            .flex()
            .items_center()
            .gap_2()
            .w(px(186.))
            .h(px(24.))
            .px(px(8.))
            .rounded(px(4.))
            .bg(paper3())
            .border_1()
            .border_color(rule_soft())
            .text_color(mute())
            .font_family(MONO)
            .text_size(fs(9.))
            .cursor_pointer()
            .hover(|s| s.border_color(rule()))
            .child("⌕")
            .child(div().flex_1().child("Buscar"))
            .child(div().text_color(rule()).child("Ctrl+K"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_modal(Modal::Search, window, cx)
            }));

        let gear = div()
            .id("open-settings")
            .flex()
            .items_center()
            .justify_center()
            .w(px(22.))
            .h(px(22.))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|s| s.bg(paper()))
            .child(glyph("⚙", ink_soft(), 13.))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let section = this.settings_section;
                this.open_settings(section, cx);
                let _ = window;
            }));

        let window_buttons = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id("win-min")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(26.))
                    .h(px(24.))
                    .rounded(px(3.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper()))
                    .child(glyph("–", mute(), 12.))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, _| {
                        let _ = this;
                        window.minimize_window();
                    })),
            )
            .child(
                div()
                    .id("win-max")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(26.))
                    .h(px(24.))
                    .rounded(px(3.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper()))
                    .child(glyph(if maximized { "❐" } else { "□" }, mute(), 11.))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, _| {
                        this.toggle_maximize(window);
                    })),
            )
            .child(
                div()
                    .id("win-close")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(26.))
                    .h(px(24.))
                    .rounded(px(3.))
                    .cursor_pointer()
                    .hover(|s| s.bg(red()).text_color(paper3()))
                    .child(glyph("✕", mute(), 12.))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.request_close(window, cx)
                    })),
            );

        div()
            .flex()
            .items_center()
            .flex_none()
            .w_full()
            .h(px(TITLE_BAR_H))
            .bg(paper2())
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .id("title-drag-left")
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_full()
                    .pl(px(18.))
                    .pr(px(18.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(
                        div()
                            .flex_none()
                            .w(px(13.))
                            .h(px(13.))
                            .rounded(px(3.))
                            .bg(navy())
                            .child(div().w(px(5.)).h(px(5.)).bg(paper3()).rounded(px(1.)).ml(px(2.5)).mt(px(2.5))),
                    )
                    .child(
                        div()
                            .text_size(fs(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink())
                            .child("CubeDeck"),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(11.))
                            .text_color(rule())
                            .child("/"),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(10.5))
                            .text_color(mute())
                            .child(crumb),
                    ),
            )
            .child(
                div()
                    .id("title-drag-spacer")
                    .flex_1()
                    .h_full()
                    .min_w(px(8.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pr(px(12.))
                    .child(search)
                    .child(glyph("♢", mute(), 13.))
                    .child(gear)
                    .child(div().w(px(1.)).h(px(18.)).bg(rule()))
                    .child(window_buttons),
            )
    }

    pub fn view_tabs(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex()
            .items_center()
            .flex_none()
            .w_full()
            .h(px(TABS_H))
            .bg(paper2())
            .border_b_1()
            .border_color(rule_soft());
        let count = self.tabs.len();
        for i in 0..count {
            let tab = self.tabs[i];
            let active = tab == self.active;
            let label = self.tab_label(&tab);
            let icon = Self::tab_icon(&tab);
            let tab_el = div()
                .id(SharedString::from(format!("tab-{i}")))
                .flex()
                .items_center()
                .gap_2()
                .h_full()
                .px(px(14.))
                .when(active, |d| d.bg(paper()).border_t(px(2.)).border_color(navy()))
                .cursor_pointer()
                .hover(|s| s.bg(if active { paper() } else { hover_bg() }))
                .child(glyph(icon, if active { navy() } else { mute() }, 13.))
                .child(
                    div()
                        .text_size(fs(11.))
                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(if active { ink() } else { mute() })
                        .child(label),
                )
                .when(i > 0, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("tab-close-{i}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(16.))
                            .h(px(16.))
                            .rounded(px(3.))
                            .cursor_pointer()
                            .hover(|s| s.bg(paper2()))
                            .child(glyph("✕", rule(), 10.))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.close_tab(i, cx);
                            })),
                    )
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_tab(tab, window, cx);
                }));
            bar = bar.child(tab_el);
        }
        bar.child(
            div()
                .id("tab-add")
                .flex()
                .items_center()
                .justify_center()
                .w(px(30.))
                .h_full()
                .cursor_pointer()
                .hover(|s| s.bg(paper()))
                .child(glyph("＋", mute(), 13.))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_modal(Modal::Wizard, window, cx);
                    this.start_new_wizard();
                })),
        )
        .child(div().flex_1())
        .child(
            div()
                .pr(px(16.))
                .font_family(MONO)
                .text_size(fs(8.5))
                .text_color(rule())
                .child("Ctrl+1 … Ctrl+9"),
        )
    }

    pub fn view_status_bar(&self) -> Div {
        let (left, right) = self.status_texts();
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_none()
            .w_full()
            .h(px(STATUS_H))
            .px(px(18.))
            .bg(paper2())
            .border_t_1()
            .border_color(rule_soft())
            .font_family(MONO)
            .text_size(fs(8.5))
            .child(div().text_color(navy()).child(left))
            .child(div().text_color(mute()).child(right))
    }

    fn status_texts(&self) -> (String, String) {
        if !self.state.has_root() {
            return (
                "SIN CARPETA RAÍZ · ELIGE UNA CARPETA PARA EMPEZAR".to_string(),
                format!("CUBEDECK v{APP_VERSION}"),
            );
        }
        let total = self.state.board.instances.len();
        let running = self.state.running.len();
        match self.active {
            Tab::Home => (
                format!("SERVIDORES LOCALES · {running} DE {total} INSTANCIAS EN MARCHA"),
                format!(
                    "{} JAVA DETECTADOS · CUBEDECK v{APP_VERSION}",
                    self.state.javas.len()
                ),
            ),
            Tab::Project(id) => {
                let ptotal = self.state.board.instances_of(id).len();
                let prun = self.state.board.running_in(id);
                (
                    format!("PROYECTO {} · {prun} / {ptotal} INSTANCIAS EN MARCHA", if prun > 0 { "EN MARCHA" } else { "DETENIDO" }),
                    format!("CUBEDECK v{APP_VERSION}"),
                )
            }
            Tab::Instance(id) => {
                let inst = self.state.board.find_instance(id);
                let state_label = inst.map(|i| i.state.label().to_uppercase()).unwrap_or_else(|| "DESCONOCIDA".into());
                let mem = inst.map(|i| i.memory_mb).unwrap_or(0);
                let uptime = self
                    .state
                    .running
                    .get(&id)
                    .map(|r| format!(" · {} s", r.started.elapsed().as_secs()))
                    .unwrap_or_default();
                let (left, right) = match self.inst_sub {
                    InstSub::Arranque => (
                        "ARRANQUE · JAVA, JAR Y VARIABLES".to_string(),
                        "LOS CAMBIOS PIDEN REINICIO".to_string(),
                    ),
                    InstSub::Red => {
                        let proxy = inst.and_then(|i| {
                            self.state.board.instances.iter().find(|o| {
                                o.id != i.id
                                    && (o.jar.to_ascii_lowercase().starts_with("velocity-")
                                        || o.name.to_ascii_lowercase().contains("velocity"))
                                    && (i.project.is_none() || o.project == i.project)
                            })
                        });
                        (
                            "RED LOCAL · SIN ABRIR EL ROUTER".to_string(),
                            match proxy {
                                Some(p) => format!("PROXY DEL PROYECTO EN :{}", p.port),
                                None => "SIN PROXY · CONEXIÓN DIRECTA".to_string(),
                            },
                        )
                    }
                    InstSub::Programaciones => {
                        let mut active = 0usize;
                        let mut paused = 0usize;
                        for s in self.state.schedules.iter().filter(|s| s.instance_id == id) {
                            if s.enabled {
                                active += 1;
                            } else {
                                paused += 1;
                            }
                        }
                        (
                            format!("TAREAS · {active} ACTIVAS · {paused} PAUSADAS"),
                            "CORREN AUNQUE LA APP ESTÉ CERRADA".to_string(),
                        )
                    }
                    InstSub::Backups => (
                        format!("BACKUPS · RETENCIÓN {} COPIAS", self.state.prefs.backup_retention),
                        "COPIA AUTOMÁTICA ANTES DE DESPLIEGUE".to_string(),
                    ),
                    InstSub::Plugins => {
                        let (active, total) = inst
                            .map(|i| {
                                let root = self.state.root.clone().unwrap_or_default();
                                let list = jars::list_jars(
                                    &jars::plugins_dir(&ops::resolve_dir(&root, &i.dir)),
                                    &self.state.board.settings.disable_suffix_plugin,
                                )
                                .unwrap_or_default();
                                let active = list.iter().filter(|j| j.active).count();
                                (active, list.len())
                            })
                            .unwrap_or((0, 0));
                        (
                            format!("PLUGINS · {active} ACTIVOS DE {total}"),
                            "HOT-RELOAD CON «reload confirm»".to_string(),
                        )
                    }
                    _ => (
                        format!("INSTANCIA {state_label}{uptime}"),
                        format!("RAM {mem} MB · UTF-8 · CUBEDECK v{APP_VERSION}"),
                    ),
                };
                (left, right)
            }
            Tab::Editor => {
                let fmt = self
                    .editor
                    .path
                    .as_ref()
                    .map(|p| cfg::extension(p).as_str().to_uppercase())
                    .unwrap_or_else(|| "YAML".into());
                let validation = match (&self.editor.path, self.inputs.get(&Field::Editor)) {
                    (Some(path), Some(buf)) => {
                        let parse = cfg::check_path(path, &buf.text);
                        match &parse {
                            Ok(keys) => {
                                let (errors, warns) = if self.state.prefs.editor_validate_live {
                                    let diags = editor::diagnostics(cfg::extension(path), &buf.text, Some(&parse));
                                    editor::diagnostic_counts(&diags)
                                } else {
                                    (0, 0)
                                };
                                if errors > 0 {
                                    format!("{errors} ERROR · {warns} AVISO")
                                } else if warns > 0 {
                                    format!("{keys} CLAVES · {warns} AVISO")
                                } else {
                                    format!("{keys} CLAVES · VÁLIDO")
                                }
                            }
                            Err(e) => format!("ERROR · {}", e.to_string().to_uppercase()),
                        }
                    }
                    _ => "SIN ARCHIVO".to_string(),
                };
                (format!("{fmt} · UTF-8 · LF · 2 ESPACIOS"), validation)
            }
            Tab::Logs => (
                format!("STREAMING · {running} INSTANCIAS ACTIVAS"),
                format!("BUFFER {} LÍNEAS · UTF-8", self.state.log.len()),
            ),
            Tab::ProjectPlugins => (
                "BIBLIOTECA DE PLUGINS DEL PROYECTO".to_string(),
                format!("CUBEDECK v{APP_VERSION}"),
            ),
            Tab::Settings => (
                format!(
                    "AJUSTES {} · v{APP_VERSION}",
                    SETTINGS_SECTIONS
                        .iter()
                        .find(|(s, _, _)| *s == self.settings_section)
                        .map(|(_, _, name)| name.to_uppercase())
                        .unwrap_or_default()
                ),
                "CARPETA RAÍZ OBLIGATORIA".to_string(),
            ),
        }
    }

    // -----------------------------------------------------------------
    // Puerta de carpeta raíz
    // -----------------------------------------------------------------

    pub fn view_gate(&mut self, cx: &mut Context<Self>) -> Div {
        let input = self.render_input(Field::GateRoot, "C:\\CubeDeck", 360., false, cx);
        let error = self.gate_error.clone();
        div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .items_center()
            .justify_center()
            .bg(paper())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w(px(620.))
                    .p(px(28.))
                    .bg(paper3())
                    .border_1()
                    .border_color(rule())
                    .rounded(px(8.))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(navy())
                            .child("PRIMER ARRANQUE · CARPETA RAÍZ"),
                    )
                    .child(title("Elige tu carpeta raíz", 28.))
                    .child(
                        div()
                            .text_size(fs(11.))
                            .text_color(mute())
                            .child(
                                "CubeDeck guarda aquí las instancias, los proyectos, los jars descargados, los backups y la base de datos SQLite. Podrás cambiarla más tarde en Ajustes › Almacenamiento.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(14.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(navy())
                            .bg(paper())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(label_section("CARPETA"))
                                    .child(chip("OBLIGATORIA")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().child(input))
                                    .child(btn_secondary(
                                        "gate-browse",
                                        "Examinar…",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            this.pick_folder("Elegir carpeta raíz", cx, |this, folder, _cx| {
                                                this.set_text(Field::GateRoot, folder.to_string_lossy().to_string());
                                                this.gate_error = None;
                                            });
                                        }),
                                    )),
                            ),
                    )
                    .when(error.is_some(), |d| {
                        d.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(4.))
                                .bg(err_bg())
                                .text_color(red())
                                .text_size(fs(10.))
                                .child(error.unwrap_or_default()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(4.))
                            .child(
                                div()
                                    .text_size(fs(9.5))
                                    .text_color(mute())
                                    .child("La elección se recuerda en %APPDATA%\\CubeDeck\\prefs.txt"),
                            )
                            .child(btn_primary(
                                "gate-confirm",
                                "Usar esta carpeta",
                                cx.listener(|this, _: &ClickEvent, _window, cx| this.confirm_root(cx)),
                            )),
                    ),
            )
    }

    // -----------------------------------------------------------------
    // Cuerpo y overlays
    // -----------------------------------------------------------------

    pub fn view_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.active {
            Tab::Home => self.view_home(window, cx).into_any_element(),
            Tab::Project(id) => self.view_project(id, window, cx).into_any_element(),
            Tab::Instance(id) => self.view_instance(id, window, cx).into_any_element(),
            Tab::Editor => self.view_editor(window, cx).into_any_element(),
            Tab::Logs => self.view_logs(window, cx).into_any_element(),
            Tab::ProjectPlugins => self.view_project_plugins(window, cx).into_any_element(),
            Tab::Settings => self.view_settings(window, cx).into_any_element(),
        }
    }

    fn overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if self.modal.is_some() {
            if let Some(content) = self.view_modal(window, cx) {
                out.push(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(overlay_bg())
                        .child(content)
                        .into_any_element(),
                );
            }
        }
        if let Some(toast) = &self.state.toast {
            let error = toast.error;
            let message = toast.message.clone();
            out.push(
                div()
                    .absolute()
                    .bottom(px(42.))
                    .right(px(22.))
                    .max_w(px(460.))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(5.))
                    .bg(toast_bg(error))
                    .text_color(console_ink())
                    .text_size(fs(10.))
                    .child(message)
                    .into_any_element(),
            );
        }
        out
    }
}

impl Render for CubeDeck {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.close_hook {
            self.close_hook = true;
            window.focus(&self.focus, cx);
            let entity = cx.entity().downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                entity
                    .update(cx, |this, cx| this.on_should_close(window, cx))
                    .unwrap_or(true)
            });
        }
        let inner = if !self.state.has_root() {
            self.view_gate(cx).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .child(self.view_tabs(window, cx))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .w_full()
                        .overflow_hidden()
                        .child(self.view_body(window, cx)),
                )
                .into_any_element()
        };
        let overlays = self.overlays(window, cx);
        div()
            .id("cubedeck-root")
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .size_full()
            .bg(paper())
            .text_color(ink())
            .font_family(SANS)
            .text_size(fs(11.))
            .overflow_hidden()
            .child(self.view_title_bar(window, cx))
            .child(inner)
            .child(self.view_status_bar())
            .children(overlays)
    }
}

/// Devuelve una ventana maximizada a su estado normal en Windows.
#[cfg(windows)]
fn restore_window(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                );
            }
        }
    }
}

#[cfg(not(windows))]
fn restore_window(_window: &Window) {}

pub fn default_root_suggestion() -> String {
    let base = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| "C:\\".to_string());
    format!("{base}\\CubeDeck")
}

pub fn run_app() {
    let application = gpui_platform::application();
    application.run(|cx: &mut App| {
        register_fonts(cx);
        let bounds = Bounds::centered(None, size(gpui::px(1440.), gpui::px(900.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(gpui::px(1280.), gpui::px(800.))),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("CubeDeck")),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        let result = cx.open_window(options, |_window, cx| cx.new(CubeDeck::new));
        result.detach_and_log_err(cx);
        cx.activate(true);
    });
}

pub fn register_fonts(cx: &mut App) {
    use std::borrow::Cow;
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/archivo.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/plex-sans.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/plex-mono.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/plex-mono-semibold.ttf").as_slice()),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn px_scales_with_the_global_ui_scale() {
        set_ui_scale(1.25);
        assert_eq!(px(100.), gpui::px(125.));
        assert_eq!(px(10.), gpui::px(12.5));
        assert_eq!(px(0.), gpui::px(0.));
        set_ui_scale(9.0);
        assert!((ui_scale() - crate::prefs::UI_SCALE_MAX).abs() < 0.001);
        set_ui_scale(1.0);
        assert_eq!(px(10.), gpui::px(10.));
    }
}

#[cfg(test)]
mod caret_tests {
    use super::*;

    #[test]
    fn caret_split_respects_char_boundaries() {
        assert_eq!(caret_split("hola", 0), ("".into(), "hola".into()));
        assert_eq!(caret_split("hola", 2), ("ho".into(), "la".into()));
        assert_eq!(caret_split("hola", 99), ("hola".into(), "".into()));
        let text = "niño";
        assert_eq!(caret_split(text, 3), ("ni".into(), "ño".into()));
        let (before, after) = caret_split(text, 4);
        assert_eq!(before, "niñ");
        assert_eq!(after, "o");
        assert_eq!(before.len() + after.len(), text.len());
    }
}
