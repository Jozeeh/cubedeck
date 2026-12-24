//! Visor SQLite de solo lectura usado por la vista Archivos.

use std::path::{Path, PathBuf};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

const DEFAULT_LIMIT: usize = 20;
const MAX_QUERY_ROWS: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct TableInfo {
    pub name: String,
    pub rows: i64,
    pub cols: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DbTab {
    #[default]
    Tables,
    Query,
    Structure,
}

impl DbTab {
    pub fn label(self) -> &'static str {
        match self {
            DbTab::Tables => "Tablas",
            DbTab::Query => "Consultas",
            DbTab::Structure => "Estructura",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DbView {
    pub instance_id: Option<i64>,
    pub path: Option<PathBuf>,
    pub tab: DbTab,
    pub tables: Vec<TableInfo>,
    pub selected: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: i64,
    pub offset: usize,
    pub limit: usize,
    pub structure: String,
    pub query: String,
    pub query_result: Option<QueryRows>,
    pub error: Option<String>,
    pub file_size: u64,
    pub wal: bool,
}

pub fn is_sqlite_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("db") | Some("sqlite") | Some("sqlite3")
    )
}

/// Etiqueta de tipo que se muestra en la tabla de Archivos.
pub fn file_type_label(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "carpeta".to_string();
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".db-wal") || lower.ends_with(".db-shm") || lower.ends_with("-wal") || lower.ends_with("-shm") {
        return "wal".to_string();
    }
    match Path::new(&lower).extension().and_then(|e| e.to_str()) {
        Some("db") | Some("sqlite") | Some("sqlite3") => "sqlite".to_string(),
        Some("yml") | Some("yaml") => "yaml".to_string(),
        Some("json") => "json".to_string(),
        Some("toml") => "toml".to_string(),
        Some("properties") => "properties".to_string(),
        Some("jar") => "jar".to_string(),
        Some("log") => "log".to_string(),
        Some("txt") => "txt".to_string(),
        Some("md") => "md".to_string(),
        Some(other) => other.to_string(),
        None => "archivo".to_string(),
    }
}

pub fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn open_ro(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| e.to_string())
}

fn format_value(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => "NULL".to_string(),
        ValueRef::Integer(n) => n.to_string(),
        ValueRef::Real(f) => {
            if f.fract() == 0.0 {
                format!("{f:.0}")
            } else {
                f.to_string()
            }
        }
        ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
        ValueRef::Blob(b) => format!("<{} bytes>", b.len()),
    }
}

pub fn list_tables(conn: &Connection) -> Result<Vec<TableInfo>, String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|e| e.to_string())?;
    let names: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    let mut out = Vec::new();
    for name in names {
        let rows: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM {}", quote_ident(&name)),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let cols: usize = conn
            .prepare(&format!("PRAGMA table_info({})", quote_ident(&name)))
            .ok()
            .and_then(|mut s| {
                s.query_map([], |r| r.get::<_, String>(1))
                    .ok()
                    .map(|it| it.filter_map(|x| x.ok()).count())
            })
            .unwrap_or(0);
        out.push(TableInfo { name, rows, cols });
    }
    Ok(out)
}

pub fn table_structure(conn: &Connection, table: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type IN ('table','view') AND name = ?1",
        [table],
        |r| r.get::<_, Option<String>>(0),
    )
    .map_err(|e| e.to_string())
    .map(|s| s.unwrap_or_default())
}

/// Columnas, filas y total de filas de una página de tabla.
pub type TablePage = (Vec<String>, Vec<Vec<String>>, i64);

pub fn load_table(
    conn: &Connection,
    table: &str,
    limit: usize,
    offset: usize,
) -> Result<TablePage, String> {
    let mut cols_stmt = conn
        .prepare(&format!("PRAGMA table_info({})", quote_ident(table)))
        .map_err(|e| e.to_string())?;
    let columns: Vec<String> = cols_stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    let total: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) FROM {}", quote_ident(table)),
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT * FROM {} LIMIT {} OFFSET {}",
            quote_ident(table),
            limit,
            offset
        ))
        .map_err(|e| e.to_string())?;
    let col_count = stmt.column_count();
    let rows: Vec<Vec<String>> = stmt
        .query_map([], |r| {
            let mut row = Vec::with_capacity(col_count);
            for i in 0..col_count {
                row.push(match r.get_ref(i) {
                    Ok(v) => format_value(v),
                    Err(_) => "NULL".to_string(),
                });
            }
            Ok(row)
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    Ok((columns, rows, total))
}

/// Compacta la base de datos con VACUUM (reescribe el archivo). Devuelve
/// (tamaño antes, tamaño después) en bytes.
pub fn vacuum_file(path: &Path) -> Result<(u64, u64), String> {
    let before = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_millis(200))
        .map_err(|e| e.to_string())?;
    conn.execute_batch("VACUUM").map_err(|e| e.to_string())?;
    drop(conn);
    let after = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok((before, after))
}

