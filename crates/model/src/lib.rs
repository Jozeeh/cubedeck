//! Dominio puro de CubeDeck: tipos y agregados sin efectos ni IO.

use std::fmt;

/// Ciclo de vida de una instancia.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl State {
    pub const ALL: [State; 5] = [
        State::Stopped,
        State::Starting,
        State::Running,
        State::Stopping,
        State::Crashed,
    ];

    /// Identificador estable para persistencia.
    pub fn as_str(self) -> &'static str {
        match self {
            State::Stopped => "stopped",
            State::Starting => "starting",
            State::Running => "running",
            State::Stopping => "stopping",
            State::Crashed => "crashed",
        }
    }

    /// Acepta tanto el identificador en inglés como la etiqueta visible.
    pub fn parse(raw: &str) -> State {
        match raw.trim().to_ascii_lowercase().as_str() {
            "starting" | "arrancando" => State::Starting,
            "running" | "en marcha" => State::Running,
            "stopping" | "deteniendo" => State::Stopping,
            "crashed" | "caída" | "caida" => State::Crashed,
            _ => State::Stopped,
        }
    }

    /// Etiqueta visible en la interfaz.
    pub fn label(self) -> &'static str {
        state_label(self)
    }

    /// Una instancia está ocupada mientras arranca, corre o se detiene.
    pub fn is_busy(self) -> bool {
        is_busy(self)
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub id: i64,
    pub project: Option<i64>,
    pub name: String,
    pub jar: String,
    pub java: String,
    pub memory_mb: u32,
    pub flags: String,
    pub port: u16,
    pub state: State,
    pub dir: String,
}

impl Instance {
    /// Instancia nueva con valores razonables antes de persistirla.
    pub fn new(name: impl Into<String>, port: u16) -> Instance {
        let name = name.into();
        Instance {
            id: 0,
            project: None,
            dir: String::new(),
            jar: String::new(),
            java: String::new(),
            memory_mb: 2048,
            flags: String::new(),
            port,
            state: State::Stopped,
            name,
        }
    }

    pub fn busy(&self) -> bool {
        is_busy(self.state)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub dir: String,
    pub description: String,
}

impl Project {
    pub fn new(name: impl Into<String>, dir: impl Into<String>) -> Project {
        Project {
            id: 0,
            name: name.into(),
            dir: dir.into(),
            description: String::new(),
        }
    }
}

/// Preferencias globales de CubeDeck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub root: Option<String>,
    pub default_java: String,
    pub max_memory_mb: u32,
    pub default_flags: String,
    pub default_kind: String,
    pub default_version: String,
    pub default_memory_mb: u32,
    pub accept_eula: bool,
    pub open_console_on_start: bool,
    pub stop_all_on_close: bool,
    pub disable_suffix_plugin: String,
    pub disable_suffix_mod: String,
    pub share_jars: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            root: None,
            default_java: "java".to_string(),
            max_memory_mb: 8192,
            default_flags: "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200"
                .to_string(),
            default_kind: "paper".to_string(),
            default_version: "1.21.4".to_string(),
            default_memory_mb: 2048,
            accept_eula: false,
            open_console_on_start: true,
            stop_all_on_close: true,
            disable_suffix_plugin: "null".to_string(),
            disable_suffix_mod: "disabled".to_string(),
            share_jars: true,
        }
    }
}

/// Estado completo en memoria de la aplicación.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub settings: Settings,
    pub projects: Vec<Project>,
    pub instances: Vec<Instance>,
}

impl Board {
    pub fn new(settings: Settings, projects: Vec<Project>, instances: Vec<Instance>) -> Board {
        Board {
            settings,
            projects,
            instances,
        }
    }

    pub fn running_count(&self) -> usize {
        self.instances.iter().filter(|i| i.state == State::Running).count()
    }

    pub fn running_in(&self, project_id: i64) -> usize {
        self.instances
            .iter()
            .filter(|i| i.project == Some(project_id) && i.state == State::Running)
            .count()
    }

    pub fn instances_of(&self, project_id: i64) -> Vec<&Instance> {
        self.instances
            .iter()
            .filter(|i| i.project == Some(project_id))
            .collect()
    }

    pub fn loose_instances(&self) -> Vec<&Instance> {
        self.instances.iter().filter(|i| i.project.is_none()).collect()
    }

    pub fn find_project(&self, id: i64) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == id)
    }

    pub fn find_instance(&self, id: i64) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    /// La carpeta raíz es obligatoria antes de tocar proyectos o instancias.
    pub fn root_required(&self) -> bool {
        root_required(&self.settings)
    }

    /// Siguiente puerto libre a partir de 25565.
    pub fn next_free_port(&self) -> u16 {
        let mut port: u16 = 25565;
        while self.instances.iter().any(|i| i.port == port) {
            port = port.saturating_add(1);
            if port == 0 {
                return 25565;
            }
        }
        port
    }
}

