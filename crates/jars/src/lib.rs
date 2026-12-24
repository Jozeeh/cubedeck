//! Proveedores de servidores, descarga verificada de jars y gestión de
//! plugins en disco (`.jar` ↔ `.jar.<sufijo>`).

use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sha1::Sha1;
use sha2::{Digest, Sha256};

pub const USER_AGENT: &str = "CubeDeck/0.1 (local launcher)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub api: &'static str,
    pub supports_plugins: bool,
}

/// Proveedores soportados, en el orden en que se muestran en el asistente.
pub fn providers() -> Vec<Provider> {
    vec![
        Provider {
            id: "paper",
            label: "Paper",
            api: "fill.papermc.io",
            supports_plugins: true,
        },
        Provider {
            id: "velocity",
            label: "Velocity",
            api: "fill.papermc.io",
            supports_plugins: true,
        },
        Provider {
            id: "purpur",
            label: "Purpur",
            api: "api.purpurmc.org",
            supports_plugins: true,
        },
        Provider {
            id: "fabric",
            label: "Fabric",
            api: "meta.fabricmc.net",
            supports_plugins: false,
        },
        Provider {
            id: "vanilla",
            label: "Vanilla",
            api: "piston-meta.mojang.com",
            supports_plugins: false,
        },
    ]
}

pub fn provider(id: &str) -> Option<Provider> {
    providers().into_iter().find(|p| p.id == id)
}

/// Nombre de archivo canónico de un jar según proveedor, versión y build.
///
/// En Fabric `build` es la versión del loader; en Vanilla se ignora.
pub fn jar_file_name(provider: &str, version: &str, build: &str) -> String {
    match provider {
        "paper" => format!("paper-{version}-{build}.jar"),
        "velocity" => format!("velocity-{version}-{build}.jar"),
        "purpur" => format!("purpur-{version}-{build}.jar"),
        "fabric" => {
            if build.is_empty() {
                format!("fabric-{version}.jar")
            } else {
                format!("fabric-{version}-loader.{build}.jar")
            }
        }
        "vanilla" => format!("vanilla-{version}.jar"),
        other => format!("{other}-{version}-{build}.jar"),
    }
}

/// Ruta dentro de la caché compartida de jars.
pub fn cache_path(root: &Path, file_name: &str) -> PathBuf {
    root.join("cache").join("jars").join(file_name)
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex(&hasher.finalize())
}

pub fn sha256_matches(data: &[u8], expected_hex: &str) -> bool {
    let expected = expected_hex.trim().to_ascii_lowercase();
    !expected.is_empty() && sha256_bytes(data) == expected
}

pub fn sha256_file_matches(data: &[u8], expected_hex: &str) -> bool {
    sha256_matches(data, expected_hex)
}

pub fn sha1_bytes(data: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(data);
    hex(&hasher.finalize())
}

pub fn sha1_matches(data: &[u8], expected_hex: &str) -> bool {
    let expected = expected_hex.trim().to_ascii_lowercase();
    !expected.is_empty() && sha1_bytes(data) == expected
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[derive(Debug)]
pub enum JarError {
    Http(String),
    Json(String),
    Api(String),
    Io(std::io::Error),
    Checksum { expected: String, actual: String },
}

impl fmt::Display for JarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JarError::Http(msg) => write!(f, "error HTTP: {msg}"),
            JarError::Json(msg) => write!(f, "respuesta JSON inválida: {msg}"),
            JarError::Api(msg) => write!(f, "la API no devolvió lo esperado: {msg}"),
            JarError::Io(e) => write!(f, "error de archivo: {e}"),
            JarError::Checksum { expected, actual } => {
                write!(f, "hash no coincide: esperado {expected}, obtenido {actual}")
            }
        }
    }
}

impl std::error::Error for JarError {}

impl From<std::io::Error> for JarError {
    fn from(value: std::io::Error) -> Self {
        JarError::Io(value)
    }
}