/// Cabeceras y filas devueltas por una consulta de solo lectura.
pub type QueryRows = (Vec<String>, Vec<Vec<String>>);

/// Ejecuta una consulta de solo lectura (SELECT, PRAGMA, WITH o EXPLAIN).
pub fn run_query(conn: &Connection, sql: &str) -> Result<QueryRows, String> {
    let trimmed = sql.trim().trim_end_matches(';');
    if trimmed.is_empty() {
        return Err("Escribe una consulta SELECT.".to_string());
    }
    let first = trimmed
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(first.as_str(), "select" | "pragma" | "with" | "explain") {
        return Err("Sólo se permiten consultas de lectura (SELECT, PRAGMA, WITH o EXPLAIN).".to_string());
    }
    let mut stmt = conn.prepare(trimmed).map_err(|e| e.to_string())?;
    let col_count = stmt.column_count();
    let columns: Vec<String> = stmt
        .column_names()
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            if n.is_empty() {
                format!("col_{}", i + 1)
            } else {
                n.to_string()
            }
        })
        .collect();
    let rows: Vec<Vec<String>> = stmt
        .query_map([], |r| {
            let mut row = Vec::with_capacity(col_count);
            for i in 0..col_count {
                row.push(match r.get_ref(i) {
                    Ok(v) => format_value(v),
                    Err(_) => "NULL".to_string(),
                });
            }
            Ok(row)
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .take(MAX_QUERY_ROWS)
        .collect();
    Ok((columns, rows))
}

impl DbView {
    /// Abre el archivo y carga la lista de tablas y la primera de ellas.
    pub fn load(&mut self, instance_id: i64, path: &Path) {
        self.instance_id = Some(instance_id);
        self.path = Some(path.to_path_buf());
        self.tab = DbTab::Tables;
        self.query_result = None;
        self.query.clear();
        self.offset = 0;
        self.limit = DEFAULT_LIMIT;
        self.error = None;
        self.file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let wal_name = format!(
            "{}-wal",
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        );
        self.wal = path.with_file_name(wal_name).exists();
        match open_ro(path).and_then(|conn| list_tables(&conn)) {
            Ok(tables) => {
                self.tables = tables;
                if let Some(first) = self.tables.first().map(|t| t.name.clone()) {
                    self.select_table(&first);
                } else {
                    self.selected = None;
                    self.columns.clear();
                    self.rows.clear();
                    self.total_rows = 0;
                    self.structure.clear();
                }
            }
            Err(e) => {
                self.tables.clear();
                self.selected = None;
                self.columns.clear();
                self.rows.clear();
                self.total_rows = 0;
                self.structure.clear();
                self.error = Some(format!("No se pudo abrir como SQLite: {e}"));
            }
        }
    }

    pub fn close(&mut self) {
        *self = DbView::default();
    }

    /// Selecciona una tabla y carga sus filas con la ventana actual.
    pub fn select_table(&mut self, name: &str) {
        self.selected = Some(name.to_string());
        self.offset = 0;
        self.reload_table();
    }

    pub fn refresh_tables(&mut self) {
        let Some(path) = self.path.clone() else { return };
        self.file_size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let wal_name = format!(
            "{}-wal",
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        );
        self.wal = path.with_file_name(wal_name).exists();
        match open_ro(&path).and_then(|conn| list_tables(&conn)) {
            Ok(tables) => {
                self.tables = tables;
                if self.selected.as_ref().map(|s| self.tables.iter().any(|t| &t.name == s)).unwrap_or(false) {
                    self.reload_table();
                } else if let Some(first) = self.tables.first().map(|t| t.name.clone()) {
                    self.select_table(&first);
                } else {
                    self.selected = None;
                    self.columns.clear();
                    self.rows.clear();
                    self.total_rows = 0;
                    self.structure.clear();
                }
                self.error = None;
            }
            Err(e) => self.error = Some(format!("No se pudo abrir como SQLite: {e}")),
        }
    }

    pub fn reload_table(&mut self) {
        let (Some(path), Some(table)) = (self.path.clone(), self.selected.clone()) else {
            return;
        };
        let limit = self.limit.max(1);
        match open_ro(&path) {
            Ok(conn) => {
                match load_table(&conn, &table, limit, self.offset) {
                    Ok((columns, rows, total)) => {
                        // Si al avanzar de página nos quedamos fuera de rango, volvemos al inicio.
                        if rows.is_empty() && self.offset > 0 && total > 0 {
                            self.offset = 0;
                            if let Ok((c, r, t)) = load_table(&conn, &table, limit, 0) {
                                self.columns = c;
                                self.rows = r;
                                self.total_rows = t;
                                self.structure = table_structure(&conn, &table).unwrap_or_default();
                                self.error = None;
                                return;
                            }
                        }
                        self.columns = columns;
                        self.rows = rows;
                        self.total_rows = total;
                        self.structure = table_structure(&conn, &table).unwrap_or_default();
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Ejecuta la consulta escrita en la pestaña Consultas.
    pub fn run_query_text(&mut self) {
        let Some(path) = self.path.clone() else { return };
        match open_ro(&path) {
            Ok(conn) => match run_query(&conn, &self.query) {
                Ok((cols, rows)) => {
                    self.query_result = Some((cols, rows));
                    self.error = None;
                }
                Err(e) => {
                    self.query_result = None;
                    self.error = Some(e);
                }
            },
            Err(e) => self.error = Some(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_db(path: &Path) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE players (id INTEGER PRIMARY KEY, name TEXT, coins INTEGER);
             CREATE TABLE rewards (id INTEGER PRIMARY KEY, tier TEXT, amount INTEGER);
             INSERT INTO players (name, coins) VALUES ('Alex', 120), ('Nyx', 40);
             INSERT INTO rewards (tier, amount) VALUES ('bronze', 120), ('silver', 240), ('gold', 480);",
        )
        .unwrap();
    }

    #[test]
    fn detects_sqlite_extensions_and_type_labels() {
        assert!(is_sqlite_file(Path::new("data.db")));
        assert!(is_sqlite_file(Path::new("plugins/A/data.SQLITE")));
        assert!(!is_sqlite_file(Path::new("config.yml")));
        assert_eq!(file_type_label("config.yml", false), "yaml");
        assert_eq!(file_type_label("data.db", false), "sqlite");
        assert_eq!(file_type_label("data.db-wal", false), "wal");
        assert_eq!(file_type_label("backups", true), "carpeta");
        assert_eq!(quote_ident("we\"ird"), "\"we\"\"ird\"");
    }

    #[test]
    fn lists_tables_and_paginates_rows() {
        let dir = std::env::temp_dir().join(format!("cubedeck_dbview_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.db");
        sample_db(&path);
        let conn = open_ro(&path).unwrap();
        let tables = list_tables(&conn).unwrap();
        let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["players", "rewards"]);
        assert_eq!(tables[1].rows, 3);
        assert_eq!(tables[1].cols, 3);
        let (cols, rows, total) = load_table(&conn, "rewards", 2, 1).unwrap();
        assert_eq!(cols, vec!["id", "tier", "amount"]);
        assert_eq!(total, 3);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec!["2", "silver", "240"]);
        assert!(table_structure(&conn, "rewards").unwrap().contains("CREATE TABLE rewards"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vacuum_reclaims_space_and_rejects_non_sqlite_files() {
        let dir = std::env::temp_dir().join(format!("cubedeck_dbview_vac_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vac.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch("CREATE TABLE blobs (data TEXT);").unwrap();
            let big = "x".repeat(4000);
            for _ in 0..200 {
                conn.execute("INSERT INTO blobs VALUES (?1)", [&big]).unwrap();
            }
            conn.execute_batch("DELETE FROM blobs;").unwrap();
        }
        let before = std::fs::metadata(&path).unwrap().len();
        let (b, a) = vacuum_file(&path).unwrap();
        assert_eq!(b, before);
        assert!(a < before, "vacuum should shrink the file: {a} vs {b}");
        let conn = open_ro(&path).unwrap();
        assert!(list_tables(&conn).unwrap().iter().any(|t| t.name == "blobs"));
        drop(conn);

        let bad = dir.join("not_a_db.txt");
        std::fs::write(&bad, b"esto no es sqlite").unwrap();
        assert!(vacuum_file(&bad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn view_loads_and_runs_read_only_queries() {
        let dir = std::env::temp_dir().join(format!("cubedeck_dbview_view_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.db");
        sample_db(&path);
        let mut view = DbView::default();
        view.load(7, &path);
        assert_eq!(view.instance_id, Some(7));
        assert_eq!(view.selected.as_deref(), Some("players"));
        assert_eq!(view.rows.len(), 2);
        assert_eq!(view.total_rows, 2);
        view.select_table("rewards");
        assert_eq!(view.total_rows, 3);
        assert_eq!(view.rows[0][1], "bronze");
        view.query = "SELECT tier, amount FROM rewards WHERE amount >= 240".into();
        view.run_query_text();
        let (cols, rows) = view.query_result.clone().unwrap();
        assert_eq!(cols, vec!["tier", "amount"]);
        assert_eq!(rows.len(), 2);
        view.query = "DELETE FROM rewards".into();
        view.run_query_text();
        assert!(view.error.as_deref().unwrap_or("").to_lowercase().contains("lectura"));
        assert!(view.query_result.is_none());
        view.limit = 2;
        view.select_table("rewards");
        assert_eq!(view.rows.len(), 2);
        view.offset = 2;
        view.reload_table();
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0][1], "gold");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