pub fn running_count(board: &Board) -> usize {
    board.running_count()
}

pub fn running_in(board: &Board, project_id: i64) -> usize {
    board.running_in(project_id)
}

pub fn instances_of(board: &Board, project_id: i64) -> Vec<&Instance> {
    board.instances_of(project_id)
}

pub fn loose_instances(board: &Board) -> Vec<&Instance> {
    board.loose_instances()
}

pub fn find_project(board: &Board, id: i64) -> Option<&Project> {
    board.find_project(id)
}

pub fn find_instance(board: &Board, id: i64) -> Option<&Instance> {
    board.find_instance(id)
}

pub fn root_required(settings: &Settings) -> bool {
    settings.root.is_none()
}

pub fn state_label(state: State) -> &'static str {
    match state {
        State::Stopped => "detenida",
        State::Starting => "arrancando",
        State::Running => "en marcha",
        State::Stopping => "deteniendo",
        State::Crashed => "caída",
    }
}

pub fn is_busy(state: State) -> bool {
    matches!(state, State::Starting | State::Running | State::Stopping)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_board() -> Board {
        let mut a = Instance::new("paper-1", 25565);
        a.id = 1;
        a.project = Some(10);
        a.state = State::Running;
        let mut b = Instance::new("velocity", 25566);
        b.id = 2;
        b.project = Some(10);
        b.state = State::Stopped;
        let mut c = Instance::new("fabric-1", 25567);
        c.id = 3;
        c.state = State::Crashed;
        let mut d = Instance::new("paper-2", 25568);
        d.id = 4;
        Board::new(
            Settings::default(),
            vec![
                Project {
                    id: 10,
                    name: "aurora".into(),
                    dir: "aurora".into(),
                    description: "red".into(),
                },
                Project {
                    id: 20,
                    name: "skyblock".into(),
                    dir: "skyblock".into(),
                    description: "islas".into(),
                },
            ],
            vec![a, b, c, d],
        )
    }

    #[test]
    fn counts_running_instances_globally_and_per_project() {
        let board = sample_board();
        assert_eq!(running_count(&board), 1);
        assert_eq!(running_in(&board, 10), 1);
        assert_eq!(running_in(&board, 20), 0);
    }

    #[test]
    fn groups_instances_by_project_and_loose() {
        let board = sample_board();
        assert_eq!(instances_of(&board, 10).len(), 2);
        assert_eq!(instances_of(&board, 20).len(), 0);
        let loose: Vec<_> = loose_instances(&board).iter().map(|i| i.id).collect();
        assert_eq!(loose, vec![3, 4]);
    }

    #[test]
    fn finds_projects_and_instances() {
        let board = sample_board();
        assert_eq!(find_project(&board, 20).map(|p| p.name.as_str()), Some("skyblock"));
        assert!(find_project(&board, 99).is_none());
        assert_eq!(find_instance(&board, 3).map(|i| i.name.as_str()), Some("fabric-1"));
        assert!(find_instance(&board, 99).is_none());
    }

    #[test]
    fn root_is_required_until_configured() {
        let mut settings = Settings::default();
        assert!(root_required(&settings));
        settings.root = Some("C:\\CubeDeck".into());
        assert!(!root_required(&settings));
        let board = Board::new(settings, vec![], vec![]);
        assert!(!board.root_required());
    }

    #[test]
    fn state_labels_and_busy_flags() {
        assert_eq!(state_label(State::Stopped), "detenida");
        assert_eq!(state_label(State::Starting), "arrancando");
        assert_eq!(state_label(State::Running), "en marcha");
        assert_eq!(state_label(State::Stopping), "deteniendo");
        assert_eq!(state_label(State::Crashed), "caída");
        assert!(!is_busy(State::Stopped));
        assert!(is_busy(State::Starting));
        assert!(is_busy(State::Running));
        assert!(is_busy(State::Stopping));
        assert!(!is_busy(State::Crashed));
    }

    #[test]
    fn state_roundtrips_through_text() {
        for state in State::ALL {
            assert_eq!(State::parse(state.as_str()), state);
            assert_eq!(State::parse(state.label()), state);
            assert_eq!(state.as_str(), state.to_string());
        }
        assert_eq!(State::parse("desconocido"), State::Stopped);
        assert!(State::Running.is_busy());
        assert_eq!(State::Crashed.label(), "caída");
    }

    #[test]
    fn next_free_port_skips_used_ports() {
        let mut board = Board::default();
        assert_eq!(board.next_free_port(), 25565);
        let mut a = Instance::new("a", 25565);
        a.id = 1;
        let mut b = Instance::new("b", 25566);
        b.id = 2;
        board.instances = vec![a, b];
        assert_eq!(board.next_free_port(), 25567);
        let board = sample_board();
        assert_eq!(board.next_free_port(), 25569);
    }
}