impl From<serde_json::Error> for JarError {
    fn from(value: serde_json::Error) -> Self {
        JarError::Json(value.to_string())
    }
}

pub type Result<T> = std::result::Result<T, JarError>;

/// Resultado de resolver una descarga en la API del proveedor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JarDownload {
    pub url: String,
    pub file_name: String,
    pub sha256: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .user_agent(USER_AGENT)
        .build()
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<String> {
    match agent.get(url).call() {
        Ok(response) => response
            .into_string()
            .map_err(|e| JarError::Http(format!("{url}: {e}"))),
        Err(ureq::Error::Status(code, _)) => Err(JarError::Http(format!("{url}: HTTP {code}"))),
        Err(ureq::Error::Transport(t)) => Err(JarError::Http(format!("{url}: {t}"))),
    }
}

fn get_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let response = match agent.get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return Err(JarError::Http(format!("{url}: HTTP {code}")))
        }
        Err(ureq::Error::Transport(t)) => return Err(JarError::Http(format!("{url}: {t}"))),
    };
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| JarError::Io(std::io::Error::other(e.to_string())))?;
    Ok(bytes)
}

/// Base oficial de cada API.
pub fn api_base(provider: &str) -> &'static str {
    match provider {
        "paper" | "velocity" => "https://fill.papermc.io",
        "purpur" => "https://api.purpurmc.org",
        "fabric" => "https://meta.fabricmc.net",
        "vanilla" => "https://piston-meta.mojang.com",
        _ => "",
    }
}

/// Resuelve la descarga usando las APIs oficiales.
pub fn resolve_download(provider: &str, version: &str, build: Option<&str>) -> Result<JarDownload> {
    resolve_download_from(api_base(provider), provider, version, build)
}

/// Igual que [`resolve_download`] pero con una base de API explícita (pruebas).
pub fn resolve_download_from(
    base: &str,
    provider: &str,
    version: &str,
    build: Option<&str>,
) -> Result<JarDownload> {
    let base = base.trim_end_matches('/');
    let agent = agent();
    match provider {
        "paper" | "velocity" => {
            let url = format!("{base}/v3/projects/{provider}/versions/{version}/builds");
            let text = get_text(&agent, &url)?;
            resolve_paper_json(provider, version, build, &text)
        }
        "purpur" => {
            let url = format!("{base}/v2/purpur/{version}");
            let text = get_text(&agent, &url)?;
            resolve_purpur_json(base, version, build, &text)
        }
        "fabric" => {
            let loader = match build {
                Some(b) if !b.is_empty() => b.to_string(),
                _ => {
                    let url = format!("{base}/v2/versions/loader/{version}");
                    let text = get_text(&agent, &url)?;
                    first_fabric_loader(&text)?
                }
            };
            let installer_url = format!("{base}/v2/versions/installer");
            let installer_text = get_text(&agent, &installer_url)?;
            let installer = first_fabric_installer(&installer_text)?;
            Ok(JarDownload {
                url: format!("{base}/v2/versions/loader/{version}/{loader}/{installer}/server/jar"),
                file_name: jar_file_name("fabric", version, &loader),
                sha256: None,
                sha1: None,
                size: None,
            })
        }
        "vanilla" => {
            let manifest_url = format!("{base}/mc/game/version_manifest_v2.json");
            let manifest_text = get_text(&agent, &manifest_url)?;
            let manifest: VanillaManifest = serde_json::from_str(&manifest_text)?;
            let wanted = if version.is_empty() || version == "latest" {
                manifest.latest.release.clone()
            } else {
                version.to_string()
            };
            let entry = manifest
                .versions
                .iter()
                .find(|v| v.id == wanted)
                .ok_or_else(|| JarError::Api(format!("versión de Vanilla no encontrada: {wanted}")))?;
            let detail_text = get_text(&agent, &entry.url)?;
            resolve_vanilla_json(&wanted, &detail_text)
        }
        other => Err(JarError::Api(format!("proveedor desconocido: {other}"))),
    }
}

