//! Estado de la aplicación: tablero, store, procesos vivos, log unificado,
//! programaciones y tareas en segundo plano.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use chrono::{Local, TimeZone};
use mc::Level;
use model::{Board, Instance, Project, State};
use proc::Process;
use schedule::{Schedule, ScheduleKind};
pub use store::Event;
use store::Store;

use crate::java::{detect_javas, JavaInstall};
use crate::ops::{self, Warning};
use crate::prefs::{load_prefs, save_prefs, Prefs};
use crate::schedule;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub at: i64,
    pub stamp: String,
    pub instance_id: Option<i64>,
    pub source: String,
    pub level: Level,
    pub message: String,
}

pub fn level_for_kind(kind: &str) -> Level {
    match kind {
        "error" | "crash" => Level::Error,
        "warn" => Level::Warn,
        _ => Level::Info,
    }
}

pub fn stamp_for(at: i64) -> String {
    Local
        .timestamp_opt(at, 0)
        .single()
        .map(|dt| dt.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "--:--:--".to_string())
}

pub fn now_stamp() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB).replace('.', ",")
    } else if b >= MB {
        format!("{:.1} MB", b / MB).replace('.', ",")
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub struct Running {
    pub process: Process,
    pub started: Instant,
    pub started_at: i64,
    pub ready: bool,
    pub stopping: bool,
    pub restart_on_exit: bool,
    pub cpu_history: VecDeque<f32>,
    pub memory_bytes: u64,
    pub cpu: f32,
    pub players: Vec<(String, i64)>,
}

pub enum BgResult {
    DownloadDone {
        instance_id: i64,
        result: Result<String, String>,
    },
    BackupDone {
        instance_id: i64,
        kind: String,
        result: Result<PathBuf, String>,
    },
    DeployDone {
        instance_id: i64,
        target: String,
        result: Result<PathBuf, String>,
    },
    UpdateCheck(Result<String, String>),
    DiskUsage {
        instance_id: i64,
        bytes: u64,
    },
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub error: bool,
    pub at: Instant,
}

#[derive(Clone, Debug)]
pub struct NewInstanceRequest {
    pub name: String,
    pub kind: String,
    pub version: String,
    pub build: Option<String>,
    pub memory_mb: u32,
    pub port: u16,
    pub project_id: Option<i64>,
    pub accept_eula: bool,
    pub own_jar: Option<PathBuf>,
    pub flags: Option<String>,
    pub java: Option<String>,
}

#[derive(Clone, Debug)]
pub enum StartOutcome {
    Started(i64),
    Restarting(i64),
    NeedsConfirm { id: i64, warnings: Vec<Warning> },
    AlreadyBusy,
    Failed(String),
}

pub struct AppState {
    pub prefs: Prefs,
    pub root: Option<PathBuf>,
    pub store: Option<Store>,
    pub board: Board,
    pub log: Vec<LogLine>,
    pub events: Vec<Event>,
    pub running: HashMap<i64, Running>,
    pub downloads: HashMap<i64, String>,
    pub schedules: Vec<Schedule>,
    pub next_schedule_id: u64,
    pub javas: Vec<JavaInstall>,
    pub disk_usage: HashMap<i64, u64>,
    pub console_history: HashMap<i64, Vec<String>>,
    disk_pending: HashSet<i64>,
    pub toast: Option<Toast>,
    pub update_status: Option<(bool, String)>,
    last_schedule_check: Instant,
    last_metrics: Instant,
    pub sys: sysinfo::System,
    prefs_enabled: bool,
    bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,
}

impl AppState {
    pub fn new() -> AppState {
        let prefs = load_prefs();
        let (bg_tx, bg_rx) = mpsc::channel();
        let mut state = AppState {
            prefs,
            root: None,
            store: None,
            board: Board::default(),
            log: Vec::new(),
            events: Vec::new(),
            running: HashMap::new(),
            downloads: HashMap::new(),
            schedules: Vec::new(),
            next_schedule_id: 1,
            javas: Vec::new(),
            disk_usage: HashMap::new(),
            console_history: HashMap::new(),
            disk_pending: HashSet::new(),
            toast: None,
            update_status: None,
            last_schedule_check: Instant::now(),
            last_metrics: Instant::now() - Duration::from_secs(5),
            sys: sysinfo::System::new(),
            prefs_enabled: true,
            bg_tx,
            bg_rx,
        };
        state.javas = detect_javas();
        if let Some(root) = state.prefs.root.clone() {
            let path = PathBuf::from(root);
            if let Err(e) = state.open_root(path) {
                state.toast_err(format!("No se pudo abrir la carpeta raíz: {e}"));
            }
        }
        state
    }

    /// Estado aislado para pruebas: no lee ni escribe `prefs.txt`.
    #[cfg(test)]
    pub fn isolated(root: PathBuf) -> Result<AppState, String> {
        let (bg_tx, bg_rx) = mpsc::channel();
        let mut state = AppState {
            prefs: Prefs::default(),
            root: None,
            store: None,
            board: Board::default(),
            log: Vec::new(),
            events: Vec::new(),
            running: HashMap::new(),
            downloads: HashMap::new(),
            schedules: Vec::new(),
            next_schedule_id: 1,
            javas: Vec::new(),
            disk_usage: HashMap::new(),
            console_history: HashMap::new(),
            disk_pending: HashSet::new(),
            toast: None,
            update_status: None,
            last_schedule_check: Instant::now(),
            last_metrics: Instant::now() - Duration::from_secs(5),
            sys: sysinfo::System::new(),
            prefs_enabled: false,
            bg_tx,
            bg_rx,
        };
        state.open_root(root)?;
        Ok(state)
    }

    // -----------------------------------------------------------------
    // Raíz, store y ajustes
    // -----------------------------------------------------------------

    pub fn has_root(&self) -> bool {
        self.root.is_some()
    }

    pub fn open_root(&mut self, root: PathBuf) -> Result<(), String> {
        if !self.running.is_empty() {
            return Err("Detén las instancias en marcha antes de cambiar la carpeta raíz.".into());
        }
        fs::create_dir_all(&root).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
        let store = Store::open(root.join("cubedeck.db")).map_err(|e| e.to_string())?;
        let mut settings = store.load_settings().map_err(|e| e.to_string())?;
        settings.root = Some(root.to_string_lossy().to_string());
        if settings.default_java.trim().is_empty() {
            settings.default_java = "java".into();
        }
        let projects = store.list_projects().map_err(|e| e.to_string())?;
        let mut instances = store.list_instances().map_err(|e| e.to_string())?;
        for inst in &mut instances {
            if matches!(inst.state, State::Starting | State::Running | State::Stopping) {
                inst.state = State::Stopped;
                let _ = store.save_instance(inst);
            }
        }
        store.save_settings(&settings).map_err(|e| e.to_string())?;
        let events = store.list_events(400).unwrap_or_default();
        self.store = Some(store);
        self.root = Some(root.clone());
        self.board = Board::new(settings.clone(), projects, instances);
        self.prefs.root = Some(root.to_string_lossy().to_string());
        self.prefs.java = Some(settings.default_java.clone());
        if self.prefs_enabled {
            let _ = save_prefs(&self.prefs);
        }
        self.downloads.clear();
        self.disk_usage.clear();
        self.disk_pending.clear();
        self.schedules = schedule::load_schedules(&root);
        self.next_schedule_id = self.schedules.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.rebuild_log_from_events(events);
        Ok(())
    }

    fn rebuild_log_from_events(&mut self, events: Vec<Event>) {
        self.log.clear();
        for event in events.iter().rev() {
            self.log.push(self.event_to_line(event));
        }
        self.events = events;
    }

    fn event_to_line(&self, event: &Event) -> LogLine {
        let source = event
            .instance_id
            .and_then(|id| self.board.find_instance(id))
            .map(|i| i.name.clone())
            .unwrap_or_else(|| "cubedeck".to_string());
        LogLine {
            at: event.at,
            stamp: stamp_for(event.at),
            instance_id: event.instance_id,
            source,
            level: level_for_kind(&event.kind),
            message: event.message.clone(),
        }
    }

    pub fn persist_settings(&mut self) {
        if let Some(store) = &self.store {
            let _ = store.save_settings(&self.board.settings);
        }
        self.prefs.root = self.root.as_ref().map(|p| p.to_string_lossy().to_string());
        self.prefs.java = Some(self.board.settings.default_java.clone());
        if self.prefs_enabled {
            let _ = save_prefs(&self.prefs);
        }
    }

    pub fn persist_prefs(&mut self) {
        if self.prefs_enabled {
            let _ = save_prefs(&self.prefs);
        }
    }

    pub fn set_toast(&mut self, message: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            message: message.into(),
            error,
            at: Instant::now(),
        });
    }

    pub fn toast_ok(&mut self, message: impl Into<String>) {
        self.set_toast(message, false);
    }

    pub fn toast_err(&mut self, message: impl Into<String>) {
        self.set_toast(message, true);
    }

    // -----------------------------------------------------------------
    // Eventos y log
    // -----------------------------------------------------------------

    pub fn log_event(&mut self, instance_id: Option<i64>, kind: &str, message: &str) {
        let event = Event {
            id: 0,
            at: Local::now().timestamp(),
            instance_id,
            kind: kind.to_string(),
            message: message.to_string(),
        };
        if let Some(store) = &self.store {
            let _ = store.log_event(instance_id, kind, message);
        }
        let line = self.event_to_line(&event);
        let _ = self.push_log(line);
        self.events.insert(0, event);
        if self.events.len() > 400 {
            self.events.truncate(400);
        }
    }

    fn push_log(&mut self, line: LogLine) -> bool {
        self.log.push(line);
        let cap = crate::prefs::clamp_console_buffer(self.prefs.console_buffer) as usize;
        if self.log.len() > cap {
            let drop = self.log.len() - cap + 500;
            let drop = drop.min(self.log.len());
            self.log.drain(0..drop);
        }
        true
    }

    pub fn clear_console(&mut self, instance_id: i64) {
        self.log.retain(|line| line.instance_id != Some(instance_id));
    }

    // -----------------------------------------------------------------
    // Crear proyectos e instancias
    // -----------------------------------------------------------------

    pub fn create_project(&mut self, name: &str, description: &str) -> Result<i64, String> {
        let root = self.root.clone().ok_or("sin carpeta raíz")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("El proyecto necesita un nombre.".into());
        }
        let projects_dir = root.join("projects");
        fs::create_dir_all(&projects_dir).map_err(|e| e.to_string())?;
        let slug = ops::unique_dir_name(&projects_dir, &ops::slugify(name));
        let dir = projects_dir.join(&slug);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut project = Project::new(name, ops::new_project_relative_dir(&slug));
        project.description = description.trim().to_string();
        let store = self.store.as_ref().ok_or("store no disponible")?;
        let id = store.save_project(&project).map_err(|e| e.to_string())?;
        project.id = id;
        self.board.projects.push(project);
        self.log_event(None, "info", &format!("Proyecto {name} creado"));
        Ok(id)
    }

    pub fn create_instance(&mut self, req: &NewInstanceRequest) -> Result<i64, String> {
        let root = self.root.clone().ok_or("sin carpeta raíz")?;
        let name = req.name.trim();
        if name.is_empty() {
            return Err("La instancia necesita un nombre.".into());
        }
        let project = match req.project_id {
            Some(pid) => self.board.find_project(pid).cloned(),
            None => None,
        };
        let parent = match &project {
            Some(p) => ops::project_dir(&root, p),
            None => root.join("instances"),
        };
        fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
        let slug = ops::unique_dir_name(&parent, &ops::slugify(name));
        let dir = parent.join(&slug);
        fs::create_dir_all(dir.join("plugins")).map_err(|e| e.to_string())?;
        ops::write_server_properties(&dir, req.port, name).map_err(|e| e.to_string())?;
        let config_path = dir.join("config.yml");
        if !config_path.exists() {
            let _ = fs::write(
                &config_path,
                format!(
                    "# config.yml de {name}\nsettings:\n  motd: \"{name}\"\n  port: {}\n  max-players: 20\n",
                    req.port
                ),
            );
        }
        let accept_eula = req.accept_eula || self.board.settings.accept_eula;
        ops::write_eula(&dir, accept_eula).map_err(|e| e.to_string())?;

        let mut jar_name = String::new();
        if let Some(own) = &req.own_jar {
            let file_name = own
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .ok_or("El jar elegido no tiene nombre de archivo.")?;
            fs::copy(own, dir.join(&file_name)).map_err(|e| format!("no se pudo copiar el jar: {e}"))?;
            jar_name = file_name;
        }

        let memory = req
            .memory_mb
            .clamp(256, self.board.settings.max_memory_mb.clamp(256, 131_072));
        let existing_names: Vec<String> = self.board.instances.iter().map(|i| i.name.clone()).collect();
        let instance = Instance {
            id: 0,
            project: req.project_id,
            name: ops::unique_name(&existing_names, name),
            jar: jar_name.clone(),
            java: req.java.clone().unwrap_or_default(),
            memory_mb: memory,
            flags: req.flags.clone().unwrap_or_else(|| self.board.settings.default_flags.clone()),
            port: req.port,
            state: State::Stopped,
            dir: ops::relative_dir(&root, &dir),
        };
        let store = self.store.as_ref().ok_or("store no disponible")?;
        let id = store.save_instance(&instance).map_err(|e| e.to_string())?;
        let mut stored = instance;
        stored.id = id;
        let name = stored.name.clone();
        self.board.instances.push(stored);
        if req.own_jar.is_some() {
            self.log_event(Some(id), "info", &format!("Instancia {name} creada · jar {jar_name} copiado"));
        } else {
            self.log_event(
                Some(id),
                "info",
                &format!("Instancia {name} creada · descargando {} {}", req.kind, req.version),
            );
            self.spawn_download(id, &req.kind, &req.version, req.build.clone());
        }
        Ok(id)
    }

    pub fn duplicate_instance(&mut self, id: i64) -> Result<i64, String> {
        let root = self.root.clone().ok_or("sin carpeta raíz")?;
        let source = self.board.find_instance(id).cloned().ok_or("instancia no encontrada")?;
        let src_dir = ops::resolve_dir(&root, &source.dir);
        let parent = src_dir.parent().ok_or("la instancia no tiene carpeta padre")?.to_path_buf();
        let names: Vec<String> = self.board.instances.iter().map(|i| i.name.clone()).collect();
        let new_name = ops::unique_name(&names, &format!("{} copia", source.name));
        let slug = ops::unique_dir_name(&parent, &ops::slugify(&new_name));
        let dest = ops::deploy_instance(&src_dir, &parent, &slug)?;
        let mut copy = source.clone();
        copy.id = 0;
        copy.name = new_name.clone();
        copy.dir = ops::relative_dir(&root, &dest);
        copy.port = self.board.next_free_port();
        copy.state = State::Stopped;
        let store = self.store.as_ref().ok_or("store no disponible")?;
        let new_id = store.save_instance(&copy).map_err(|e| e.to_string())?;
        copy.id = new_id;
        self.board.instances.push(copy);
        self.log_event(Some(new_id), "info", &format!("Instancia {new_name} duplicada desde {}", source.name));
        Ok(new_id)
    }

    pub fn import_instance(&mut self, folder: &Path) -> Result<i64, String> {
        let _root = self.root.clone().ok_or("sin carpeta raíz")?;
        if !folder.is_dir() {
            return Err("La carpeta elegida no existe.".into());
        }
        let folder_name = folder
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "importada".into());
        let names: Vec<String> = self.board.instances.iter().map(|i| i.name.clone()).collect();
        let name = ops::unique_name(&names, &folder_name);
        let jar = fs::read_dir(folder)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".jar"))
            .max_by_key(|n| if n == "server.jar" { 2 } else { 1 })
            .unwrap_or_default();
        let props = fs::read_to_string(folder.join("server.properties")).unwrap_or_default();
        let parsed = mc::Properties::parse(&props);
        let port = parsed
            .get("server-port")
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or_else(|| self.board.next_free_port());
        let instance = Instance {
            id: 0,
            project: None,
            name: name.clone(),
            jar,
            java: String::new(),
            memory_mb: self.board.settings.default_memory_mb,
            flags: self.board.settings.default_flags.clone(),
            port,
            state: State::Stopped,
            dir: folder.to_string_lossy().to_string(),
        };
        let store = self.store.as_ref().ok_or("store no disponible")?;
        let id = store.save_instance(&instance).map_err(|e| e.to_string())?;
        let mut stored = instance;
        stored.id = id;
        self.board.instances.push(stored);
        self.log_event(Some(id), "info", &format!("Instancia {name} importada desde {}", folder.display()));
        Ok(id)
    }

    // -----------------------------------------------------------------
    // Java
    // -----------------------------------------------------------------

    pub fn java_for(&self, inst: &Instance) -> String {
        if !inst.java.trim().is_empty() {
            return inst.java.clone();
        }
        let default = self.board.settings.default_java.trim();
        if default.is_empty() {
            "java".to_string()
        } else {
            default.to_string()
        }
    }

    pub fn java_major_for_path(&self, java: &str) -> Option<u32> {
        let lower = java.to_ascii_lowercase();
        if let Some(j) = self.javas.iter().find(|j| j.path.to_ascii_lowercase() == lower) {
            return Some(j.major);
        }
        if lower == "java" || lower == "java.exe" {
            if let Some(j) = self.javas.iter().find(|j| j.source == "PATH") {
                return Some(j.major);
            }
            return self.javas.iter().map(|j| j.major).max();
        }
        None
    }

    pub fn refresh_javas(&mut self) {
        self.javas = detect_javas();
        self.toast_ok(format!("{} instalaciones de Java detectadas", self.javas.len()));
    }

    pub fn startup_command(&self, inst: &Instance) -> String {
        let java = self.java_for(inst);
        let args = mc::launch_args(&inst.jar, inst.memory_mb, &inst.flags);
        let mut out = quote_if_needed(&java);
        for arg in args {
            out.push(' ');
            out.push_str(&quote_if_needed(&arg));
        }
        out
    }

    // -----------------------------------------------------------------
    // Arranque, parada y consola
    // -----------------------------------------------------------------

    fn set_state(&mut self, id: i64, state: State) {
        if let Some(inst) = self.board.instances.iter_mut().find(|i| i.id == id) {
            if inst.state != state {
                inst.state = state;
                if let Some(store) = &self.store {
                    let _ = store.save_instance(inst);
                }
            }
        }
    }

    pub fn try_start(&mut self, id: i64, force: bool) -> StartOutcome {
        if self.running.contains_key(&id) {
            return StartOutcome::AlreadyBusy;
        }
        let Some(inst) = self.board.find_instance(id).cloned() else {
            return StartOutcome::Failed("Instancia no encontrada.".into());
        };
        let Some(root) = self.root.clone() else {
            return StartOutcome::Failed("Sin carpeta raíz.".into());
        };
        if !self.has_root() || self.store.is_none() {
            return StartOutcome::Failed("Sin carpeta raíz.".into());
        }
        // Un estado vivo en el store sin proceso asociado es basura de una sesión anterior.
        if matches!(inst.state, State::Starting | State::Running | State::Stopping) {
            self.set_state(id, State::Stopped);
        }
        let java = self.java_for(&inst);
        let major = self.java_major_for_path(&java);
        let warnings = ops::preflight(&inst, &self.board.instances, &root, major);
        if !warnings.is_empty() && !force {
            return StartOutcome::NeedsConfirm { id, warnings };
        }
        let dir = ops::resolve_dir(&root, &inst.dir);
        if let Err(e) = fs::create_dir_all(&dir) {
            return StartOutcome::Failed(format!("no se pudo crear la carpeta: {e}"));
        }
        let args = mc::launch_args(&inst.jar, inst.memory_mb.max(128), &inst.flags);
        let launch = proc::Launch {
            java: java.clone(),
            dir,
            args,
        };
        match proc::spawn(&launch) {
            Ok(process) => {
                self.running.insert(
                    id,
                    Running {
                        process,
                        started: Instant::now(),
                        started_at: Local::now().timestamp(),
                        ready: false,
                        stopping: false,
                        restart_on_exit: false,
                        cpu_history: VecDeque::new(),
                        memory_bytes: 0,
                        cpu: 0.0,
                        players: Vec::new(),
                    },
                );
                self.set_state(id, State::Starting);
                self.log_event(Some(id), "start", &format!("Iniciando {} · {}", inst.name, java));
                StartOutcome::Started(id)
            }
            Err(e) => {
                self.set_state(id, State::Stopped);
                self.log_event(Some(id), "error", &format!("No se pudo arrancar {}: {e}", inst.name));
                StartOutcome::Failed(format!("No se pudo arrancar el proceso Java: {e}"))
            }
        }
    }

    pub fn start_confirm(&mut self, id: i64) -> StartOutcome {
        self.try_start(id, true)
    }

    /// Pide detener una instancia; si `restart`, vuelve a arrancarla al salir.
    pub fn stop_instance(&mut self, id: i64, restart: bool) -> bool {
        let Some(inst) = self.board.find_instance(id).cloned() else {
            return false;
        };
        let mut running = self.running.contains_key(&id);
        if running {
            if let Some(run) = self.running.get_mut(&id) {
                run.stopping = true;
                run.restart_on_exit = restart;
                if run.process.send("stop").is_err() {
                    let _ = proc::kill_pid(run.process.pid());
                }
                running = true;
            }
            self.set_state(id, State::Stopping);
            self.log_event(Some(id), "info", &format!("Deteniendo {}…", inst.name));
        } else {
            if inst.state == State::Crashed || inst.state == State::Stopping {
                self.set_state(id, State::Stopped);
                self.log_event(Some(id), "stop", &format!("{} marcada como detenida", inst.name));
            }
            running = false;
        }
        running
    }

    pub fn restart_instance(&mut self, id: i64, force: bool) -> StartOutcome {
        if self.running.contains_key(&id) {
            self.stop_instance(id, true);
            StartOutcome::Restarting(id)
        } else {
            self.try_start(id, force)
        }
    }

    pub fn send_command(&mut self, id: i64, command: &str) -> Result<(), String> {
        let cmd = command.trim();
        if cmd.is_empty() {
            return Ok(());
        }
        let name = self
            .board
            .find_instance(id)
            .map(|i| i.name.clone())
            .ok_or("instancia no encontrada")?;
        let lower = cmd.to_ascii_lowercase();
        let Some(run) = self.running.get_mut(&id) else {
            return Err(format!("{name} no está en marcha"));
        };
        if lower == "stop" {
            run.stopping = true;
            run.restart_on_exit = false;
        }
        if let Err(e) = run.process.send(cmd) {
            return Err(format!("no se pudo enviar el comando: {e}"));
        }
        self.push_log(LogLine {
            at: Local::now().timestamp(),
            stamp: now_stamp(),
            instance_id: Some(id),
            source: name,
            level: Level::Info,
            message: format!("> {cmd}"),
        });
        if lower == "stop" {
            self.set_state(id, State::Stopping);
        }
        let history = self.console_history.entry(id).or_default();
        if history.last().map(String::as_str) != Some(cmd) {
            history.push(cmd.to_string());
            if history.len() > 100 {
                history.remove(0);
            }
        }
        Ok(())
    }

    /// Cierra todos los procesos vivos para salir de la aplicación.
    pub fn shutdown(&mut self) {
        let ids: Vec<i64> = self.running.keys().cloned().collect();
        for id in &ids {
            if let Some(run) = self.running.get_mut(id) {
                run.stopping = true;
                run.restart_on_exit = false;
                if run.process.send("stop").is_err() {
                    let _ = proc::kill_pid(run.process.pid());
                }
            }
        }
        let deadline = Instant::now() + Duration::from_millis(1800);
        loop {
            let mut all_done = true;
            for id in &ids {
                let exited = self
                    .running
                    .get_mut(id)
                    .map(|r| r.process.try_exit().is_some())
                    .unwrap_or(true);
                if !exited {
                    all_done = false;
                }
            }
            if all_done || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        for id in &ids {
            if let Some(run) = self.running.remove(id) {
                let _ = proc::kill_pid(run.process.pid());
            }
            self.set_state(*id, State::Stopped);
        }
        if let Some(store) = self.store.take() {
            let _ = store.close();
        }
    }

    pub fn live_count(&self) -> usize {
        self.board.instances.iter().filter(|i| ops::is_live(i)).count()
    }

    // -----------------------------------------------------------------
    // Backups, descargas, despliegue y actualizaciones
    // -----------------------------------------------------------------

    /// Busca y asigna el siguiente puerto libre a una instancia, y lo refleja
    /// en `server.properties` si el archivo existe.
    pub fn assign_free_port(&mut self, instance_id: i64) -> Result<u16, String> {
        let Some(inst) = self.board.find_instance(instance_id).cloned() else {
            return Err("Instancia no encontrada.".into());
        };
        let used: Vec<u16> = self
            .board
            .instances
            .iter()
            .filter(|i| i.id != instance_id)
            .map(|i| i.port)
            .collect();
        let mut chosen: Option<u16> = None;
        for p in 25565u32..=65535 {
            let port = p as u16;
            if !used.contains(&port) && !ops::port_in_use(port) {
                chosen = Some(port);
                break;
            }
        }
        let Some(port) = chosen else {
            return Err("No quedan puertos libres en el rango 25565–65535.".into());
        };
        if let Some(entry) = self.board.instances.iter_mut().find(|i| i.id == instance_id) {
            entry.port = port;
        }
        if let Some(store) = &self.store {
            if let Some(updated) = self.board.find_instance(instance_id) {
                let _ = store.save_instance(updated);
            }
        }
        if let Some(root) = &self.root {
            let path = ops::resolve_dir(root, &inst.dir).join("server.properties");
            if let Ok(text) = fs::read_to_string(&path) {
                let mut props = mc::Properties::parse(&text);
                props.set("server-port", &port.to_string());
                let _ = fs::write(&path, props.render());
            }
        }
        self.log_event(
            Some(instance_id),
            "info",
            &format!("Puerto de {} cambiado a {port}", inst.name),
        );
        Ok(port)
    }

    /// Pide el tamaño en disco de una instancia sin bloquear la interfaz.
    /// El resultado llega por `BgResult::DiskUsage` y se cachea en `disk_usage`.
    pub fn request_disk_usage(&mut self, instance_id: i64) {
        if self.disk_pending.contains(&instance_id) || self.disk_usage.contains_key(&instance_id) {
            return;
        }
        let (Some(root), Some(inst)) = (self.root.clone(), self.board.find_instance(instance_id).cloned()) else {
            return;
        };
        let dir = ops::resolve_dir(&root, &inst.dir);
        self.disk_pending.insert(instance_id);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let bytes = ops::dir_size(&dir);
            let _ = tx.send(BgResult::DiskUsage { instance_id, bytes });
        });
    }

    pub fn spawn_backup(&mut self, instance_id: i64, kind: &str) {
        let (Some(root), Some(inst)) = (self.root.clone(), self.board.find_instance(instance_id).cloned()) else {
            self.toast_err("No se encontró la instancia para el backup.");
            return;
        };
        let dir = ops::resolve_dir(&root, &inst.dir);
        let backup_dir = ops::instance_backup_dir(&root, &inst.name);
        let tx = self.bg_tx.clone();
        let kind = kind.to_string();
        let label_kind = kind.clone();
        std::thread::spawn(move || {
            let result = ops::create_backup(&dir, &backup_dir, &label_kind);
            let _ = tx.send(BgResult::BackupDone {
                instance_id,
                kind,
                result,
            });
        });
    }

    pub fn spawn_download(&mut self, instance_id: i64, provider: &str, version: &str, build: Option<String>) {
        let (Some(root), Some(inst)) = (self.root.clone(), self.board.find_instance(instance_id).cloned()) else {
            return;
        };
        let dir = ops::resolve_dir(&root, &inst.dir);
        let tx = self.bg_tx.clone();
        let provider = provider.to_string();
        let version = version.to_string();
        let label = match &build {
            Some(b) if !b.is_empty() => format!("{provider} {version} · build {b}"),
            _ => format!("{provider} {version}"),
        };
        self.downloads.insert(instance_id, label);
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let dl = jars::resolve_download(&provider, &version, build.as_deref())
                    .map_err(|e| e.to_string())?;
                let cached = jars::download_jar(&dl, &root).map_err(|e| e.to_string())?;
                let dest = dir.join(&dl.file_name);
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                fs::copy(&cached, &dest).map_err(|e| format!("no se pudo copiar el jar: {e}"))?;
                Ok(dl.file_name)
            })();
            let _ = tx.send(BgResult::DownloadDone { instance_id, result });
        });
    }

    pub fn spawn_deploy(&mut self, instance_id: i64, target: String) {
        let (Some(root), Some(inst)) = (self.root.clone(), self.board.find_instance(instance_id).cloned()) else {
            return;
        };
        let src = ops::resolve_dir(&root, &inst.dir);
        let tx = self.bg_tx.clone();
        let name = inst.name.clone();
        let target_clone = target.clone();
        std::thread::spawn(move || {
            let result = ops::deploy_instance(&src, Path::new(&target_clone), &name);
            let _ = tx.send(BgResult::DeployDone {
                instance_id,
                target: target_clone,
                result,
            });
        });
    }

    pub fn spawn_update_check(&mut self) {
        self.update_status = Some((false, "Comprobando versión…".into()));
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let agent = ureq::AgentBuilder::new()
                    .timeout_connect(Duration::from_secs(10))
                    .timeout(Duration::from_secs(20))
                    .user_agent(&format!("CubeDeck/{APP_VERSION}"))
                    .build();
                match agent
                    .get("https://api.github.com/repos/Jozeeh/cubedeck/releases/latest")
                    .call()
                {
                    Ok(resp) => {
                        let text = resp.into_string().map_err(|e| e.to_string())?;
                        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                        let tag = json
                            .get("tag_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim_start_matches('v')
                            .to_string();
                        if tag.is_empty() {
                            Ok(format!(
                                "Sin releases publicadas en GitHub · estás en v{APP_VERSION}"
                            ))
                        } else if tag != APP_VERSION {
                            Ok(format!("Hay una versión nueva: v{tag} · estás en v{APP_VERSION}"))
                        } else {
                            Ok(format!("Estás en la última versión (v{APP_VERSION})"))
                        }
                    }
                    Err(ureq::Error::Status(404, _)) => Ok(format!(
                        "Sin releases publicadas en GitHub · estás en v{APP_VERSION}"
                    )),
                    Err(e) => Err(format!("No se pudo comprobar la versión: {e}")),
                }
            })();
            let _ = tx.send(BgResult::UpdateCheck(result));
        });
    }

    // -----------------------------------------------------------------
    // Programaciones
    // -----------------------------------------------------------------

    pub fn save_schedules(&mut self) {
        if let Some(root) = &self.root {
            let _ = schedule::save_schedules(root, &self.schedules);
        }
    }

    pub fn add_schedule(&mut self, instance_id: i64, kind: ScheduleKind, hour: u8, minute: u8, days: Vec<u8>) -> u64 {
        let id = self.next_schedule_id;
        self.next_schedule_id += 1;
        let sched = Schedule::new(id, instance_id, kind, hour, minute, days);
        let label = sched.schedule_label();
        self.schedules.push(sched);
        self.save_schedules();
        let name = self.board.find_instance(instance_id).map(|i| i.name.clone()).unwrap_or_default();
        self.log_event(Some(instance_id), "info", &format!("Programación añadida a {name}: {} · {label}", kind.label()));
        id
    }

    pub fn remove_schedule(&mut self, id: u64) {
        self.schedules.retain(|s| s.id != id);
        self.save_schedules();
    }

    pub fn toggle_schedule(&mut self, id: u64) {
        if let Some(s) = self.schedules.iter_mut().find(|s| s.id == id) {
            s.enabled = !s.enabled;
        }
        self.save_schedules();
    }

    pub fn run_schedule_now(&mut self, id: u64) {
        let Some(sched) = self.schedules.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        let name = self
            .board
            .find_instance(sched.instance_id)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        match sched.kind {
            ScheduleKind::Backup => {
                self.log_event(Some(sched.instance_id), "backup", &format!("Backup manual programado para {name}"));
                self.spawn_backup(sched.instance_id, "auto");
            }
            ScheduleKind::Restart => {
                if self.running.contains_key(&sched.instance_id) {
                    self.log_event(Some(sched.instance_id), "info", &format!("Reinicio programado para {name}"));
                    self.stop_instance(sched.instance_id, true);
                } else {
                    self.toast_err(format!("{name} no está en marcha; no se puede reiniciar."));
                }
            }
        }
    }

    fn check_schedules(&mut self, now: chrono::DateTime<Local>) {
        let due: Vec<Schedule> = self
            .schedules
            .iter()
            .filter(|s| schedule::is_due(s, now))
            .cloned()
            .collect();
        for sched in due {
            if let Some(s) = self.schedules.iter_mut().find(|s| s.id == sched.id) {
                s.last_run = Some(now.timestamp());
            }
            let name = self
                .board
                .find_instance(sched.instance_id)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            match sched.kind {
                ScheduleKind::Backup => {
                    self.log_event(Some(sched.instance_id), "backup", &format!("Backup automático de {name}"));
                    self.spawn_backup(sched.instance_id, "auto");
                }
                ScheduleKind::Restart => {
                    let players = self
                        .running
                        .get(&sched.instance_id)
                        .map(|r| r.players.len())
                        .unwrap_or(0);
                    if players > 0 {
                        self.log_event(
                            Some(sched.instance_id),
                            "warn",
                            &format!("Reinicio de {name} pospuesto: hay {players} jugadores en pruebas"),
                        );
                    } else if self.running.contains_key(&sched.instance_id) {
                        self.log_event(Some(sched.instance_id), "info", &format!("Reinicio automático de {name}"));
                        self.stop_instance(sched.instance_id, true);
                    }
                }
            }
        }
        let had_due = !self.schedules.iter().all(|s| s.last_run.is_none());
        if had_due {
            self.save_schedules();
        }
    }

    // -----------------------------------------------------------------
    // Bucle de sondeo (UI)
    // -----------------------------------------------------------------

    fn handle_proc_line(&mut self, instance_id: i64, line: proc::Line) {
        let name = self
            .board
            .find_instance(instance_id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("#{instance_id}"));
        let at = Local::now().timestamp();
        let msg = line.text.clone();
        self.push_log(LogLine {
            at,
            stamp: now_stamp(),
            instance_id: Some(instance_id),
            source: name.clone(),
            level: line.level,
            message: msg.clone(),
        });
        let mut became_ready = false;
        let mut stopping_seen = false;
        if let Some(run) = self.running.get_mut(&instance_id) {
            if line.ready && !run.ready {
                run.ready = true;
                became_ready = true;
            }
            if msg.to_ascii_lowercase().contains("stopping the server") {
                run.stopping = true;
                stopping_seen = true;
            }
            if let Some(idx) = msg.find(" joined the game") {
                let player = clean_player(&msg[..idx]);
                if !player.is_empty() && !run.players.iter().any(|(n, _)| n == &player) {
                    run.players.push((player, at));
                }
            } else if let Some(idx) = msg.find(" left the game") {
                let player = clean_player(&msg[..idx]);
                run.players.retain(|(n, _)| n != &player);
            }
        }
        if became_ready {
            self.set_state(instance_id, State::Running);
            self.log_event(Some(instance_id), "ok", &format!("{name} está en marcha"));
        }
        if stopping_seen {
            let state = self.board.find_instance(instance_id).map(|i| i.state);
            if state == Some(State::Running) {
                self.set_state(instance_id, State::Stopping);
            }
        }
    }

    fn handle_exit(&mut self, instance_id: i64, status: std::process::ExitStatus) {
        let Some(run) = self.running.remove(&instance_id) else {
            return;
        };
        let Some(inst) = self.board.find_instance(instance_id).cloned() else {
            return;
        };
        let code = status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "señal".to_string());
        let was_stopping = run.stopping || inst.state == State::Stopping || inst.state == State::Stopped;
        if run.restart_on_exit {
            self.set_state(instance_id, State::Stopped);
            self.log_event(Some(instance_id), "info", &format!("Reiniciando {}…", inst.name));
            let _ = self.try_start(instance_id, true);
        } else if was_stopping {
            self.set_state(instance_id, State::Stopped);
            self.log_event(Some(instance_id), "stop", &format!("{} detenida", inst.name));
            if self.prefs.save_session_on_stop {
                if let Some(root) = self.root.clone() {
                    let dir = root.join("logs");
                    let _ = fs::create_dir_all(&dir);
                    let file = format!(
                        "session-{}-{}.log",
                        ops::slugify(&inst.name),
                        Local::now().format("%Y%m%d-%H%M%S")
                    );
                    let path = dir.join(&file);
                    let mut text = String::new();
                    for line in self.log.iter().filter(|l| l.instance_id == Some(instance_id)) {
                        text.push_str(&format!("{} {} {}\n", line.stamp, line.level.label(), line.message));
                    }
                    if fs::write(&path, text).is_ok() {
                        self.log_event(Some(instance_id), "info", &format!("Sesión guardada: {file}"));
                    }
                }
            }
        } else {
            self.set_state(instance_id, State::Crashed);
            let mut text = String::new();
            for line in self
                .log
                .iter()
                .filter(|l| l.instance_id == Some(instance_id))
                .rev()
                .take(200)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                text.push_str(&format!("{} {} {}\n", line.stamp, line.level.label(), line.message));
            }
            if let Some(root) = &self.root {
                let logs = ops::resolve_dir(root, &inst.dir).join("logs");
                let _ = fs::create_dir_all(&logs);
                let path = logs.join(format!(
                    "crash-{}.log",
                    Local::now().format("%Y%m%d-%H%M%S")
                ));
                let _ = fs::write(path, text);
            }
            self.log_event(
                Some(instance_id),
                "error",
                &format!("Caída inesperada: {} (código {})", inst.name, code),
            );
        }
    }

    /// Sondea procesos, tareas en segundo plano y métricas. Devuelve true si
    /// hay cambios que pintar.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        let now = Local::now();

        // 1. Líneas de consola y salida de procesos.
        let ids: Vec<i64> = self.running.keys().cloned().collect();
        for id in &ids {
            let mut lines = Vec::new();
            if let Some(run) = self.running.get(id) {
                while let Ok(line) = run.process.try_recv() {
                    lines.push(line);
                }
            }
            for line in lines {
                self.handle_proc_line(*id, line);
                changed = true;
            }
        }
        for id in &ids {
            let exit = self.running.get_mut(id).and_then(|r| r.process.try_exit());
            if let Some(status) = exit {
                self.handle_exit(*id, status);
                changed = true;
            }
        }

        // 2. Resultados de hilos en segundo plano.
        while let Ok(message) = self.bg_rx.try_recv() {
            changed = true;
            match message {
                BgResult::DownloadDone { instance_id, result } => {
                    self.downloads.remove(&instance_id);
                    let name = self
                        .board
                        .find_instance(instance_id)
                        .map(|i| i.name.clone())
                        .unwrap_or_default();
                    match result {
                        Ok(file_name) => {
                            if let Some(inst) = self.board.instances.iter_mut().find(|i| i.id == instance_id) {
                                inst.jar = file_name.clone();
                                if let Some(store) = &self.store {
                                    let _ = store.save_instance(inst);
                                }
                            }
                            self.log_event(Some(instance_id), "ok", &format!("{name} lista · jar {file_name} descargado"));
                            self.toast_ok(format!("{name} lista: {file_name}"));
                        }
                        Err(e) => {
                            self.log_event(Some(instance_id), "error", &format!("No se pudo descargar el jar de {name}: {e}"));
                            self.toast_err(format!("Descarga fallida: {e}"));
                        }
                    }
                }
                BgResult::BackupDone { instance_id, kind: _, result } => {
                    let name = self
                        .board
                        .find_instance(instance_id)
                        .map(|i| i.name.clone())
                        .unwrap_or_default();
                    match result {
                        Ok(path) => {
                            let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            self.log_event(Some(instance_id), "backup", &format!("Backup creado: {name} → {file}"));
                            if let Some(dir) = path.parent() {
                                let removed = ops::prune_auto_backups(dir, self.prefs.backup_retention as usize);
                                if removed > 0 {
                                    self.log_event(
                                        Some(instance_id),
                                        "info",
                                        &format!("Retención de backups: {removed} copia(s) automática(s) antigua(s) eliminada(s)"),
                                    );
                                }
                            }
                            self.toast_ok(format!("Backup creado: {file}"));
                        }
                        Err(e) => {
                            self.log_event(Some(instance_id), "error", &format!("Backup fallido en {name}: {e}"));
                            self.toast_err(format!("Backup fallido: {e}"));
                        }
                    }
                }
                BgResult::DeployDone { instance_id, target: _, result } => {
                    let name = self
                        .board
                        .find_instance(instance_id)
                        .map(|i| i.name.clone())
                        .unwrap_or_default();
                    match result {
                        Ok(dest) => {
                            self.log_event(Some(instance_id), "deploy", &format!("{name} desplegada en {}", dest.display()));
                            self.toast_ok(format!("{name} desplegada en {}", dest.display()));
                        }
                        Err(e) => {
                            self.log_event(Some(instance_id), "error", &format!("Despliegue fallido de {name}: {e}"));
                            self.toast_err(format!("Despliegue fallido: {e}"));
                        }
                    }
                }
                BgResult::UpdateCheck(result) => match result {
                    Ok(message) => self.update_status = Some((false, message)),
                    Err(e) => self.update_status = Some((true, e)),
                },
                BgResult::DiskUsage { instance_id, bytes } => {
                    self.disk_pending.remove(&instance_id);
                    self.disk_usage.insert(instance_id, bytes);
                }
            }
        }

        // 3. Métricas de procesos vivos.
        if self.last_metrics.elapsed() >= Duration::from_millis(500) {
            self.last_metrics = Instant::now();
            if !self.running.is_empty() {
                use sysinfo::{Pid, ProcessesToUpdate};
                let pids: Vec<Pid> = self
                    .running
                    .values()
                    .map(|r| Pid::from_u32(r.process.pid()))
                    .collect();
                self.sys.refresh_processes(ProcessesToUpdate::Some(&pids), true);
                for run in self.running.values_mut() {
                    if let Some(proc_) = self.sys.process(Pid::from_u32(run.process.pid())) {
                        run.cpu = proc_.cpu_usage();
                        run.memory_bytes = proc_.memory();
                        run.cpu_history.push_back(run.cpu);
                        while run.cpu_history.len() > 3600 {
                            run.cpu_history.pop_front();
                        }
                    }
                }
                changed = true;
            }
        }

        // 4. Programaciones (cada 5 s).
        if self.last_schedule_check.elapsed() >= Duration::from_secs(5) {
            self.last_schedule_check = Instant::now();
            self.check_schedules(now);
        }

        // 5. Aviso temporal.
        if let Some(toast) = &self.toast {
            if toast.at.elapsed() > Duration::from_secs(4) {
                self.toast = None;
                changed = true;
            }
        }
        changed
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

