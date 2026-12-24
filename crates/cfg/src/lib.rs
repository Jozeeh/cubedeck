//! Detección de formato y validación de archivos de configuración.
//!
//! Cada comprobación devuelve el número de claves del documento o un error
//! con la línea donde se detectó el problema.

use std::fmt;
use std::ops::Range;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Yaml,
    Yml,
    Json,
    Toml,
    Properties,
    Unknown,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Format::Yaml => "yaml",
            Format::Yml => "yml",
            Format::Json => "json",
            Format::Toml => "toml",
            Format::Properties => "properties",
            Format::Unknown => "desconocido",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Formato deducido de la extensión del archivo.
pub fn extension(path: &Path) -> Format {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "yaml" => Format::Yaml,
        "yml" => Format::Yml,
        "json" => Format::Json,
        "toml" => Format::Toml,
        "properties" => Format::Properties,
        _ => Format::Unknown,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub line: Option<usize>,
    pub message: String,
}

impl ConfigError {
    pub fn new(line: Option<usize>, message: impl Into<String>) -> ConfigError {
        ConfigError {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "línea {line}: {}", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ConfigError {}

pub type CheckResult = Result<usize, ConfigError>;

/// Valida el texto según el formato indicado y cuenta sus claves.
pub fn check(format: Format, text: &str) -> CheckResult {
    match format {
        Format::Yaml | Format::Yml => check_yaml(text),
        Format::Json => check_json(text),
        Format::Toml => check_toml(text),
        Format::Properties => check_properties(text),
        Format::Unknown => Ok(0),
    }
}

/// Valida usando la extensión del archivo.
pub fn check_path(path: &Path, text: &str) -> CheckResult {
    check(extension(path), text)
}

pub fn check_yaml(text: &str) -> CheckResult {
    let value: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| {
        let total = text.lines().count().max(1);
        let line = e.location().map(|loc| loc.line().min(total).max(1));
        ConfigError::new(line, clean_yaml_message(&e.to_string()))
    })?;
    Ok(count_yaml_keys(&value))
}

fn clean_yaml_message(message: &str) -> String {
    let first = message.lines().next().unwrap_or(message).trim();
    // serde_yaml añade " at line X column Y"; la línea ya va en el campo line.
    match first.rfind(" at line ") {
        Some(idx) => first[..idx].trim().to_string(),
        None => first.to_string(),
    }
}

fn count_yaml_keys(value: &serde_yaml::Value) -> usize {
    match value {
        serde_yaml::Value::Mapping(map) => {
            map.len() + map.values().map(count_yaml_keys).sum::<usize>()
        }
        serde_yaml::Value::Sequence(seq) => seq.iter().map(count_yaml_keys).sum(),
        _ => 0,
    }
}

pub fn check_json(text: &str) -> CheckResult {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConfigError::new(Some(e.line()), e.to_string()))?;
    Ok(count_json_keys(&value))
}

fn count_json_keys(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            map.len() + map.values().map(count_json_keys).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter().map(count_json_keys).sum(),
        _ => 0,
    }
}

pub fn check_toml(text: &str) -> CheckResult {
    let value: toml::Value =
        toml::from_str(text).map_err(|e| ConfigError::new(toml_error_line(text, e.span()), first_line(&e.to_string())))?;
    Ok(count_toml_keys(&value))
}

fn toml_error_line(text: &str, span: Option<Range<usize>>) -> Option<usize> {
    let span = span?;
    let end = span.start.min(text.len());
    Some(1 + text[..end].bytes().filter(|b| *b == b'\n').count())
}

fn count_toml_keys(value: &toml::Value) -> usize {
    match value {
        toml::Value::Table(table) => {
            table.len() + table.values().map(count_toml_keys).sum::<usize>()
        }
        toml::Value::Array(items) => items.iter().map(count_toml_keys).sum(),
        _ => 0,
    }
}

fn first_line(message: &str) -> String {
    message.lines().next().unwrap_or(message).trim().to_string()
}