#[derive(Deserialize)]
struct PaperBuilds(Vec<PaperBuild>);

#[derive(Deserialize)]
struct PaperBuild {
    id: u64,
    downloads: std::collections::HashMap<String, PaperDownload>,
}

#[derive(Deserialize)]
struct PaperDownload {
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    checksums: PaperChecksums,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Deserialize, Default)]
struct PaperChecksums {
    #[serde(default)]
    sha256: Option<String>,
}

fn resolve_paper_json(
    provider: &str,
    version: &str,
    build: Option<&str>,
    text: &str,
) -> Result<JarDownload> {
    let builds: PaperBuilds = serde_json::from_str(text)?;
    if builds.0.is_empty() {
        return Err(JarError::Api(format!(
            "no hay builds de {provider} para {version}"
        )));
    }
    let chosen = match build {
        Some(b) if !b.is_empty() => {
            let wanted: u64 = b
                .parse()
                .map_err(|_| JarError::Api(format!("build inválido: {b}")))?;
            builds
                .0
                .iter()
                .find(|x| x.id == wanted)
                .ok_or_else(|| JarError::Api(format!("build {wanted} no encontrado")))?
        }
        _ => builds.0.iter().max_by_key(|x| x.id).expect("no vacío"),
    };
    let download = chosen
        .downloads
        .get("server:default")
        .or_else(|| chosen.downloads.values().next())
        .ok_or_else(|| JarError::Api("el build no tiene descarga de servidor".into()))?;
    if download.url.is_empty() {
        return Err(JarError::Api("la descarga no tiene URL".into()));
    }
    let file_name = if download.name.is_empty() {
        jar_file_name(provider, version, &chosen.id.to_string())
    } else {
        download.name.clone()
    };
    Ok(JarDownload {
        url: download.url.clone(),
        file_name,
        sha256: download.checksums.sha256.clone(),
        sha1: None,
        size: download.size,
    })
}

#[derive(Deserialize)]
struct PurpurVersion {
    builds: PurpurBuilds,
}

#[derive(Deserialize)]
struct PurpurBuilds {
    latest: Option<String>,
    #[serde(default)]
    all: Vec<String>,
}

fn resolve_purpur_json(
    base: &str,
    version: &str,
    build: Option<&str>,
    text: &str,
) -> Result<JarDownload> {
    let parsed: PurpurVersion = serde_json::from_str(text)?;
    let chosen = match build {
        Some(b) if !b.is_empty() => {
            if parsed.builds.all.iter().any(|x| x == b) {
                b.to_string()
            } else {
                return Err(JarError::Api(format!("build {b} no encontrado en Purpur")));
            }
        }
        _ => parsed
            .builds
            .latest
            .or_else(|| parsed.builds.all.last().cloned())
            .ok_or_else(|| JarError::Api(format!("Purpur no tiene builds para {version}")))?,
    };
    Ok(JarDownload {
        url: format!("{base}/v2/purpur/{version}/{chosen}/download"),
        file_name: jar_file_name("purpur", version, &chosen),
        sha256: None,
        sha1: None,
        size: None,
    })
}

#[derive(Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoader,
}

#[derive(Deserialize)]
struct FabricLoader {
    version: String,
}

fn first_fabric_loader(text: &str) -> Result<String> {
    let entries: Vec<FabricLoaderEntry> = serde_json::from_str(text)?;
    entries
        .into_iter()
        .next()
        .map(|e| e.loader.version)
        .ok_or_else(|| JarError::Api("Fabric no devolvió loaders para esa versión".into()))
}

#[derive(Deserialize)]
struct FabricInstallerEntry {
    version: String,
}

fn first_fabric_installer(text: &str) -> Result<String> {
    let entries: Vec<FabricInstallerEntry> = serde_json::from_str(text)?;
    entries
        .into_iter()
        .next()
        .map(|e| e.version)
        .ok_or_else(|| JarError::Api("Fabric no devolvió versiones de instalador".into()))
}

