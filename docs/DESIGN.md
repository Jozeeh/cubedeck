# CubeDeck — sistema de diseño

Referencia visual: `C:\Users\ja314\OneDrive\Documentos\Pencil-Projects\cubedeck.pen`
(23 pantallas + cromo compartido + especificaciones por pantalla).

## Tokens

### Superficie (tema papel)

| Token | Hex | Uso |
| --- | --- | --- |
| `paper` | `#E9EEF3` | fondo de la ventana y del cuerpo |
| `paper-2` | `#DCE3EA` | barra de título, pestañas, barra de estado y rail lateral |
| `paper-3` | `#F8FAFC` | tarjetas, campos, chips y paneles elevados |
| `rule` | `#AEB9C4` | bordes fuertes, separadores, iconos apagados |
| `rule-soft` | `#C7D1DA` | bordes suaves y divisores internos |

### Tinta

| Token | Hex | Uso |
| --- | --- | --- |
| `ink` | `#1B1B1B` | títulos y texto principal |
| `ink-soft` | `#333B42` | texto secundario y cuerpo |
| `mute` | `#5F6B75` | etiquetas, metadatos y texto apagado |

### Acento y estados

| Token | Hex | Uso |
| --- | --- | --- |
| `navy` | `#1F4A70` | acento principal, botones primarios, foco, enlaces |
| `red` | `#DC2634` | errores, alertas y marca |
| `ok-bg` | `#E2EAF1` | fondo de estado correcto |
| `err-bg` | `#FBE6E8` | fondo de estado de error |
| `warn-bg` | `#F0F3F6` | fondo de aviso |

### Consola

| Token | Hex | Uso |
| --- | --- | --- |
| `console` | `#12161A` | fondo de la consola |
| `console-head` | `#1B2229` | cabecera de la consola |
| `console-rule` | `#2C343C` | divisores de la consola |
| `console-ink` | `#E6EBF0` | texto de la consola |

### Tipografía

| Rol | Familia | Tamaños |
| --- | --- | --- |
| Display | Archivo | títulos de pantalla 26–32 pt (700), cabeceras de tarjeta 13–15 pt (600) |
| Sans | IBM Plex Sans | cuerpo 9–11 pt, botones 10–11 pt (600) |
| Mono | IBM Plex Mono | etiquetas 8–9 pt (mayúsculas, tracking amplio), metadatos y consola 8–10 pt |

## Cromo de ventana (1440 × 900 de referencia, mínimo 1280 × 800)

Sin decoración del sistema (`decorations = false`); todo el cromo se dibuja dentro.

| Franja | Alto | Fondo | Contenido |
| --- | --- | --- | --- |
| Barra de título | 40 pt | `paper-2` | marca CubeDeck (glifo navy 13 pt + nombre 13 pt/600), separador `/`, migas en mono 10.5 pt; a la derecha: buscador 186×24 pt (`paper-3`), campana, engranaje, divisor 1×18, minimizar / maximizar / cerrar |
| Pestañas | 44 pt | `paper-2` | pestañas con icono 13 pt, texto 11 pt, cerrar 11 pt; activa con fondo `paper` y texto `ink` 600; inactiva transparente y texto `mute`; botón `+`, pista de atajos `⌘1 … ⌘6` y selector de diseño al final |
| Cuerpo | resto | `paper` | vista activa; margen lateral 28 pt; rail lateral de 300 pt en Inicio |
| Barra de estado | 28 pt | `paper-2` | texto mono 8.5 pt en mayúsculas; izquierda en `navy`, derecha en `mute` |

### Pestañas raíz

Inicio, proyecto, instancia, `config.yml`, `logs`, `plugins`. La primera es fija.
Las vistas de instancia llevan una fila de sub-pestañas de 38 pt: Resumen, Consola,
Archivos, Plugins, Backups, Programaciones, Red, Arranque, Actividad. La sub-pestaña
activa se marca con texto `navy` 600 y una regla inferior de 2 pt.

### Piezas recurrentes

- **Botón primario**: fondo `navy`, texto `paper-3` 10.5 pt/600, radio 4 pt, alto 32 pt.
- **Botón secundario**: fondo `paper-3`, borde `rule`, texto `ink` 10.5 pt/600, radio 4 pt.
- **Tarjeta**: fondo `paper-3`, borde `rule`, radio 6 pt, relleno 16–18 pt.
- **Etiqueta de sección**: mono 8 pt mayúsculas, color `mute`, con tracking de 1 pt.
- **Chip**: borde `rule-soft`, radio 3 pt, mono 7.5–8 pt.
- **Panel de consola**: fondo `console`, cabecera `console-head` con título `EN VIVO` en mono 8 pt, texto `console-ink` mono 8.5 pt; niveles INFO/WARN/ERROR coloreados.
- **Acento de tarjeta activa**: borde `navy` de 1.5 pt y tirador superior de 3 pt.

## Puerta de carpeta raíz

Cuando no hay carpeta raíz configurada solo se muestra la puerta: título, explicación,
selector de carpeta y confirmación. Ninguna otra vista es accesible hasta elegirla.
La elección se guarda en `prefs.txt` (`%APPDATA%\CubeDeck\prefs.txt`) con las claves
`root` y `java`, además de en SQLite.

## Distribución de Inicio

Rail lateral derecho de 300 pt (`paper-2`) con acciones rápidas, actividad reciente y
consejo. Columna principal: cabecera con título y acciones; rejilla de proyectos;
lista de instancias sueltas con encendido en fila; tres tarjetas de resumen
(preflight, próximas tareas, último despliegue).
