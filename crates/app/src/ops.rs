//! Operaciones de disco: carpetas de instancia, `server.properties`, EULA,
//! preflight, backups zip y despliegue.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::path::{Component, Path, PathBuf};

use chrono::Local;
use mc::Properties;
use model::{Instance, Project, State};
use walkdir::WalkDir;

// ---------------------------------------------------------------------------
// Slugs y rutas
// ---------------------------------------------------------------------------

/// Convierte un nombre en slug seguro para carpetas (`paper-1-survival`).
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in name.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "instancia".to_string()
    } else {
        trimmed
    }
}

/// Devuelve `base`, `base-2`, `base-3`… según lo que exista en `parent`.
pub fn unique_dir_name(parent: &Path, base: &str) -> String {
    if !parent.join(base).exists() {
        return base.to_string();
    }
    for n in 2..10_000u32 {
        let candidate = format!("{base}-{n}");
        if !parent.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base}-{}", Local::now().timestamp())
}

/// Devuelve `base`, `base 2`, `base 3`… evitando nombres repetidos.
pub fn unique_name(existing: &[String], base: &str) -> String {
    let exists = |candidate: &str| existing.iter().any(|n| n.eq_ignore_ascii_case(candidate));
    if !exists(base) {
        return base.to_string();
    }
    for n in 2..10_000u32 {
        let candidate = format!("{base} {n}");
        if !exists(&candidate) {
            return candidate;
        }
    }
    format!("{base} {}", Local::now().timestamp())
}

