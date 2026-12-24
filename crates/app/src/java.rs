//! Detección de Java instalado: `PATH`, `JAVA_HOME` y fabricantes en
//! `Program Files` (Temurin, GraalVM, Oracle y otros).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaInstall {
    pub path: String,
    pub major: u32,
    pub version: String,
    pub vendor: String,
    pub source: String,
}

impl JavaInstall {
    pub fn label(&self) -> String {
        format!("Java {} · {}", self.version, self.vendor)
    }
}

/// Extrae la versión mayor y completa de la salida de `java -version`.
pub fn parse_java_version(output: &str) -> Option<(u32, String)> {
    let start = output.find('"')? + 1;
    let rest = &output[start..];
    let end = rest.find('"')?;
    let full = rest[..end].trim().to_string();
    if full.is_empty() {
        return None;
    }
    let major = if let Some(after_one) = full.strip_prefix("1.") {
        after_one
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|s| s.parse::<u32>().ok())?
    } else {
        full.split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|s| s.parse::<u32>().ok())?
    };
    Some((major, full))
}

/// Deduce el fabricante a partir del banner de `java -version`.
pub fn vendor_from_output(output: &str) -> String {
    let lower = output.to_ascii_lowercase();
    let checks: [(&str, &str); 10] = [
        ("temurin", "Temurin"),
        ("adoptium", "Temurin"),
        ("graalvm", "GraalVM"),
        ("oracle", "Oracle"),
        ("java(tm)", "Oracle"),
        ("microsoft", "Microsoft"),
        ("zulu", "Azul Zulu"),
        ("corretto", "Amazon Corretto"),
        ("liberica", "BellSoft Liberica"),
        ("semeru", "IBM Semeru"),
    ];
    for (needle, label) in checks {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    "OpenJDK".to_string()
}

fn java_exe_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// Ejecuta `java -version` y devuelve la instalación detectada.
pub fn probe_java(path: &Path, source: &str) -> Option<JavaInstall> {
    let mut cmd = Command::new(path);
    cmd.arg("-version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let (major, version) = parse_java_version(&text)?;
    Some(JavaInstall {
        path: path.to_string_lossy().to_string(),
        major,
        version,
        vendor: vendor_from_output(&text),
        source: source.to_string(),
    })
}

/// Busca `bin/java(.exe)` hasta dos niveles dentro de una carpeta de fabricante.
pub fn scan_java_root(root: &Path, vendor_hint: Option<&str>) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let exe = java_exe_name();
    let mut direct = root.join("bin").join(exe);
    if direct.is_file() {
        out.push((direct.clone(), vendor_hint.unwrap_or("Program Files").to_string()));
    }
    let Ok(children) = std::fs::read_dir(root) else {
        return out;
    };
    for child in children.flatten() {
        let dir = child.path();
        if !dir.is_dir() {
            continue;
        }
        direct = dir.join("bin").join(exe);
        if direct.is_file() {
            out.push((direct, vendor_hint.unwrap_or("Program Files").to_string()));
        }
        let Ok(grandchildren) = std::fs::read_dir(&dir) else {
            continue;
        };
        for grand in grandchildren.flatten() {
            let gdir = grand.path();
            if !gdir.is_dir() {
                continue;
            }
            let candidate = gdir.join("bin").join(exe);
            if candidate.is_file() {
                out.push((candidate, vendor_hint.unwrap_or("Program Files").to_string()));
            }
        }
    }
    out
}

/// Candidatos a Java en el equipo, sin ejecutarlos todavía.
pub fn java_candidates() -> Vec<(PathBuf, String)> {
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    let exe = java_exe_name();

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                out.push((candidate, "PATH".to_string()));
            }
        }
    }
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        if !java_home.is_empty() {
            let candidate = PathBuf::from(java_home).join("bin").join(exe);
            if candidate.is_file() {
                out.push((candidate, "JAVA_HOME".to_string()));
            }
        }
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(base) = std::env::var(var) {
            if !base.is_empty() {
                roots.push(PathBuf::from(base));
            }
        }
    }
    let vendors: [(&str, &str); 9] = [
        ("Eclipse Adoptium", "Temurin"),
        ("Eclipse Foundation", "Temurin"),
        ("AdoptOpenJDK", "AdoptOpenJDK"),
        ("Java", "Oracle"),
        ("GraalVM", "GraalVM"),
        ("Microsoft", "Microsoft"),
        ("Zulu", "Azul Zulu"),
        ("BellSoft", "BellSoft"),
        ("Amazon Corretto", "Amazon Corretto"),
    ];
    for base in &roots {
        for (folder, label) in vendors {
            let root = base.join(folder);
            if root.is_dir() {
                out.extend(scan_java_root(&root, Some(label)));
            }
        }
        // OpenJDK genérico instalado directamente en Program Files.
        let generic = base.join("OpenJDK");
        if generic.is_dir() {
            out.extend(scan_java_root(&generic, Some("OpenJDK")));
        }
    }

    let mut seen = HashSet::new();
    out.retain(|(path, _)| {
        let key = path
            .canonicalize()
            .unwrap_or_else(|_| path.clone())
            .to_string_lossy()
            .to_ascii_lowercase();
        seen.insert(key)
    });
    out
}

