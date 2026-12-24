//! Conocimiento de Minecraft: `server.properties`, Java por versión,
//! argumentos de arranque y clasificación de líneas de log.

use std::fmt;

/// Una línea de `server.properties` conservando comentarios y orden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropLine {
    Blank,
    Comment(String),
    Entry { key: String, value: String },
}

/// Documento `server.properties` editable sin perder su estructura.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    pub lines: Vec<PropLine>,
}

impl Properties {
    pub fn parse(text: &str) -> Properties {
        let mut lines = Vec::new();
        for raw in text.lines() {
            let line = raw.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if !line.is_empty() {
                    lines.push(PropLine::Blank);
                }
                continue;
            }
            if trimmed.starts_with('#') || trimmed.starts_with('!') {
                lines.push(PropLine::Comment(line.to_string()));
                continue;
            }
            match split_entry(line) {
                Some((key, value)) => lines.push(PropLine::Entry {
                    key: key.to_string(),
                    value: value.to_string(),
                }),
                None => lines.push(PropLine::Entry {
                    key: trimmed.to_string(),
                    value: String::new(),
                }),
            }
        }
        Properties { lines }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                PropLine::Blank => out.push('\n'),
                PropLine::Comment(text) => {
                    out.push_str(text);
                    out.push('\n');
                }
                PropLine::Entry { key, value } => {
                    out.push_str(key);
                    out.push('=');
                    out.push_str(value);
                    out.push('\n');
                }
            }
        }
        out
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find_map(|line| match line {
            PropLine::Entry { key: k, value } if k == key => Some(value.as_str()),
            _ => None,
        })
    }

    /// Cambia el valor de una clave existente o la añade al final.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        for line in &mut self.lines {
            if let PropLine::Entry { key: k, value: v } = line {
                if k == key {
                    *v = value.to_string();
                    return false;
                }
            }
        }
        self.lines.push(PropLine::Entry {
            key: key.to_string(),
            value: value.to_string(),
        });
        true
    }

    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.lines.len();
        self.lines.retain(|line| match line {
            PropLine::Entry { key: k, .. } => k != key,
            _ => true,
        });
        self.lines.len() != before
    }

    pub fn entries(&self) -> Vec<(&str, &str)> {
        self.lines
            .iter()
            .filter_map(|line| match line {
                PropLine::Entry { key, value } => Some((key.as_str(), value.as_str())),
                _ => None,
            })
            .collect()
    }
}

fn split_entry(line: &str) -> Option<(&str, &str)> {
    let eq = line.find('=');
    let colon = line.find(':');
    let idx = match (eq, colon) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    Some((line[..idx].trim(), line[idx + 1..].trim()))
}

pub fn parse_properties(text: &str) -> Properties {
    Properties::parse(text)
}

pub fn render(properties: &Properties) -> String {
    properties.render()
}

/// Versión mayor de Java necesaria para una versión de Minecraft.
///
/// 1.20.5+ → 21, 1.18–1.20.4 → 17, 1.17.x → 16, anterior → 8.
pub fn java_major_for(version: &str) -> u32 {
    let cleaned = version.trim().trim_start_matches(['v', 'V']);
    let mut parts = cleaned
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok());
    let first = match parts.next() {
        Some(v) => v,
        None => return 21,
    };
    let (major, minor, patch) = if first == 1 {
        let minor = match parts.next() {
            Some(v) => v,
            None => return 8,
        };
        (1u32, minor, parts.next().unwrap_or(0))
    } else {
        return 21;
    };
    if major != 1 {
        return 21;
    }
    if minor > 20 || (minor == 20 && patch >= 5) {
        21
    } else if minor >= 18 {
        17
    } else if minor == 17 {
        16
    } else {
        8
    }
}