fn clean_player(raw: &str) -> String {
    raw.split_whitespace()
        .last()
        .unwrap_or("")
        .trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .to_string()
}

fn quote_if_needed(value: &str) -> String {
    if value.contains(' ') && !value.starts_with('"') {
        format!("\"{value}\"")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::isolated(dir.path().join("CubeDeck")).unwrap();
        (dir, state)
    }

    #[test]
    fn format_bytes_and_stamps() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5,0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3,0 GB");
        assert_eq!(level_for_kind("error"), Level::Error);
        assert_eq!(level_for_kind("warn"), Level::Warn);
        assert_eq!(level_for_kind("deploy"), Level::Info);
        assert_eq!(stamp_for(0).len(), 8);
    }

    #[test]
    fn project_and_instance_creation_persist_to_store() {
        let (dir, mut state) = test_state();
        let pid = state.create_project("Aurora Network", "Red de pruebas").unwrap();
        let project = state.board.find_project(pid).unwrap().clone();
        assert_eq!(project.name, "Aurora Network");
        assert_eq!(project.dir, "projects/aurora-network");
        assert!(state.root.as_ref().unwrap().join(&project.dir).is_dir());

        let req = NewInstanceRequest {
            name: "paper-1".into(),
            kind: "paper".into(),
            version: "1.21.4".into(),
            build: None,
            memory_mb: 4096,
            port: 25565,
            project_id: Some(pid),
            accept_eula: true,
            own_jar: None,
            flags: None,
            java: None,
        };
        let iid = state.create_instance(&req).unwrap();
        let inst = state.board.find_instance(iid).unwrap().clone();
        assert_eq!(inst.name, "paper-1");
        assert_eq!(inst.project, Some(pid));
        assert_eq!(inst.dir, "projects/aurora-network/paper-1");
        let inst_dir = state.root.as_ref().unwrap().join(&inst.dir);
        assert!(inst_dir.join("server.properties").is_file());
        assert!(ops::eula_accepted(&inst_dir));
        assert!(inst_dir.join("plugins").is_dir());
        assert!(state.downloads.contains_key(&iid));
        assert!(!inst.state.is_busy());

        // Reabrir simula otra sesión de la app: la fila sigue ahí.
        let root = state.root.clone().unwrap();
        state.open_root(root).unwrap();
        assert_eq!(state.board.projects.len(), 1);
        assert_eq!(state.board.instances.len(), 1);
        assert_eq!(state.board.instances[0].name, "paper-1");
        assert_eq!(state.board.instances[0].memory_mb, 4096);
        drop(dir);
    }

    #[test]
    fn instance_with_own_jar_copies_file_and_sets_jar_name() {
        let (dir, mut state) = test_state();
        let jar = dir.path().join("mi-servidor.jar");
        fs::write(&jar, b"jar-de-prueba").unwrap();
        let req = NewInstanceRequest {
            name: "local-1".into(),
            kind: "paper".into(),
            version: "1.21.4".into(),
            build: None,
            memory_mb: 1024,
            port: 25570,
            project_id: None,
            accept_eula: false,
            own_jar: Some(jar),
            flags: Some("-Xss1M".into()),
            java: Some("java".into()),
        };
        let iid = state.create_instance(&req).unwrap();
        let inst = state.board.find_instance(iid).unwrap().clone();
        assert_eq!(inst.jar, "mi-servidor.jar");
        assert!(inst.dir.starts_with("instances/"));
        assert!(state.downloads.is_empty());
        let inst_dir = state.root.as_ref().unwrap().join(&inst.dir);
        assert_eq!(fs::read(inst_dir.join("mi-servidor.jar")).unwrap(), b"jar-de-prueba");
        assert!(!ops::eula_accepted(&inst_dir));
        assert_eq!(state.startup_command(&inst), "java -Xms1024M -Xmx1024M -Xss1M -jar mi-servidor.jar nogui");
    }

    #[test]
    fn settings_persist_across_reopen() {
        let (_dir, mut state) = test_state();
        state.board.settings.default_memory_mb = 3072;
        state.board.settings.accept_eula = true;
        state.board.settings.disable_suffix_plugin = "off".into();
        state.persist_settings();
        let root = state.root.clone().unwrap();
        state.open_root(root).unwrap();
        assert_eq!(state.board.settings.default_memory_mb, 3072);
        assert!(state.board.settings.accept_eula);
        assert_eq!(state.board.settings.disable_suffix_plugin, "off");
    }

    #[test]
    fn schedules_are_added_executed_and_persisted() {
        let (_dir, mut state) = test_state();
        let pid = state.create_project("demo", "").unwrap();
        let _ = pid;
        let req = NewInstanceRequest {
            name: "srv".into(),
            kind: "paper".into(),
            version: "1.21.4".into(),
            build: None,
            memory_mb: 1024,
            port: 25565,
            project_id: None,
            accept_eula: true,
            own_jar: None,
            flags: None,
            java: None,
        };
        let iid = state.create_instance(&req).unwrap();
        let sid = state.add_schedule(iid, ScheduleKind::Restart, 4, 0, vec![]);
        assert_eq!(state.schedules.len(), 1);
        state.toggle_schedule(sid);
        assert!(!state.schedules[0].enabled);
        state.toggle_schedule(sid);
        assert!(state.schedules[0].enabled);
        let root = state.root.clone().unwrap();
        state.open_root(root).unwrap();
        assert_eq!(state.schedules.len(), 1);
        assert_eq!(state.schedules[0].instance_id, iid);
        assert_eq!(state.schedules[0].hour, 4);
        state.remove_schedule(sid);
        assert!(state.schedules.is_empty());
        assert_eq!(state.next_schedule_id, 2);
        let _ = state.add_schedule(iid, ScheduleKind::Backup, 3, 30, vec![0, 2]);
        assert_eq!(state.next_schedule_id, 3);
    }

    #[test]
    fn command_to_stopped_instance_fails_cleanly() {
        let (_dir, mut state) = test_state();
        let req = NewInstanceRequest {
            name: "srv".into(),
            kind: "paper".into(),
            version: "1.21.4".into(),
            build: None,
            memory_mb: 1024,
            port: 25565,
            project_id: None,
            accept_eula: true,
            own_jar: None,
            flags: None,
            java: None,
        };
        let iid = state.create_instance(&req).unwrap();
        let err = state.send_command(iid, "list").unwrap_err();
        assert!(err.contains("no está en marcha"));
        assert!(state.send_command(iid, "   ").is_ok());
        assert!(!state.stop_instance(iid, false));
    }

    #[test]
    fn starting_without_jar_asks_for_confirmation_and_lists_warnings() {
        let (_dir, mut state) = test_state();
        let req = NewInstanceRequest {
            name: "srv".into(),
            kind: "paper".into(),
            version: "1.21.4".into(),
            build: None,
            memory_mb: 1024,
            port: 25565,
            project_id: None,
            accept_eula: true,
            own_jar: None,
            flags: None,
            java: None,
        };
        let iid = state.create_instance(&req).unwrap();
        match state.try_start(iid, false) {
            StartOutcome::NeedsConfirm { warnings, .. } => {
                assert!(warnings.iter().any(|w| w.kind == ops::WarningKind::MissingJar));
            }
            other => panic!("se esperaba NeedsConfirm, llegó {other:?}"),
        }
        assert!(state.running.is_empty());
    }
}