/// Detecta y sondea todas las instalaciones de Java del equipo.
pub fn detect_javas() -> Vec<JavaInstall> {
    let mut found: Vec<JavaInstall> = Vec::new();
    let mut seen_paths = HashSet::new();
    for (path, source) in java_candidates() {
        if let Some(install) = probe_java(&path, &source) {
            let key = install.path.to_ascii_lowercase();
            if seen_paths.insert(key) {
                found.push(install);
            }
        }
    }
    found.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.vendor.cmp(&b.vendor)));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_temurin_21_banner() {
        let banner = "openjdk version \"21.0.4\" 2024-07-16 LTS\nOpenJDK Runtime Environment Temurin-21.0.4+7 (build 21.0.4+7-LTS)\nOpenJDK 64-Bit Server VM Temurin-21.0.4+7 (build 21.0.4+7-LTS, mixed mode, sharing)";
        assert_eq!(parse_java_version(banner), Some((21, "21.0.4".to_string())));
        assert_eq!(vendor_from_output(banner), "Temurin");
    }

    #[test]
    fn parses_oracle_8_and_graalvm_banners() {
        let oracle = "java version \"1.8.0_402\"\nJava(TM) SE Runtime Environment (build 1.8.0_402-b06)\nJava HotSpot(TM) 64-Bit Server VM (build 25.402-b06, mixed mode)";
        assert_eq!(parse_java_version(oracle), Some((8, "1.8.0_402".to_string())));
        assert_eq!(vendor_from_output(oracle), "Oracle");

        let graal = "openjdk version \"17.0.12\" 2024-07-16\nOpenJDK Runtime Environment GraalVM CE 17.0.12+7.1 (build 17.0.12+7.1)";
        assert_eq!(parse_java_version(graal), Some((17, "17.0.12".to_string())));
        assert_eq!(vendor_from_output(graal), "GraalVM");

        let ms = "openjdk version \"21.0.5\" 2024-10-15 LTS\nOpenJDK Runtime Environment Microsoft-10800292 (build 21.0.5+11-LTS)";
        assert_eq!(vendor_from_output(ms), "Microsoft");

        let unknown = "openjdk version \"25-ea\" 2025-09-16";
        assert_eq!(parse_java_version(unknown), Some((25, "25-ea".to_string())));
        assert_eq!(vendor_from_output(unknown), "OpenJDK");
        assert_eq!(parse_java_version("sin comillas"), None);
    }

    #[test]
    fn scans_vendor_directories_for_java_executables() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Eclipse Adoptium");
        let exe = root.join("jdk-21.0.4+7").join("bin").join(java_exe_name());
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        let nested = root
            .join("jdk-17")
            .join("nested")
            .join("bin")
            .join(java_exe_name());
        std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
        std::fs::write(&nested, b"").unwrap();
        let found = scan_java_root(&root, Some("Temurin"));
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|(p, label)| p == &exe && label == "Temurin"));
        assert!(scan_java_root(&dir.path().join("no-existe"), None).is_empty());
    }
}