pub fn check_properties(text: &str) -> CheckResult {
    let mut keys = 0usize;
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some(sep) = line.find(['=', ':']) else {
            return Err(ConfigError::new(
                Some(line_no),
                "falta '=' tras la clave",
            ));
        };
        let key = line[..sep].trim();
        if key.is_empty() {
            return Err(ConfigError::new(Some(line_no), "clave vacía"));
        }
        keys += 1;
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_detects_formats_case_insensitively() {
        assert_eq!(extension(Path::new("config.yml")), Format::Yml);
        assert_eq!(extension(Path::new("PAPER.YAML")), Format::Yaml);
        assert_eq!(extension(Path::new("settings.json")), Format::Json);
        assert_eq!(extension(Path::new("Cargo.toml")), Format::Toml);
        assert_eq!(extension(Path::new("server.properties")), Format::Properties);
        assert_eq!(extension(Path::new("README")), Format::Unknown);
        assert_eq!(extension(Path::new("plugins.jar")), Format::Unknown);
        assert_eq!(extension(Path::new("x.yml")).as_str(), "yml");
        assert_eq!(Format::Unknown.to_string(), "desconocido");
    }

    #[test]
    fn broken_yaml_reports_the_line() {
        let text = "settings:\n  velocity:\n    enabled: true\n  broken: [sin cerrar\n";
        let err = check_yaml(text).unwrap_err();
        assert_eq!(err.line, Some(4));
        assert!(err.to_string().starts_with("línea 4:"), "{err}");

        let bad_indent = "settings:\n  a: 1\n b: 2\n";
        let err = check_yaml(bad_indent).unwrap_err();
        assert!(err.line.is_some());
        assert!(err.line.unwrap() >= 2 && err.line.unwrap() <= 3, "{err}");
    }

    #[test]
    fn valid_yaml_counts_keys_recursively() {
        let text = "\
settings:
  velocity:
    enabled: true
    online-mode: true
  paper:
    max-players: 20
players:
  - name: Alex
    rank: admin
";
        assert_eq!(check_yaml(text).unwrap(), 9);
        assert_eq!(check_yaml("").unwrap(), 0);
        assert_eq!(check(Format::Yaml, "a: 1\nb: 2\n").unwrap(), 2);
    }

    #[test]
    fn check_json_reports_line_and_counts_keys() {
        let text = r#"{"servers": {"paper": {"port": 25565}}, "list": [{"x": 1}, {"y": 2}]}"#;
        assert_eq!(check_json(text).unwrap(), 6);
        let broken = "{\n  \"a\": 1,\n  \"b\": \n}";
        let err = check_json(broken).unwrap_err();
        assert_eq!(err.line, Some(4));
        assert_eq!(check(Format::Json, text).unwrap(), 6);
    }

    #[test]
    fn check_toml_reports_line_and_counts_keys() {
        let text = "[server]\nport = 25565\n[server.motd]\nline = \"hola\"\n";
        assert_eq!(check_toml(text).unwrap(), 4);
        let broken = "[server]\nport = \nname = 3\n";
        let err = check_toml(broken).unwrap_err();
        assert!(err.line.is_some());
        assert!(err.line.unwrap() >= 2, "{err}");
        assert_eq!(check(Format::Toml, text).unwrap(), 4);
    }

    #[test]
    fn server_properties_with_comments_and_equals_counts_well() {
        let text = "#Minecraft server properties\n\
#Mon Dec 22 10:00:00 UTC 2026\n\
level-name=world\n\
level-seed=\n\
server-port=25565\n\
motd=Aurora Network\n\
\n\
! comentario alternativo\n";
        assert_eq!(check_properties(text).unwrap(), 4);
        let broken = "level-name=world\nesto no tiene separador\nserver-port=25565\n";
        let err = check_properties(broken).unwrap_err();
        assert_eq!(err.line, Some(2));
        assert!(err.to_string().contains("línea 2"));
        let empty_key = "=valor\n";
        assert_eq!(check_properties(empty_key).unwrap_err().line, Some(1));
        assert_eq!(check_properties("a: b\nc = d\n").unwrap(), 2);
    }

    #[test]
    fn dispatch_by_format_and_path() {
        assert_eq!(check(Format::Yml, "a: 1\n").unwrap(), 1);
        assert_eq!(check(Format::Yaml, "a: 1\n").unwrap(), 1);
        assert_eq!(check(Format::Json, "{\"a\": 1}").unwrap(), 1);
        assert_eq!(check(Format::Toml, "a = 1\n").unwrap(), 1);
        assert_eq!(check(Format::Properties, "a=1\n").unwrap(), 1);
        assert_eq!(check(Format::Unknown, "lo que sea").unwrap(), 0);
        assert_eq!(check_path(Path::new("config.yml"), "a: 1\n").unwrap(), 1);
        assert_eq!(
            check_path(Path::new("config.yml"), "a: [1\n").unwrap_err().line,
            Some(1)
        );
    }
}