#[derive(Deserialize)]
struct VanillaManifest {
    latest: VanillaLatest,
    versions: Vec<VanillaVersionRef>,
}

#[derive(Deserialize)]
struct VanillaLatest {
    release: String,
}

#[derive(Deserialize)]
struct VanillaVersionRef {
    id: String,
    url: String,
}

#[derive(Deserialize)]
struct VanillaDetail {
    downloads: VanillaDownloads,
}

#[derive(Deserialize)]
struct VanillaDownloads {
    server: VanillaServerDownload,
}

#[derive(Deserialize)]
struct VanillaServerDownload {
    url: String,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

fn resolve_vanilla_json(version: &str, text: &str) -> Result<JarDownload> {
    let detail: VanillaDetail = serde_json::from_str(text)?;
    Ok(JarDownload {
        url: detail.downloads.server.url,
        file_name: jar_file_name("vanilla", version, ""),
        sha256: None,
        sha1: detail.downloads.server.sha1,
        size: detail.downloads.server.size,
    })
}

/// Comprueba un contenido contra el hash esperado (sha256 o, si falta, sha1).
pub fn verify_download(download: &JarDownload, bytes: &[u8]) -> Result<()> {
    if let Some(expected) = &download.sha256 {
        if !sha256_matches(bytes, expected) {
            return Err(JarError::Checksum {
                expected: expected.clone(),
                actual: sha256_bytes(bytes),
            });
        }
    } else if let Some(expected) = &download.sha1 {
        if !sha1_matches(bytes, expected) {
            return Err(JarError::Checksum {
                expected: expected.clone(),
                actual: sha1_bytes(bytes),
            });
        }
    }
    Ok(())
}

/// Descarga el jar a `root/cache/jars`, verificando su hash si existe.
pub fn download_jar(download: &JarDownload, root: &Path) -> Result<PathBuf> {
    let dest = cache_path(root, &download.file_name);
    if dest.is_file() {
        let existing = fs::read(&dest)?;
        if verify_download(download, &existing).is_ok() {
            return Ok(dest);
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let agent = agent();
    let bytes = get_bytes(&agent, &download.url)?;
    verify_download(download, &bytes)?;
    let tmp = dest.with_extension("jar.part");
    fs::write(&tmp, &bytes)?;
    if dest.exists() {
        fs::remove_file(&dest)?;
    }
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

// ---------------------------------------------------------------------------
// Plugins en disco
// ---------------------------------------------------------------------------

pub fn plugins_dir(instance_dir: &Path) -> PathBuf {
    instance_dir.join("plugins")
}

pub fn disabled_file_name(active_file_name: &str, suffix: &str) -> String {
    format!("{active_file_name}.{suffix}")
}

/// Un archivo está activo si termina en `.jar`.
pub fn is_active(file_name: &str, suffix: &str) -> bool {
    file_name.ends_with(".jar") && !file_name.ends_with(&format!(".jar.{suffix}"))
}

/// Un archivo está desactivado si termina en `.jar.<sufijo>`.
pub fn is_disabled(file_name: &str, suffix: &str) -> bool {
    !suffix.is_empty() && file_name.ends_with(&format!(".jar.{suffix}"))
}

/// Nombre canónico activo (`Plugin.jar`) tanto si está activo como desactivado.
pub fn base_name(file_name: &str, suffix: &str) -> String {
    if is_disabled(file_name, suffix) {
        let cut = file_name.len() - suffix.len() - 1;
        file_name[..cut].to_string()
    } else {
        file_name.to_string()
    }
}

/// Nombre visible sin `.jar` ni sufijo de desactivado.
pub fn display_name(file_name: &str, suffix: &str) -> String {
    let base = base_name(file_name, suffix);
    base.strip_suffix(".jar").unwrap_or(&base).to_string()
}

/// Ruta destino al alternar `.jar` ↔ `.jar.<sufijo>`.
pub fn toggle_target(path: &Path, suffix: &str) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    if is_disabled(&name, suffix) {
        let base = base_name(&name, suffix);
        parent.join(base)
    } else if is_active(&name, suffix) {
        parent.join(disabled_file_name(&name, suffix))
    } else {
        path.to_path_buf()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginJar {
    pub path: PathBuf,
    pub file_name: String,
    pub name: String,
    pub active: bool,
    pub size: u64,
}

/// Lista los jars de una carpeta de plugins, activos y desactivados.
pub fn list_jars(dir: &Path, suffix: &str) -> std::io::Result<Vec<PluginJar>> {
    let mut out = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(meta) if meta.is_file() => meta,
            _ => continue,
        };
        let file_name = entry.file_name().to_string_lossy().to_string();
        let active = is_active(&file_name, suffix);
        if !active && !is_disabled(&file_name, suffix) {
            continue;
        }
        out.push(PluginJar {
            path,
            name: display_name(&file_name, suffix),
            file_name,
            active,
            size: meta.len(),
        });
    }
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
    Ok(out)
}

/// Alterna un plugin entre activo y desactivado renombrándolo en disco.
pub fn toggle(path: &Path, suffix: &str) -> std::io::Result<PathBuf> {
    let target = toggle_target(path, suffix);
    if target != path {
        fs::rename(path, &target)?;
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpmock::prelude::*;

    #[test]
    fn providers_include_the_five_official_ones() {
        let ids: Vec<_> = providers().iter().map(|p| p.id).collect();
        assert_eq!(ids, vec!["paper", "velocity", "purpur", "fabric", "vanilla"]);
        assert_eq!(provider("purpur").unwrap().label, "Purpur");
        assert!(provider("paper").unwrap().supports_plugins);
        assert!(!provider("fabric").unwrap().supports_plugins);
        assert!(provider("nope").is_none());
    }

    #[test]
    fn jar_file_names_follow_provider_conventions() {
        assert_eq!(jar_file_name("paper", "1.21.4", "232"), "paper-1.21.4-232.jar");
        assert_eq!(
            jar_file_name("velocity", "3.4.0", "566"),
            "velocity-3.4.0-566.jar"
        );
        assert_eq!(jar_file_name("purpur", "1.21.4", "2416"), "purpur-1.21.4-2416.jar");
        assert_eq!(
            jar_file_name("fabric", "1.21.4", "0.20.1"),
            "fabric-1.21.4-loader.0.20.1.jar"
        );
        assert_eq!(jar_file_name("fabric", "1.21.4", ""), "fabric-1.21.4.jar");
        assert_eq!(jar_file_name("vanilla", "1.21.4", "ignored"), "vanilla-1.21.4.jar");
    }

    #[test]
    fn cache_path_lives_under_root_cache_jars() {
        let root = Path::new("C:\\CubeDeck");
        assert_eq!(
            cache_path(root, "paper-1.21.4-232.jar"),
            Path::new("C:\\CubeDeck").join("cache").join("jars").join("paper-1.21.4-232.jar")
        );
    }

    #[test]
    fn sha256_and_sha1_verification() {
        let data = b"cubedeck";
        let digest = sha256_bytes(data);
        assert_eq!(digest.len(), 64);
        assert!(sha256_matches(data, &digest));
        assert!(sha256_matches(data, &digest.to_uppercase()));
        assert!(!sha256_matches(data, "deadbeef"));
        assert!(!sha256_matches(data, ""));
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(sha1_matches(data, &sha1_bytes(data)));
        assert!(!sha1_matches(data, "deadbeef"));
        assert_eq!(sha1_bytes(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn paper_resolution_picks_requested_or_latest_build() {
        let server = MockServer::start();
        let body = r#"[
            {"id":228,"channel":"STABLE","downloads":{"server:default":{"name":"paper-1.21.4-228.jar","checksums":{"sha256":"aaaa"},"size":10,"url":"https://cdn/paper-228.jar"}}},
            {"id":232,"channel":"STABLE","downloads":{"server:default":{"name":"paper-1.21.4-232.jar","checksums":{"sha256":"bbbb"},"size":20,"url":"https://cdn/paper-232.jar"}}}
        ]"#;
        server.mock(|when, then| {
            when.method(GET).path("/v3/projects/paper/versions/1.21.4/builds");
            then.status(200)
                .header("content-type", "application/json")
                .body(body);
        });
        let latest = resolve_download_from(&server.base_url(), "paper", "1.21.4", None).unwrap();
        assert_eq!(latest.url, "https://cdn/paper-232.jar");
        assert_eq!(latest.file_name, "paper-1.21.4-232.jar");
        assert_eq!(latest.sha256.as_deref(), Some("bbbb"));
        assert_eq!(latest.size, Some(20));

        let pinned = resolve_download_from(&server.base_url(), "paper", "1.21.4", Some("228")).unwrap();
        assert_eq!(pinned.url, "https://cdn/paper-228.jar");
        assert_eq!(pinned.sha256.as_deref(), Some("aaaa"));

        let missing = resolve_download_from(&server.base_url(), "paper", "1.21.4", Some("999"));
        assert!(missing.is_err());
    }

    #[test]
    fn purpur_fabric_and_vanilla_resolution_with_httpmock() {
        let server = MockServer::start();
        server.mock(|when, then| {
            when.method(GET).path("/v2/purpur/1.21.4");
            then.status(200)
                .header("content-type", "application/json")
                .body(r#"{"builds":{"latest":"2416","all":["2414","2415","2416"]}}"#);
        });
        let purpur = resolve_download_from(&server.base_url(), "purpur", "1.21.4", None).unwrap();
        assert_eq!(purpur.url, format!("{}/v2/purpur/1.21.4/2416/download", server.base_url()));
        assert_eq!(purpur.file_name, "purpur-1.21.4-2416.jar");

        server.mock(|when, then| {
            when.method(GET).path("/v2/versions/loader/1.21.4");
            then.status(200)
                .header("content-type", "application/json")
                .body(r#"[{"loader":{"version":"0.20.1","stable":true}}]"#);
        });
        server.mock(|when, then| {
            when.method(GET).path("/v2/versions/installer");
            then.status(200)
                .header("content-type", "application/json")
                .body(r#"[{"version":"1.1.0","stable":true}]"#);
        });
        let fabric = resolve_download_from(&server.base_url(), "fabric", "1.21.4", None).unwrap();
        assert_eq!(
            fabric.url,
            format!("{}/v2/versions/loader/1.21.4/0.20.1/1.1.0/server/jar", server.base_url())
        );
        assert_eq!(fabric.file_name, "fabric-1.21.4-loader.0.20.1.jar");

        server.mock(|when, then| {
            when.method(GET).path("/mc/game/version_manifest_v2.json");
            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"latest":{{"release":"1.21.4","snapshot":"25w01a"}},"versions":[{{"id":"1.21.4","url":"{}/v1/packages/1.21.4.json"}}]}}"#,
                    server.base_url()
                ));
        });
        server.mock(|when, then| {
            when.method(GET).path("/v1/packages/1.21.4.json");
            then.status(200).header("content-type", "application/json").body(
                r#"{"downloads":{"server":{"url":"https://cdn/vanilla-1.21.4.jar","sha1":"abc","size":42}}}"#,
            );
        });
        let vanilla = resolve_download_from(&server.base_url(), "vanilla", "1.21.4", None).unwrap();
        assert_eq!(vanilla.url, "https://cdn/vanilla-1.21.4.jar");
        assert_eq!(vanilla.sha1.as_deref(), Some("abc"));
        assert_eq!(vanilla.size, Some(42));
        assert_eq!(vanilla.file_name, "vanilla-1.21.4.jar");
    }

    #[test]
    fn download_writes_cache_file_and_rejects_bad_hash() {
        let server = MockServer::start();
        let payload = b"contenido-de-prueba-del-jar";
        let good_hash = sha256_bytes(payload);
        server.mock(|when, then| {
            when.method(GET).path("/good.jar");
            then.status(200).body(payload);
        });
        let dir = tempfile::tempdir().unwrap();
        let download = JarDownload {
            url: format!("{}/good.jar", server.base_url()),
            file_name: "paper-1.21.4-232.jar".into(),
            sha256: Some(good_hash.clone()),
            sha1: None,
            size: None,
        };
        let path = download_jar(&download, dir.path()).unwrap();
        assert_eq!(path, cache_path(dir.path(), "paper-1.21.4-232.jar"));
        assert_eq!(fs::read(&path).unwrap(), payload);

        let bad = JarDownload {
            sha256: Some("0000".into()),
            file_name: "bad.jar".into(),
            ..download.clone()
        };
        let err = download_jar(&bad, dir.path()).unwrap_err();
        assert!(matches!(err, JarError::Checksum { .. }));
        assert!(!cache_path(dir.path(), "bad.jar").exists());
        assert!(!cache_path(dir.path(), "bad.jar.part").exists());
    }

    #[test]
    fn plugin_name_helpers() {
        let suffix = "null";
        assert!(is_active("AuroraCore-1.4.2.jar", suffix));
        assert!(!is_active("AuroraCore-1.4.2.jar.null", suffix));
        assert!(is_disabled("AuroraCore-1.4.2.jar.null", suffix));
        assert!(!is_disabled("AuroraCore-1.4.2.jar", suffix));
        assert_eq!(base_name("AuroraCore-1.4.2.jar.null", suffix), "AuroraCore-1.4.2.jar");
        assert_eq!(base_name("AuroraCore-1.4.2.jar", suffix), "AuroraCore-1.4.2.jar");
        assert_eq!(display_name("AuroraCore-1.4.2.jar.null", suffix), "AuroraCore-1.4.2");
        assert_eq!(
            toggle_target(Path::new("plugins/AuroraCore.jar"), suffix),
            Path::new("plugins/AuroraCore.jar.null")
        );
        assert_eq!(
            toggle_target(Path::new("plugins/AuroraCore.jar.null"), suffix),
            Path::new("plugins/AuroraCore.jar")
        );
        assert_eq!(
            toggle_target(Path::new("plugins/notas.txt"), suffix),
            Path::new("plugins/notas.txt")
        );
    }

    #[test]
    fn toggle_renames_and_reverts_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = plugins_dir(dir.path());
        fs::create_dir_all(&plugins).unwrap();
        fs::write(plugins.join("AuroraCore-1.4.2.jar"), b"jar").unwrap();
        fs::write(plugins.join("LuckPerms-5.4.2.jar.null"), b"jar").unwrap();
        fs::write(plugins.join("notas.txt"), b"txt").unwrap();

        let listed = list_jars(&plugins, "null").unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].name, "AuroraCore-1.4.2");
        assert!(listed[0].active);
        assert_eq!(listed[1].name, "LuckPerms-5.4.2");
        assert!(!listed[1].active);

        let original = plugins.join("AuroraCore-1.4.2.jar");
        let disabled = toggle(&original, "null").unwrap();
        assert_eq!(disabled, plugins.join("AuroraCore-1.4.2.jar.null"));
        assert!(!original.exists());
        assert!(disabled.exists());

        let listed = list_jars(&plugins, "null").unwrap();
        assert!(listed.iter().all(|p| !p.active));

        let reverted = toggle(&disabled, "null").unwrap();
        assert_eq!(reverted, original);
        assert!(original.exists());
        assert!(!disabled.exists());

        let listed = list_jars(&plugins, "null").unwrap();
        assert!(listed.iter().find(|p| p.name == "AuroraCore-1.4.2").unwrap().active);

        let missing = list_jars(&plugins.join("no-existe"), "null").unwrap();
        assert!(missing.is_empty());
    }
}
