# CubeDeck

Launcher local de servidores de Minecraft escrito en Rust con interfaz nativa
GPUI. Gestiona proyectos, instancias, consolas en vivo, archivos, plugins,
backups, programaciones, despliegues y un editor de configuración validado.

## Stack

| Pieza | Crate |
| --- | --- |
| Interfaz | `gpui` + `gpui_platform` 0.3 (ventana propia sin decoración del sistema) |
| Persistencia | `rusqlite` con SQLite embebido (`bundled`) |
| Descargas | `ureq` + rustls, verificación SHA-256 / SHA-1 |
| Serialización | `serde`, `serde_json`, `serde_yaml`, `toml` |
| Procesos | `std::process::Command` + hilos + `mpsc` |
| Backups | `walkdir` + `zip` |
| Métricas | `sysinfo` por PID |

## Estructura

```
cubedeck/
  crates/
    model/   dominio puro: State, Instance, Project, Settings, Board
    store/   SQLite en <raiz>/cubedeck.db con migraciones idempotentes
    mc/      server.properties, Java por versión, argumentos, líneas de log
    proc/    comando Java, lector de consola en hilo, cierre limpio
    jars/    proveedores oficiales, descarga verificada, plugins en disco
    cfg/     detección de formato y validación con línea de error
    app/     estado de la aplicación e interfaz GPUI (binario `cubedeck`)
  docs/DESIGN.md   tokens visuales y cromo (referencia: cubedeck.pen)
```

Regla de dependencias: `model` no tiene IO; el resto sólo comparte `model`
(además de `proc` → `mc` para reutilizar la clasificación de líneas).

## Compilar y ejecutar

Requiere Rust estable con el toolchain MSVC en Windows.

```powershell
cargo run -p app
cargo test --workspace
```

El binario queda en `target/debug/cubedeck.exe`.

## Primer arranque

Sin carpeta raíz configurada, CubeDeck muestra una puerta que bloquea el resto
de la aplicación. Al elegirla se crea `<raiz>/cubedeck.db` y se recuerda en
`%APPDATA%\CubeDeck\prefs.txt` (claves `root`, `java`, `deploy`,
`console_autoscroll`, `editor_font_size`, `ui_scale`).

Dentro de la carpeta raíz viven:

- `instances/<slug>/` — instancias sueltas
- `projects/<slug>/<instancia>/` — instancias dentro de un proyecto
- `cache/jars/` — jars compartidos
- `library/<proyecto>/` — biblioteca de plugins compartida por proyecto
- `backups/<instancia>/` — zips de backup
- `logs/` — sesiones exportadas del log unificado
- `schedules.json` — programaciones por instancia

## Qué incluye

- **Cromo**: barra de título 40 pt, pestañas 44 pt, sub-pestañas 38 pt, barra de
  estado 28 pt; paleta papel, tinta, navy y rojo de `docs/DESIGN.md`.
- **Inicio**: proyectos, instancias sueltas con encendido en fila, preflight,
  próximas tareas, último despliegue, acciones rápidas y actividad reciente.
- **Proyecto**: tarjetas de instancia, biblioteca de jars, consolas
  unificadas, plugins del proyecto con sincronización, backups, red,
  actividad y ajustes.
- **Instancia**: Resumen (CPU/RAM/disco/jugadores, gráfica, consola en vivo),
  Consola (entrada de comandos), Archivos (abrir, renombrar, borrar, subir,
  filtro, nuevas carpetas), Plugins (`.jar` ↔ `.jar.<sufijo>`), Backups
  (crear/restaurar/borrar zip), Programaciones (reinicios y backups por hora y
  días), Red (puerto y comprobación), Arranque (comando exacto y entorno) y
  Actividad (eventos de SQLite).
- **Editor**: `config.yml` por instancia y configs de plugins, con resaltado
  básico y validación `cfg` al guardar (un YAML roto muestra la línea y no se
  escribe). Atajos Ctrl+S y Ctrl+V.
- **Logs**: consolas y eventos mezclados, filtros por instancia, gravedad y
  texto, errores agrupados y exportación de sesión.
- **Ajustes**: Apariencia (tema Papel/Noche, escala de interfaz 80–160 %,
  tamaño de texto 85–150 %), Almacenamiento (raíz, avisos de borrado, backup
  antes de desplegar, borrar jar original), Java (detección automática, añadir
  `java.exe` a mano, instancias que usa cada JDK, límite de memoria), Instancias,
  Plugins, Editor (validación en vivo, guardado automático, LF/CRLF, tamaño de
  letra), Despliegue, Consola (autoscroll, vista dividida por defecto, búfer de
  líneas, guardar sesión al detener) y Actualizaciones (comprobar al abrir,
  canal). Persisten en SQLite y `prefs.txt`.
- **Extras de Pencil**: diagnóstico y recuperación de instancias caídas
  (causa probable, stacktrace, reintentar), editor de arranque (Java, flags,
  memoria, puerto, max-players, online-mode) con vista previa del comando,
  consola con vista dividida e historial (↑/↓), asignar puerto libre y tabla de
  puertos en Red, backup automático antes de desplegar con retención de copias,
  y reinicios programados que se posponen si hay jugadores en línea.
- **Despliegue y cierre**: copia una instancia a los destinos configurados y
  registra el evento; avisos de preflight antes de arrancar (EULA, jar, puerto,
  Java); estado `Crashed` con log de caída si el proceso muere sin pedirlo;
  confirmación al cerrar con instancias vivas.

## Notas

- Los jars se verifican con SHA-256 cuando la API lo ofrece (Fill/Paper y
  Velocity) o SHA-1 (Vanilla). Purpur y Fabric no publican checksum en sus
  endpoints de descarga.
- Las vistas de instancia y proyecto se actualizan con un sondeo de 150 ms
  sobre canales `mpsc` (sin runtime async).
- Las fuentes Archivo, IBM Plex Sans e IBM Plex Mono se empaquetan en
  `crates/app/assets/fonts`.