/// Resuelve una ruta guardada: absoluta tal cual, relativa a la raíz.
pub fn resolve_dir(root: &Path, dir: &str) -> PathBuf {
    let path = Path::new(dir);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

pub fn project_dir(root: &Path, project: &Project) -> PathBuf {
    resolve_dir(root, &project.dir)
}

/// Carpeta absoluta de una instancia nueva.
pub fn new_instance_dir(root: &Path, project: Option<&Project>, slug: &str) -> PathBuf {
    match project {
        Some(p) => project_dir(root, p).join(slug),
        None => root.join("instances").join(slug),
    }
}

/// Ruta relativa que se guarda en el store para una carpeta de instancia.
pub fn relative_dir(root: &Path, dir: &Path) -> String {
    dir.strip_prefix(root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| dir.to_string_lossy().to_string())
}

/// Ruta relativa que se guarda en el store para una carpeta de proyecto.
pub fn new_project_relative_dir(slug: &str) -> String {
    format!("projects/{slug}")
}

// ---------------------------------------------------------------------------
// server.properties y EULA
// ---------------------------------------------------------------------------

pub fn default_server_properties(port: u16, motd: &str) -> String {
    let mut props = Properties::parse("#Minecraft server properties\n");
    props.set("motd", motd);
    props.set("server-port", &port.to_string());
    props.set("max-players", "20");
    props.set("online-mode", "true");
    props.set("level-name", "world");
    props.set("gamemode", "survival");
    props.set("difficulty", "normal");
    props.set("allow-nether", "true");
    props.set("view-distance", "10");
    props.set("simulation-distance", "10");
    props.set("spawn-protection", "16");
    props.set("pvp", "true");
    props.set("enable-command-block", "false");
    props.set("white-list", "false");
    props.set("enforce-secure-profile", "true");
    props.set("enable-status", "true");
    props.render()
}

/// Escribe `server.properties` solo si todavía no existe.
pub fn write_server_properties(dir: &Path, port: u16, motd: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join("server.properties");
    if !path.exists() {
        fs::write(path, default_server_properties(port, motd))?;
    }
    Ok(())
}

/// Escribe `eula.txt` con el valor indicado.
pub fn write_eula(dir: &Path, accept: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = format!(
        "#By changing the setting below to TRUE you are indicating your agreement to our EULA (https://aka.ms/MinecraftEULA).\n#{} \neula={}\n",
        Local::now().format("%a %b %d %H:%M:%S %Z %Y"),
        if accept { "true" } else { "false" }
    );
    fs::write(dir.join("eula.txt"), text)
}

/// Comprueba si `eula.txt` existe y contiene `eula=true`.
pub fn eula_accepted(dir: &Path) -> bool {
    let Ok(text) = fs::read_to_string(dir.join("eula.txt")) else {
        return false;
    };
    let props = Properties::parse(&text);
    props
        .get("eula")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Puerto, tamaño y preflight
// ---------------------------------------------------------------------------

/// True si el puerto local está ocupado por otro proceso.
pub fn port_in_use(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_err()
}

/// Tamaño total en bytes de una carpeta (0 si no existe).
pub fn dir_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Extrae la versión de Minecraft del nombre del jar.
pub fn version_from_jar(jar: &str) -> Option<String> {
    let stem = Path::new(jar)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| jar.to_string());
    let stem = stem.strip_suffix(".jar").unwrap_or(&stem).to_string();
    stem.split('-')
        .find(|part| {
            part.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && part.contains('.')
        })
        .map(|s| s.to_string())
}

/// Versión mayor de Java que exige el jar (None si no se reconoce).
pub fn required_java(jar: &str) -> Option<u32> {
    let lower = jar.to_ascii_lowercase();
    if lower.starts_with("velocity-") {
        return Some(17);
    }
    let version = version_from_jar(jar)?;
    Some(mc::java_major_for(&version))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WarningKind {
    Eula,
    MissingJar,
    DuplicatePort,
    PortInUse,
    JavaIncompatible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    pub message: String,
}

/// Avisos que se muestran antes de arrancar una instancia.
pub fn preflight(
    instance: &Instance,
    all_instances: &[Instance],
    root: &Path,
    java_major: Option<u32>,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let dir = resolve_dir(root, &instance.dir);

    if !eula_accepted(&dir) {
        warnings.push(Warning {
            kind: WarningKind::Eula,
            message: format!(
                "EULA · {} no tiene eula.txt con eula=true. Acéptalo en Ajustes o al crear la instancia.",
                instance.name
            ),
        });
    }

    let jar = &instance.jar;
    if jar.is_empty() || !dir.join(jar).is_file() {
        warnings.push(Warning {
            kind: WarningKind::MissingJar,
            message: if jar.is_empty() || jar == "descargando" {
                format!("Jar ausente · {} todavía no tiene jar descargado.", instance.name)
            } else {
                format!("Jar ausente · no existe {} en la carpeta de {}.", jar, instance.name)
            },
        });
    }

    let sharing: Vec<&Instance> = all_instances
        .iter()
        .filter(|other| other.id != instance.id && other.port == instance.port)
        .collect();
    if !sharing.is_empty() {
        let names: Vec<&str> = sharing.iter().map(|o| o.name.as_str()).collect();
        warnings.push(Warning {
            kind: WarningKind::DuplicatePort,
            message: format!(
                "Puerto duplicado · {} comparte el puerto {} con {}.",
                instance.name,
                instance.port,
                names.join(", ")
            ),
        });
    }

    if port_in_use(instance.port) {
        warnings.push(Warning {
            kind: WarningKind::PortInUse,
            message: format!(
                "Puerto ocupado · el puerto {} ya está en uso en este equipo.",
                instance.port
            ),
        });
    }

    if let Some(major) = java_major {
        if let Some(required) = required_java(jar) {
            if major < required {
                warnings.push(Warning {
                    kind: WarningKind::JavaIncompatible,
                    message: format!(
                        "Java incompatible · {} usa Java {major}, pero {} necesita Java {required}.",
                        instance.name, jar
                    ),
                });
            }
        }
    }

    warnings
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreflightReport {
    pub warnings: Vec<Warning>,
    pub ok: bool,
}

// ---------------------------------------------------------------------------
// Backups
// ---------------------------------------------------------------------------

pub fn backups_root(root: &Path) -> PathBuf {
    root.join("backups")
}

pub fn instance_backup_dir(root: &Path, instance_name: &str) -> PathBuf {
    backups_root(root).join(instance_name)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupInfo {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: String,
    pub kind: String,
    pub modified_at: std::time::SystemTime,
}

/// Crea un zip con todo el contenido de la instancia.
pub fn create_backup(instance_dir: &Path, backup_dir: &Path, kind: &str) -> Result<PathBuf, String> {
    if !instance_dir.is_dir() {
        return Err(format!("la carpeta no existe: {}", instance_dir.display()));
    }
    fs::create_dir_all(backup_dir).map_err(|e| e.to_string())?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut file_name = format!("{stamp}-{kind}.zip");
    let mut n = 2;
    while backup_dir.join(&file_name).exists() {
        file_name = format!("{stamp}-{kind}-{n}.zip");
        n += 1;
    }
    let dest = backup_dir.join(&file_name);
    let file = File::create(&dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut entries = 0usize;
    for entry in WalkDir::new(instance_dir).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(instance_dir) else {
            continue;
        };
        let name = rel.to_string_lossy().replace('\\', "/");
        if name.is_empty() || name.starts_with("../") {
            continue;
        }
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        let mut source = File::open(entry.path()).map_err(|e| e.to_string())?;
        let mut buffer = Vec::new();
        source.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
        zip.write_all(&buffer).map_err(|e| e.to_string())?;
        entries += 1;
    }
    zip.finish().map_err(|e| e.to_string())?;
    if entries == 0 {
        // Un backup vacío sigue siendo válido, pero conviene saberlo.
        return Ok(dest);
    }
    Ok(dest)
}

/// Lista los backups de una carpeta, el más reciente primero.
pub fn list_backups(backup_dir: &Path) -> Vec<BackupInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e != "zip").unwrap_or(true) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let kind = if name.contains("-auto") {
            "auto".to_string()
        } else {
            "manual".to_string()
        };
        let modified_at = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        let modified = meta
            .modified()
            .ok()
            .map(|t| {
                let dt: chrono::DateTime<Local> = t.into();
                dt.format("%d/%m/%Y %H:%M").to_string()
            })
            .unwrap_or_default();
        out.push(BackupInfo {
            path,
            name,
            size: meta.len(),
            modified,
            kind,
            modified_at,
        });
    }
    out.sort_by(|a, b| {
        b.modified_at
            .cmp(&a.modified_at)
            .then_with(|| b.name.cmp(&a.name))
    });
    out
}

/// Restaura un backup sustituyendo el contenido actual de la carpeta.
///
/// Primero valida todas las rutas del zip; si algo no es seguro no toca nada.
pub fn restore_backup(zip_path: &Path, instance_dir: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("no se pudo abrir el zip: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("zip inválido: {e}"))?;
    let mut plan: Vec<(usize, PathBuf, bool)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!("el zip contiene una ruta insegura: {}", entry.name()));
        };
        if rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
            return Err(format!("el zip contiene una ruta insegura: {}", entry.name()));
        }
        plan.push((i, rel, entry.is_dir()));
    }

    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(instance_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    for (index, rel, is_dir) in plan {
        let target = instance_dir.join(&rel);
        if is_dir {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let mut out = File::create(&target).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_backup(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| e.to_string())
}

/// Borra los backups automáticos más antiguos dejando como máximo `keep_auto`.
/// Los backups manuales nunca se tocan. Devuelve cuántos se eliminaron.
pub fn prune_auto_backups(backup_dir: &Path, keep_auto: usize) -> usize {
    let mut autos: Vec<BackupInfo> = list_backups(backup_dir)
        .into_iter()
        .filter(|b| b.kind == "auto")
        .collect();
    if autos.len() <= keep_auto {
        return 0;
    }
    let mut removed = 0;
    for old in autos.split_off(keep_auto) {
        if fs::remove_file(&old.path).is_ok() {
            removed += 1;
        }
    }
    removed
}

// ---------------------------------------------------------------------------
// Despliegue
// ---------------------------------------------------------------------------

/// Copia una instancia a `dest_root/<instance_name>` sobrescribiendo archivos.
pub fn deploy_instance(instance_dir: &Path, dest_root: &Path, instance_name: &str) -> Result<PathBuf, String> {
    if !instance_dir.is_dir() {
        return Err(format!("la carpeta no existe: {}", instance_dir.display()));
    }
    let dest = dest_root.join(instance_name);
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    for entry in WalkDir::new(instance_dir).into_iter().filter_map(Result::ok) {
        let rel = entry
            .path()
            .strip_prefix(instance_dir)
            .map_err(|e| e.to_string())?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(dest)
}

/// Estado visible de una instancia para resúmenes.
pub fn is_live(instance: &Instance) -> bool {
    matches!(instance.state, State::Starting | State::Running | State::Stopping)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::Settings;

    fn inst(name: &str, port: u16, dir: &str) -> Instance {
        let mut i = Instance::new(name, port);
        i.id = 1;
        i.dir = dir.to_string();
        i.jar = "paper-1.21.4-232.jar".into();
        i
    }

    #[test]
    fn slugify_builds_safe_folder_names() {
        assert_eq!(slugify("paper-1-survival"), "paper-1-survival");
        assert_eq!(slugify("  Aurora Network  "), "aurora-network");
        assert_eq!(slugify("Paper 1.21.4 (test)"), "paper-1-21-4-test");
        assert_eq!(slugify("***"), "instancia");
        assert_eq!(slugify("Ñandú Español"), "and-espa-ol");
    }

    #[test]
    fn unique_names_avoid_collisions() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unique_dir_name(dir.path(), "paper-1"), "paper-1");
        fs::create_dir_all(dir.path().join("paper-1")).unwrap();
        assert_eq!(unique_dir_name(dir.path(), "paper-1"), "paper-1-2");
        fs::create_dir_all(dir.path().join("paper-1-2")).unwrap();
        assert_eq!(unique_dir_name(dir.path(), "paper-1"), "paper-1-3");

        let existing = vec!["paper-1".to_string(), "Paper-1 2".to_string()];
        assert_eq!(unique_name(&existing, "paper-1"), "paper-1 3");
        assert_eq!(unique_name(&existing, "paper-2"), "paper-2");
    }

    #[test]
    fn server_properties_and_eula_are_created_once() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("paper-1");
        write_server_properties(&target, 25566, "Aurora & Friends").unwrap();
        let text = fs::read_to_string(target.join("server.properties")).unwrap();
        let props = Properties::parse(&text);
        assert_eq!(props.get("server-port"), Some("25566"));
        assert_eq!(props.get("motd"), Some("Aurora & Friends"));
        assert_eq!(props.get("max-players"), Some("20"));
        // No se pisa una configuración existente.
        write_server_properties(&target, 30000, "otro").unwrap();
        let again = Properties::parse(&fs::read_to_string(target.join("server.properties")).unwrap());
        assert_eq!(again.get("server-port"), Some("25566"));

        assert!(!eula_accepted(&target));
        write_eula(&target, true).unwrap();
        assert!(eula_accepted(&target));
        write_eula(&target, false).unwrap();
        assert!(!eula_accepted(&target));
        assert!(!eula_accepted(&dir.path().join("no-existe")));
    }

    #[test]
    fn version_from_jar_and_required_java() {
        assert_eq!(version_from_jar("paper-1.21.4-232.jar").as_deref(), Some("1.21.4"));
        assert_eq!(version_from_jar("purpur-1.21.4-2416.jar").as_deref(), Some("1.21.4"));
        assert_eq!(version_from_jar("fabric-1.21.4-loader.0.20.1.jar").as_deref(), Some("1.21.4"));
        assert_eq!(version_from_jar("vanilla-1.21.4.jar").as_deref(), Some("1.21.4"));
        assert_eq!(version_from_jar("velocity-3.4.0-566.jar").as_deref(), Some("3.4.0"));
        assert_eq!(version_from_jar("server.jar"), None);
        assert_eq!(required_java("paper-1.21.4-232.jar"), Some(21));
        assert_eq!(required_java("paper-1.20.4-499.jar"), Some(17));
        assert_eq!(required_java("paper-1.17.1-411.jar"), Some(16));
        assert_eq!(required_java("paper-1.16.5-794.jar"), Some(8));
        assert_eq!(required_java("velocity-3.4.0-566.jar"), Some(17));
        assert_eq!(required_java("server.jar"), None);
    }

    #[test]
    fn port_in_use_detects_a_bound_listener() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(port_in_use(port));
        drop(listener);
        assert!(!port_in_use(port));
    }

    #[test]
    fn preflight_warns_about_eula_jar_port_and_java() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("instances").join("paper-1");
        fs::create_dir_all(&dir).unwrap();
        let mut a = inst("paper-1", 25565, "instances/paper-1");
        let mut b = inst("paper-2", 25565, "instances/paper-2");
        b.id = 2;
        b.state = State::Running;

        let warnings = preflight(&a, &[a.clone(), b.clone()], root.path(), Some(17));
        let kinds: Vec<WarningKind> = warnings.iter().map(|w| w.kind).collect();
        assert!(kinds.contains(&WarningKind::Eula));
        assert!(kinds.contains(&WarningKind::MissingJar));
        assert!(kinds.contains(&WarningKind::DuplicatePort));
        assert!(kinds.contains(&WarningKind::JavaIncompatible));

        // Ahora con EULA aceptado, jar presente, java 21 y sin duplicados.
        write_eula(&dir, true).unwrap();
        fs::write(dir.join("paper-1.21.4-232.jar"), b"jar").unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let free_port = listener.local_addr().unwrap().port();
        drop(listener);
        a.port = free_port;
        let warnings = preflight(&a, &[a.clone()], root.path(), Some(21));
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn backup_zip_roundtrip_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let instance = root.join("instances").join("paper-1");
        fs::create_dir_all(instance.join("plugins")).unwrap();
        fs::create_dir_all(instance.join("world")).unwrap();
        fs::write(instance.join("server.properties"), "server-port=25565\n").unwrap();
        fs::write(instance.join("plugins").join("AuroraCore.jar"), b"plugin").unwrap();
        fs::write(instance.join("world").join("level.dat"), b"mundo").unwrap();

        let backup_dir = instance_backup_dir(root, "paper-1");
        let zip = create_backup(&instance, &backup_dir, "manual").unwrap();
        assert!(zip.is_file());
        assert!(zip.file_name().unwrap().to_string_lossy().contains("-manual.zip"));
        let backups = list_backups(&backup_dir);
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].kind, "manual");
        assert!(backups[0].size > 0);

        // Un segundo backup en el mismo segundo no pisa al anterior.
        let second = create_backup(&instance, &backup_dir, "auto").unwrap();
        assert_ne!(second, zip);
        assert_eq!(list_backups(&backup_dir).len(), 2);
        assert_eq!(list_backups(&backup_dir)[0].kind, "auto");

        // Estropeamos la instancia y restauramos.
        fs::write(instance.join("server.properties"), "roto").unwrap();
        fs::write(instance.join("basura.txt"), b"x").unwrap();
        fs::remove_file(instance.join("plugins").join("AuroraCore.jar")).unwrap();
        restore_backup(&zip, &instance).unwrap();
        assert_eq!(
            fs::read_to_string(instance.join("server.properties")).unwrap(),
            "server-port=25565\n"
        );
        assert!(instance.join("plugins").join("AuroraCore.jar").is_file());
        assert!(instance.join("world").join("level.dat").is_file());
        assert!(!instance.join("basura.txt").exists());

        delete_backup(&zip).unwrap();
        assert_eq!(list_backups(&backup_dir).len(), 1);
    }

    #[test]
    fn prune_auto_backups_keeps_newest_and_manual() {
        let dir = tempfile::tempdir().unwrap();
        let inst = dir.path().join("inst");
        fs::create_dir_all(&inst).unwrap();
        fs::write(inst.join("a.txt"), b"x").unwrap();
        let bdir = dir.path().join("backups");
        let manual = create_backup(&inst, &bdir, "manual").unwrap();
        let _auto1 = create_backup(&inst, &bdir, "auto").unwrap();
        let _auto2 = create_backup(&inst, &bdir, "auto").unwrap();
        let _auto3 = create_backup(&inst, &bdir, "auto").unwrap();
        assert_eq!(prune_auto_backups(&bdir, 2), 1);
        let left = list_backups(&bdir);
        assert_eq!(left.iter().filter(|b| b.kind == "auto").count(), 2);
        assert_eq!(left.iter().filter(|b| b.kind == "manual").count(), 1);
        assert!(manual.exists());
        assert_eq!(prune_auto_backups(&bdir, 5), 0);
        assert_eq!(prune_auto_backups(&bdir, 1), 1);
    }

    #[test]
    fn restore_rejects_zip_slip_without_touching_files() {
        let dir = tempfile::tempdir().unwrap();
        let instance = dir.path().join("inst");
        fs::create_dir_all(&instance).unwrap();
        fs::write(instance.join("keep.txt"), b"importante").unwrap();
        let evil = dir.path().join("evil.zip");
        {
            let file = File::create(&evil).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("../fuera.txt", options).unwrap();
            zip.write_all(b"malo").unwrap();
            zip.finish().unwrap();
        }
        let err = restore_backup(&evil, &instance).unwrap_err();
        assert!(err.contains("insegura"), "{err}");
        assert!(instance.join("keep.txt").is_file());
        assert!(!dir.path().join("fuera.txt").exists());
    }

    #[test]
    fn deploy_copies_instance_tree() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("instances").join("paper-1");
        fs::create_dir_all(src.join("plugins")).unwrap();
        fs::write(src.join("server.jar"), b"jar").unwrap();
        fs::write(src.join("plugins").join("A.jar"), b"plugin").unwrap();
        let dest_root = dir.path().join("prod");
        let dest = deploy_instance(&src, &dest_root, "paper-1").unwrap();
        assert_eq!(dest, dest_root.join("paper-1"));
        assert_eq!(fs::read(dest.join("server.jar")).unwrap(), b"jar");
        assert_eq!(fs::read(dest.join("plugins").join("A.jar")).unwrap(), b"plugin");
        // Copiar otra vez sobrescribe.
        fs::write(src.join("server.jar"), b"jar2").unwrap();
        deploy_instance(&src, &dest_root, "paper-1").unwrap();
        assert_eq!(fs::read(dest.join("server.jar")).unwrap(), b"jar2");
    }

    #[test]
    fn dir_size_sums_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a").join("uno.bin"), vec![0u8; 100]).unwrap();
        fs::write(dir.path().join("dos.bin"), vec![0u8; 50]).unwrap();
        assert_eq!(dir_size(dir.path()), 150);
        assert_eq!(dir_size(&dir.path().join("nada")), 0);
        let _ = Settings::default();
    }
}
