//! Preferencias locales en `%APPDATA%\CubeDeck\prefs.txt`.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub root: Option<String>,
    pub java: Option<String>,
    pub deploy_targets: Vec<String>,
    pub console_autoscroll: bool,
    pub editor_font_size: u32,
    pub ui_scale: f32,
    pub text_scale: f32,
    pub theme: String,
    pub confirm_delete: bool,
    pub backup_before_deploy: bool,
    pub remove_jar_after_copy: bool,
    pub backup_retention: u32,
    pub check_updates_on_start: bool,
    pub update_channel: String,
    pub editor_autosave: bool,
    pub editor_eol: String,
    pub editor_validate_live: bool,
    pub console_buffer: u32,
    pub console_default_split: bool,
    pub save_session_on_stop: bool,
    pub editor_hot_reload: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            root: None,
            java: None,
            deploy_targets: Vec::new(),
            console_autoscroll: true,
            editor_font_size: 13,
            ui_scale: 1.0,
            text_scale: 1.0,
            theme: "papel".to_string(),
            confirm_delete: true,
            backup_before_deploy: true,
            remove_jar_after_copy: false,
            backup_retention: 10,
            check_updates_on_start: true,
            update_channel: "estable".to_string(),
            editor_autosave: false,
            editor_eol: "lf".to_string(),
            editor_validate_live: true,
            console_buffer: 8000,
            console_default_split: false,
            save_session_on_stop: false,
            editor_hot_reload: true,
        }
    }
}

pub const CONSOLE_BUFFER_MIN: u32 = 1000;
pub const CONSOLE_BUFFER_MAX: u32 = 50_000;

pub fn clamp_console_buffer(value: u32) -> u32 {
    value.clamp(CONSOLE_BUFFER_MIN, CONSOLE_BUFFER_MAX)
}

pub fn normalize_eol(value: &str) -> String {
    if value.eq_ignore_ascii_case("crlf") {
        "crlf".to_string()
    } else {
        "lf".to_string()
    }
}

pub fn normalize_channel(value: &str) -> String {
    if value.eq_ignore_ascii_case("beta") {
        "beta".to_string()
    } else {
        "estable".to_string()
    }
}

pub const BACKUP_RETENTION_MAX: u32 = 50;

/// Normaliza la retención de backups automáticos (1–50).
pub fn clamp_backup_retention(value: u32) -> u32 {
    value.clamp(1, BACKUP_RETENTION_MAX)
}

pub const UI_SCALE_MIN: f32 = 0.8;
pub const UI_SCALE_MAX: f32 = 1.6;
pub const TEXT_SCALE_MIN: f32 = 0.85;
pub const TEXT_SCALE_MAX: f32 = 1.5;

/// Ajusta un factor de escala de interfaz al rango válido y a dos decimales.
pub fn clamp_ui_scale(value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    ((value.clamp(UI_SCALE_MIN, UI_SCALE_MAX)) * 100.0).round() / 100.0
}

/// Ajusta el factor de tamaño de texto al rango válido y a dos decimales.
pub fn clamp_text_scale(value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    ((value.clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX)) * 100.0).round() / 100.0
}

/// Normaliza el nombre del tema: sólo `papel` o `noche`.
pub fn normalize_theme(value: &str) -> String {
    if value.eq_ignore_ascii_case("noche") || value.eq_ignore_ascii_case("dark") {
        "noche".to_string()
    } else {
        "papel".to_string()
    }
}

/// Carpeta de datos de la aplicación (`%APPDATA%\CubeDeck` en Windows).
pub fn prefs_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("CubeDeck");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".config").join("CubeDeck");
        }
    }
    PathBuf::from(".cubedeck")
}

pub fn prefs_path() -> PathBuf {
    prefs_dir().join("prefs.txt")
}

pub fn load_prefs() -> Prefs {
    load_prefs_from(&prefs_path())
}

pub fn save_prefs(prefs: &Prefs) -> std::io::Result<()> {
    save_prefs_to(&prefs_path(), prefs)
}

pub fn load_prefs_from(path: &Path) -> Prefs {
    match fs::read_to_string(path) {
        Ok(text) => parse_prefs(&text),
        Err(_) => Prefs::default(),
    }
}

pub fn save_prefs_to(path: &Path, prefs: &Prefs) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, render_prefs(prefs))
}

