//! Persistencia SQLite de CubeDeck: ajustes, proyectos, instancias y eventos.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use model::{Instance, Project, Settings, State};
use rusqlite::{params, Connection, OptionalExtension};

pub const SCHEMA_VERSION: i64 = 1;

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Sqlite(e) => write!(f, "error de SQLite: {e}"),
            StoreError::Io(e) => write!(f, "error de archivo: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        StoreError::Sqlite(value)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(value: std::io::Error) -> Self {
        StoreError::Io(value)
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Evento de actividad mostrado en Inicio, Actividad y el log unificado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: i64,
    pub at: i64,
    pub instance_id: Option<i64>,
    pub kind: String,
    pub message: String,
}

/// Entrada de la biblioteca de plugins compartida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginRecord {
    pub hash: String,
    pub name: String,
    pub version: String,
    pub path: String,
    pub size: i64,
}

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS settings(
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    dir TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS instances(
    id INTEGER PRIMARY KEY,
    project_id INTEGER,
    name TEXT NOT NULL,
    dir TEXT NOT NULL,
    jar TEXT NOT NULL,
    java TEXT NOT NULL,
    memory_mb INTEGER NOT NULL,
    flags TEXT NOT NULL,
    port INTEGER NOT NULL,
    state TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS plugins_library(
    hash TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS events(
    id INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    instance_id INTEGER,
    kind TEXT NOT NULL,
    message TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_at ON events(at DESC, id DESC);
"#;

pub struct Store {
    conn: Connection,
    path: PathBuf,
}

impl Store {
    /// Abre (o crea) la base de datos y aplica las migraciones pendientes.
    pub fn open(path: impl AsRef<Path>) -> Result<Store> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(&path)?;
        migrate(&conn)?;
        Ok(Store { conn, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn close(self) -> Result<()> {
        self.conn.close().map_err(|(_, e)| StoreError::Sqlite(e))
    }

    /// Versión de esquema registrada en `settings`.
    pub fn schema_version(&self) -> Result<i64> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let pairs: [(&str, String); 12] = [
            ("default_java", settings.default_java.clone()),
            ("max_memory_mb", settings.max_memory_mb.to_string()),
            ("default_flags", settings.default_flags.clone()),
            ("default_kind", settings.default_kind.clone()),
            ("default_version", settings.default_version.clone()),
            ("default_memory_mb", settings.default_memory_mb.to_string()),
            ("accept_eula", settings.accept_eula.to_string()),
            (
                "open_console_on_start",
                settings.open_console_on_start.to_string(),
            ),
            ("stop_all_on_close", settings.stop_all_on_close.to_string()),
            (
                "disable_suffix_plugin",
                settings.disable_suffix_plugin.clone(),
            ),
            ("disable_suffix_mod", settings.disable_suffix_mod.clone()),
            ("share_jars", settings.share_jars.to_string()),
        ];
        for (key, value) in pairs {
            put_setting(&tx, key, &value)?;
        }
        match &settings.root {
            Some(root) if !root.is_empty() => put_setting(&tx, "root", root)?,
            _ => {
                tx.execute("DELETE FROM settings WHERE key = 'root'", [])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<Settings> {
        let mut settings = Settings::default();
        let mut stmt = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (key, value) = row?;
            match key.as_str() {
                "root" if !value.is_empty() => settings.root = Some(value),
                "default_java" => settings.default_java = value,
                "max_memory_mb" => settings.max_memory_mb = value.parse().unwrap_or(settings.max_memory_mb),
                "default_flags" => settings.default_flags = value,
                "default_kind" => settings.default_kind = value,
                "default_version" => settings.default_version = value,
                "default_memory_mb" => {
                    settings.default_memory_mb = value.parse().unwrap_or(settings.default_memory_mb)
                }
                "accept_eula" => settings.accept_eula = parse_bool(&value),
                "open_console_on_start" => settings.open_console_on_start = parse_bool(&value),
                "stop_all_on_close" => settings.stop_all_on_close = parse_bool(&value),
                "disable_suffix_plugin" if !value.is_empty() => {
                    settings.disable_suffix_plugin = value
                }
                "disable_suffix_mod" if !value.is_empty() => settings.disable_suffix_mod = value,
                "share_jars" => settings.share_jars = parse_bool(&value),
                _ => {}
            }
        }
        Ok(settings)
    }

    /// Inserta (id 0) o actualiza un proyecto y devuelve su id.
    pub fn save_project(&self, project: &Project) -> Result<i64> {
        if project.id == 0 {
            self.conn.execute(
                "INSERT INTO projects(name, dir, description) VALUES(?1, ?2, ?3)",
                params![project.name, project.dir, project.description],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "INSERT INTO projects(id, name, dir, description) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    dir = excluded.dir,
                    description = excluded.description",
                params![project.id, project.name, project.dir, project.description],
            )?;
            Ok(project.id)
        }
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, dir, description FROM projects ORDER BY name COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |row| {
            Ok(Project {
                id: row.get(0)?,
                name: row.get(1)?,
                dir: row.get(2)?,
                description: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn delete_project(&self, id: i64) -> Result<bool> {
        let changed = self.conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    /// Inserta (id 0) o actualiza una instancia y devuelve su id.
    pub fn save_instance(&self, instance: &Instance) -> Result<i64> {
        if instance.id == 0 {
            self.conn.execute(
                "INSERT INTO instances(project_id, name, dir, jar, java, memory_mb, flags, port, state)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    instance.project,
                    instance.name,
                    instance.dir,
                    instance.jar,
                    instance.java,
                    instance.memory_mb,
                    instance.flags,
                    instance.port,
                    instance.state.as_str(),
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "INSERT INTO instances(id, project_id, name, dir, jar, java, memory_mb, flags, port, state)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    name = excluded.name,
                    dir = excluded.dir,
                    jar = excluded.jar,
                    java = excluded.java,
                    memory_mb = excluded.memory_mb,
                    flags = excluded.flags,
                    port = excluded.port,
                    state = excluded.state",
                params![
                    instance.id,
                    instance.project,
                    instance.name,
                    instance.dir,
                    instance.jar,
                    instance.java,
                    instance.memory_mb,
                    instance.flags,
                    instance.port,
                    instance.state.as_str(),
                ],
            )?;
            Ok(instance.id)
        }
    }

    pub fn list_instances(&self) -> Result<Vec<Instance>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, name, dir, jar, java, memory_mb, flags, port, state
             FROM instances ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            let state: String = row.get(9)?;
            Ok(Instance {
                id: row.get(0)?,
                project: row.get(1)?,
                name: row.get(2)?,
                dir: row.get(3)?,
                jar: row.get(4)?,
                java: row.get(5)?,
                memory_mb: row.get::<_, i64>(6)?.max(0) as u32,
                flags: row.get(7)?,
                port: row.get::<_, i64>(8)?.clamp(0, u16::MAX as i64) as u16,
                state: State::parse(&state),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn delete_instance(&self, id: i64) -> Result<bool> {
        let changed = self.conn.execute("DELETE FROM instances WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    /// Registra un evento con la hora actual.
    pub fn log_event(&self, instance_id: Option<i64>, kind: &str, message: &str) -> Result<i64> {
        let at = now_unix();
        self.log_event_at(at, instance_id, kind, message)
    }

    /// Registra un evento con hora explícita (importaciones, pruebas).
    pub fn log_event_at(
        &self,
        at: i64,
        instance_id: Option<i64>,
        kind: &str,
        message: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO events(at, instance_id, kind, message) VALUES(?1, ?2, ?3, ?4)",
            params![at, instance_id, kind, message],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Eventos más recientes primero.
    pub fn list_events(&self, limit: usize) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, at, instance_id, kind, message FROM events
             ORDER BY at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(Event {
                id: row.get(0)?,
                at: row.get(1)?,
                instance_id: row.get(2)?,
                kind: row.get(3)?,
                message: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn upsert_plugin(&self, plugin: &PluginRecord) -> Result<()> {
        self.conn.execute(
            "INSERT INTO plugins_library(hash, name, version, path, size) VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(hash) DO UPDATE SET
                name = excluded.name,
                version = excluded.version,
                path = excluded.path,
                size = excluded.size",
            params![plugin.hash, plugin.name, plugin.version, plugin.path, plugin.size],
        )?;
        Ok(())
    }

    pub fn list_plugins(&self) -> Result<Vec<PluginRecord>> {
        let mut stmt = self
            .conn
            .prepare("SELECT hash, name, version, path, size FROM plugins_library ORDER BY name, version")?;
        let rows = stmt.query_map([], |row| {
            Ok(PluginRecord {
                hash: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                path: row.get(3)?,
                size: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

/// Aplica las migraciones de forma idempotente. Se puede invocar varias veces.
pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    conn.execute_batch(MIGRATION_V1)?;
    conn.execute(
        "INSERT INTO settings(key, value) VALUES('schema_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value
         WHERE CAST(settings.value AS INTEGER) < CAST(excluded.value AS INTEGER)",
        params![SCHEMA_VERSION.to_string()],
    )?;
    Ok(())
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn parse_bool(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::Project;

    fn temp_store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("cubedeck.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn settings_roundtrip_including_none_root() {
        let (_dir, store) = temp_store();
        let defaults = store.load_settings().unwrap();
        assert!(defaults.root.is_none());
        assert_eq!(defaults.default_kind, "paper");

        let mut settings = Settings::default();
        settings.root = Some("C:\\CubeDeck".into());
        settings.default_java = "C:\\Java\\bin\\java.exe".into();
        settings.max_memory_mb = 12288;
        settings.default_memory_mb = 3072;
        settings.default_flags = "-XX:+UseZGC".into();
        settings.default_kind = "fabric".into();
        settings.default_version = "1.21.4".into();
        settings.accept_eula = true;
        settings.open_console_on_start = false;
        settings.stop_all_on_close = false;
        settings.disable_suffix_plugin = "off".into();
        settings.disable_suffix_mod = "parked".into();
        settings.share_jars = false;
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().unwrap(), settings);

        settings.root = None;
        store.save_settings(&settings).unwrap();
        assert!(store.load_settings().unwrap().root.is_none());
    }

    #[test]
    fn projects_and_instances_roundtrip_and_update() {
        let (_dir, store) = temp_store();
        let mut project = Project::new("aurora-network", "projects/aurora");
        project.description = "Red de pruebas".into();
        let pid = store.save_project(&project).unwrap();
        assert!(pid > 0);
        project.id = pid;
        project.description = "Red de pruebas y producción".into();
        assert_eq!(store.save_project(&project).unwrap(), pid);
        assert_eq!(store.list_projects().unwrap(), vec![project.clone()]);

        let mut instance = Instance::new("paper-1", 25565);
        instance.project = Some(pid);
        instance.dir = "projects/aurora/paper-1".into();
        instance.jar = "paper-1.21.4-232.jar".into();
        instance.java = "java".into();
        instance.memory_mb = 4096;
        instance.flags = "-XX:+UseG1GC".into();
        instance.state = State::Crashed;
        let iid = store.save_instance(&instance).unwrap();
        instance.id = iid;
        instance.state = State::Running;
        store.save_instance(&instance).unwrap();

        let loaded = store.list_instances().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], instance);
        assert_eq!(loaded[0].state, State::Running);

        assert!(store.delete_instance(iid).unwrap());
        assert!(store.list_instances().unwrap().is_empty());
        assert!(!store.delete_instance(iid).unwrap());
        assert_eq!(store.list_projects().unwrap().len(), 1);
    }

    #[test]
    fn loose_instances_keep_null_project() {
        let (_dir, store) = temp_store();
        let mut instance = Instance::new("fabric-1", 25567);
        instance.state = State::Starting;
        let id = store.save_instance(&instance).unwrap();
        let loaded = store.list_instances().unwrap();
        assert_eq!(loaded[0].id, id);
        assert_eq!(loaded[0].project, None);
        assert_eq!(loaded[0].state, State::Starting);
    }

    #[test]
    fn events_are_listed_newest_first_and_limited() {
        let (_dir, store) = temp_store();
        store.log_event_at(100, None, "info", "creado").unwrap();
        store.log_event_at(300, Some(1), "error", "falló").unwrap();
        store.log_event_at(200, Some(1), "deploy", "desplegado").unwrap();
        let events = store.list_events(10).unwrap();
        let msgs: Vec<_> = events.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(msgs, vec!["falló", "desplegado", "creado"]);
        assert_eq!(events[0].instance_id, Some(1));
        let limited = store.list_events(2).unwrap();
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0].at, 300);
        assert_eq!(limited[1].at, 200);
        store.log_event(None, "info", "ahora").unwrap();
        assert_eq!(store.list_events(1).unwrap()[0].message, "ahora");
    }

    #[test]
    fn migrations_are_idempotent_and_do_not_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cubedeck.db");
        {
            let store = Store::open(&path).unwrap();
            assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
            let mut p = Project::new("demo", "demo");
            p.id = 7;
            store.save_project(&p).unwrap();
            let mut settings = Settings::default();
            settings.root = Some("C:\\CubeDeck".into());
            store.save_settings(&settings).unwrap();
            store.close().unwrap();
        }
        {
            let store = Store::open(&path).unwrap();
            migrate(&store.conn).unwrap();
            migrate(&store.conn).unwrap();
            assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
            assert_eq!(store.list_projects().unwrap().len(), 1);
            let version_rows: i64 = store
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM settings WHERE key = 'schema_version'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(version_rows, 1);
            assert_eq!(
                store.load_settings().unwrap().root.as_deref(),
                Some("C:\\CubeDeck")
            );
        }
    }

    #[test]
    fn plugin_library_roundtrips() {
        let (_dir, store) = temp_store();
        let record = PluginRecord {
            hash: "abc123".into(),
            name: "AuroraCore".into(),
            version: "1.4.2".into(),
            path: "cache/plugins/AuroraCore-1.4.2.jar".into(),
            size: 1024,
        };
        store.upsert_plugin(&record).unwrap();
        assert_eq!(store.list_plugins().unwrap(), vec![record]);
    }
}