/// Argumentos de la línea de órdenes de Java, sin el ejecutable.
pub fn launch_args(jar: &str, memory_mb: u32, flags: &str) -> Vec<String> {
    let mut args = Vec::new();
    args.push(format!("-Xms{memory_mb}M"));
    args.push(format!("-Xmx{memory_mb}M"));
    for flag in flags.split_whitespace() {
        args.push(flag.to_string());
    }
    args.push("-jar".to_string());
    args.push(jar.to_string());
    args.push("nogui".to_string());
    args
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }

    pub fn parse(raw: &str) -> Level {
        let upper = raw.to_ascii_uppercase();
        for level in [
            Level::Error,
            Level::Warn,
            Level::Info,
            Level::Debug,
            Level::Trace,
        ] {
            if upper.contains(level.label()) {
                return level;
            }
        }
        Level::Info
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Nivel de una línea de log de Paper, Fabric, Velocity o Vanilla.
pub fn level_of(line: &str) -> Level {
    if line.contains("ERROR")
        || line.contains("SEVERE")
        || line.contains("FATAL")
        || line.contains("Exception")
        || line.contains("Caused by:")
    {
        Level::Error
    } else if line.contains("WARN") {
        Level::Warn
    } else if line.contains("DEBUG") || line.contains("TRACE") {
        Level::Debug
    } else {
        Level::Info
    }
}

/// El servidor ha terminado de arrancar.
pub fn is_ready_line(line: &str) -> bool {
    let done = line.contains("Done (") && line.contains("For help, type");
    let listening = line.contains("Listening on") && line.contains(':');
    let startup = line.contains("Ended startup in");
    done || listening || startup
}

/// Línea que delata una caída o un fallo fatal.
pub fn is_crash_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.contains("exception")
        || lower.contains("caused by:")
        || lower.contains("outofmemoryerror")
        || lower.contains("unsupportedclassversionerror")
        || lower.contains("a fatal error")
        || lower.contains("fatal:")
        || lower.contains("failed to start")
        || lower.contains("unable to access jarfile")
        || lower.contains("address already in use")
        || lower.contains("crash")
    {
        return true;
    }
    line.contains("FATAL") || line.contains("SEVERE")
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_PROPERTIES: &str = "#Minecraft server properties\n\
#Mon Dec 22 10:00:00 UTC 2026\n\
level-name=world\n\
level-seed=\n\
gamemode=survival\n\
allow-nether=true\n\
server-port=25565\n\
motd=Aurora Network\n\
online-mode=true\n\
view-distance=10\n";

    #[test]
    fn properties_roundtrip_keeps_order_and_comments() {
        let props = parse_properties(REAL_PROPERTIES);
        assert_eq!(props.render(), REAL_PROPERTIES);
        assert_eq!(props.get("server-port"), Some("25565"));
        assert_eq!(props.get("level-seed"), Some(""));
        assert_eq!(props.get("missing"), None);
        let entries = props.entries();
        assert_eq!(entries[0], ("level-name", "world"));
        assert_eq!(entries.len(), 8);
    }

    #[test]
    fn properties_set_updates_in_place_and_appends_new_keys() {
        let mut props = parse_properties(REAL_PROPERTIES);
        assert!(!props.set("server-port", "25570"));
        assert!(props.set("max-players", "20"));
        let rendered = props.render();
        let port_pos = rendered.find("server-port=25570").unwrap();
        let motd_pos = rendered.find("motd=Aurora Network").unwrap();
        let max_pos = rendered.find("max-players=20").unwrap();
        assert!(port_pos < motd_pos && motd_pos < max_pos);
        assert!(rendered.starts_with("#Minecraft server properties\n"));
        assert_eq!(props.get("server-port"), Some("25570"));
        assert_eq!(props.get("max-players"), Some("20"));
        assert!(props.remove("level-seed"));
        assert_eq!(props.get("level-seed"), None);
    }

    #[test]
    fn properties_accept_crlf_and_colon_separator() {
        let props = parse_properties("motd:Hola mundo\r\n# nota\r\nserver-port=25565\r\n");
        assert_eq!(props.get("motd"), Some("Hola mundo"));
        assert_eq!(props.get("server-port"), Some("25565"));
        assert_eq!(
            props.render(),
            "motd=Hola mundo\n# nota\nserver-port=25565\n"
        );
    }

    #[test]
    fn java_major_follows_version_table() {
        assert_eq!(java_major_for("1.20.5"), 21);
        assert_eq!(java_major_for("1.20.6"), 21);
        assert_eq!(java_major_for("1.21"), 21);
        assert_eq!(java_major_for("1.21.4"), 21);
        assert_eq!(java_major_for("1.21.11"), 21);
        assert_eq!(java_major_for("1.20.4"), 17);
        assert_eq!(java_major_for("1.20"), 17);
        assert_eq!(java_major_for("1.19.4"), 17);
        assert_eq!(java_major_for("1.18"), 17);
        assert_eq!(java_major_for("1.18.2"), 17);
        assert_eq!(java_major_for("1.17"), 16);
        assert_eq!(java_major_for("1.17.1"), 16);
        assert_eq!(java_major_for("1.16.5"), 8);
        assert_eq!(java_major_for("1.12.2"), 8);
        assert_eq!(java_major_for("1.8.9"), 8);
        assert_eq!(java_major_for("v1.20.4"), 17);
    }

    #[test]
    fn launch_args_build_memory_flags_jar_and_nogui() {
        let args = launch_args("paper-1.21.4-232.jar", 4096, "-XX:+UseG1GC -XX:MaxGCPauseMillis=200");
        assert_eq!(
            args,
            vec![
                "-Xms4096M",
                "-Xmx4096M",
                "-XX:+UseG1GC",
                "-XX:MaxGCPauseMillis=200",
                "-jar",
                "paper-1.21.4-232.jar",
                "nogui",
            ]
        );
        let bare = launch_args("server.jar", 1024, "   ");
        assert_eq!(bare, vec!["-Xms1024M", "-Xmx1024M", "-jar", "server.jar", "nogui"]);
    }

    #[test]
    fn paper_and_fabric_ready_lines() {
        let paper = "[12:04:06 INFO]: Done (3.482s)! For help, type \"help\"";
        let fabric = "[12:04:06] [Server thread/INFO]: Done (2.568s)! For help, type \"help\"";
        let velocity = "[12:04:06 INFO]: Listening on /0.0.0.0:25565";
        assert!(is_ready_line(paper));
        assert!(is_ready_line(fabric));
        assert!(is_ready_line(velocity));
        assert!(!is_ready_line("[12:04:06 INFO]: Starting minecraft server version 1.21.4"));
        assert!(!is_ready_line("[12:04:06 INFO]: Done something else"));
    }

    #[test]
    fn crash_lines_from_real_world_failures() {
        let oom = "[12:05:00 ERROR]: java.lang.OutOfMemoryError: Java heap space";
        let caused = "Caused by: java.lang.ClassNotFoundException: com.aurora.Core";
        let jar = "Error: Unable to access jarfile paper-1.21.4-232.jar";
        let port = "**** FAILED TO BIND TO PORT! ... Address already in use";
        let normal = "[12:04:06 INFO]: 3 jugadores en línea";
        assert!(is_crash_line(oom));
        assert!(is_crash_line(caused));
        assert!(is_crash_line(jar));
        assert!(is_crash_line(port));
        assert!(!is_crash_line(normal));
        assert!(!is_crash_line("[12:04:14 WARN] config.yml — línea 42: <arrows> sin indentación"));
    }

    #[test]
    fn levels_for_paper_fabric_and_vanilla() {
        assert_eq!(
            level_of("[12:04:06 INFO]: Done (3.482s)! For help, type \"help\""),
            Level::Info
        );
        assert_eq!(
            level_of("[12:04:14 WARN] config.yml — línea 42: <arrows> sin indentación"),
            Level::Warn
        );
        assert_eq!(
            level_of("[12:04:14 ERROR]: Could not pass event PlayerJoinEvent to AuroraCore"),
            Level::Error
        );
        assert_eq!(
            level_of("[12:04:14] [main/INFO]: Loading 44 mods"),
            Level::Info
        );
        assert_eq!(
            level_of("[12:04:14] [Server thread/WARN]: Can't keep up!"),
            Level::Warn
        );
        assert_eq!(level_of("[12:04:14] [main/DEBUG]: debug line"), Level::Debug);
        assert_eq!(level_of("[12:05:00 ERROR]: java.lang.OutOfMemoryError"), Level::Error);
        assert_eq!(Level::parse("warn"), Level::Warn);
        assert_eq!(Level::Warn.to_string(), "WARN");
    }
}