pub fn parse_prefs(text: &str) -> Prefs {
    let mut prefs = Prefs::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "root" if !value.is_empty() => prefs.root = Some(value.to_string()),
            "java" if !value.is_empty() => prefs.java = Some(value.to_string()),
            "deploy" if !value.is_empty() => {
                prefs.deploy_targets = value
                    .split(';')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "console_autoscroll" => prefs.console_autoscroll = parse_bool(value, true),
            "editor_font_size" => {
                prefs.editor_font_size = value.parse::<u32>().ok().filter(|v| (8..=32).contains(v)).unwrap_or(13)
            }
            "ui_scale" => {
                prefs.ui_scale = value.parse::<f32>().map(clamp_ui_scale).unwrap_or(1.0)
            }
            "text_scale" => {
                prefs.text_scale = value.parse::<f32>().map(clamp_text_scale).unwrap_or(1.0)
            }
            "theme" => prefs.theme = normalize_theme(value),
            "confirm_delete" => prefs.confirm_delete = parse_bool(value, true),
            "backup_before_deploy" => prefs.backup_before_deploy = parse_bool(value, true),
            "remove_jar_after_copy" => prefs.remove_jar_after_copy = parse_bool(value, false),
            "backup_retention" => {
                prefs.backup_retention = value
                    .parse::<u32>()
                    .map(clamp_backup_retention)
                    .unwrap_or(10)
            }
            "check_updates_on_start" => prefs.check_updates_on_start = parse_bool(value, true),
            "update_channel" => prefs.update_channel = normalize_channel(value),
            "editor_autosave" => prefs.editor_autosave = parse_bool(value, false),
            "editor_eol" => prefs.editor_eol = normalize_eol(value),
            "editor_validate_live" => prefs.editor_validate_live = parse_bool(value, true),
            "console_buffer" => {
                prefs.console_buffer = value
                    .parse::<u32>()
                    .map(clamp_console_buffer)
                    .unwrap_or(8000)
            }
            "console_default_split" => prefs.console_default_split = parse_bool(value, false),
            "save_session_on_stop" => prefs.save_session_on_stop = parse_bool(value, false),
            "editor_hot_reload" => prefs.editor_hot_reload = parse_bool(value, true),
            _ => {}
        }
    }
    prefs
}

pub fn render_prefs(prefs: &Prefs) -> String {
    let mut out = String::new();
    out.push_str("# CubeDeck · preferencias locales\n");
    if let Some(root) = &prefs.root {
        out.push_str(&format!("root={root}\n"));
    }
    if let Some(java) = &prefs.java {
        out.push_str(&format!("java={java}\n"));
    }
    if !prefs.deploy_targets.is_empty() {
        out.push_str(&format!("deploy={}\n", prefs.deploy_targets.join(";")));
    }
    out.push_str(&format!(
        "console_autoscroll={}\n",
        prefs.console_autoscroll
    ));
    out.push_str(&format!("editor_font_size={}\n", prefs.editor_font_size));
    out.push_str(&format!("ui_scale={:.2}\n", clamp_ui_scale(prefs.ui_scale)));
    out.push_str(&format!("text_scale={:.2}\n", clamp_text_scale(prefs.text_scale)));
    out.push_str(&format!("theme={}\n", normalize_theme(&prefs.theme)));
    out.push_str(&format!("confirm_delete={}\n", prefs.confirm_delete));
    out.push_str(&format!("backup_before_deploy={}\n", prefs.backup_before_deploy));
    out.push_str(&format!("remove_jar_after_copy={}\n", prefs.remove_jar_after_copy));
    out.push_str(&format!("backup_retention={}\n", clamp_backup_retention(prefs.backup_retention)));
    out.push_str(&format!("check_updates_on_start={}\n", prefs.check_updates_on_start));
    out.push_str(&format!("update_channel={}\n", normalize_channel(&prefs.update_channel)));
    out.push_str(&format!("editor_autosave={}\n", prefs.editor_autosave));
    out.push_str(&format!("editor_eol={}\n", normalize_eol(&prefs.editor_eol)));
    out.push_str(&format!("editor_validate_live={}\n", prefs.editor_validate_live));
    out.push_str(&format!("console_buffer={}\n", clamp_console_buffer(prefs.console_buffer)));
    out.push_str(&format!("console_default_split={}\n", prefs.console_default_split));
    out.push_str(&format!("save_session_on_stop={}\n", prefs.save_session_on_stop));
    out.push_str(&format!("editor_hot_reload={}\n", prefs.editor_hot_reload));
    out
}

fn parse_bool(raw: &str, fallback: bool) -> bool {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_roundtrip_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("CubeDeck").join("prefs.txt");
        assert_eq!(load_prefs_from(&path), Prefs::default());

        let prefs = Prefs {
            root: Some("C:\\CubeDeck".into()),
            java: Some("C:\\Program Files\\Eclipse Adoptium\\jdk-21\\bin\\java.exe".into()),
            deploy_targets: vec!["D:\\servers\\prod".into(), "E:\\backup\\servers".into()],
            console_autoscroll: false,
            editor_font_size: 15,
            ui_scale: 1.25,
            text_scale: 1.1,
            theme: "noche".into(),
            confirm_delete: false,
            backup_before_deploy: false,
            remove_jar_after_copy: true,
            backup_retention: 4,
            check_updates_on_start: false,
            update_channel: "beta".into(),
            editor_autosave: true,
            editor_eol: "crlf".into(),
            editor_validate_live: false,
            console_buffer: 12000,
            console_default_split: true,
            save_session_on_stop: true,
            editor_hot_reload: false,
        };
        save_prefs_to(&path, &prefs).unwrap();
        assert_eq!(load_prefs_from(&path), prefs);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("root=C:\\CubeDeck"));
        assert!(text.contains("java=C:\\Program Files"));
        assert!(text.contains("deploy=D:\\servers\\prod;E:\\backup\\servers"));
    }

    #[test]
    fn parse_ignores_unknown_keys_and_keeps_defaults() {
        let prefs = parse_prefs("root=C:\\MC\nfoo=bar\nconsole_autoscroll=quizas\neditor_font_size=99\n");
        assert_eq!(prefs.root.as_deref(), Some("C:\\MC"));
        assert!(prefs.java.is_none());
        assert!(prefs.console_autoscroll);
        assert_eq!(prefs.editor_font_size, 13);
        assert!(prefs.deploy_targets.is_empty());
        assert_eq!(prefs.ui_scale, 1.0);
    }

    #[test]
    fn ui_scale_is_clamped_and_rounded() {
        assert_eq!(clamp_ui_scale(1.26), 1.26);
        assert_eq!(clamp_ui_scale(9.0), UI_SCALE_MAX);
        assert_eq!(clamp_ui_scale(0.1), UI_SCALE_MIN);
        assert_eq!(clamp_ui_scale(f32::NAN), 1.0);
        let prefs = parse_prefs("ui_scale=1.5\n");
        assert_eq!(prefs.ui_scale, 1.5);
        assert_eq!(prefs.theme, "papel");
        assert_eq!(prefs.text_scale, 1.0);
        assert_eq!(render_prefs(&prefs), "# CubeDeck · preferencias locales\nconsole_autoscroll=true\neditor_font_size=13\nui_scale=1.50\ntext_scale=1.00\ntheme=papel\nconfirm_delete=true\nbackup_before_deploy=true\nremove_jar_after_copy=false\nbackup_retention=10\ncheck_updates_on_start=true\nupdate_channel=estable\neditor_autosave=false\neditor_eol=lf\neditor_validate_live=true\nconsole_buffer=8000\nconsole_default_split=false\nsave_session_on_stop=false\neditor_hot_reload=true\n");
        let clamped = parse_prefs("ui_scale=99\n");
        assert_eq!(clamped.ui_scale, UI_SCALE_MAX);
        let broken = parse_prefs("ui_scale=grande\n");
        assert_eq!(broken.ui_scale, 1.0);
    }

    #[test]
    fn text_scale_and_theme_are_sanitized() {
        assert_eq!(clamp_text_scale(1.2), 1.2);
        assert_eq!(clamp_text_scale(9.0), TEXT_SCALE_MAX);
        assert_eq!(clamp_text_scale(0.1), TEXT_SCALE_MIN);
        assert_eq!(clamp_text_scale(f32::NAN), 1.0);
        let prefs = parse_prefs("text_scale=1.3\ntheme=NOCHE\n");
        assert_eq!(prefs.text_scale, 1.3);
        assert_eq!(prefs.theme, "noche");
        let default = parse_prefs("theme=desconocido\n");
        assert_eq!(default.theme, "papel");
        let text = render_prefs(&prefs);
        assert!(text.contains("text_scale=1.30"));
        assert!(text.contains("theme=noche"));
    }
}
