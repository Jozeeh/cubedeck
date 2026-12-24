//! Vista de instancia: cabecera y nueve sub-pestañas (Resumen, Consola,
//! Archivos, Plugins, Backups, Programaciones, Red, Arranque y Actividad).

use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::{Local, TimeZone};
use gpui::prelude::*;
use gpui::{div, AnyElement, ClickEvent, Context, Div, ExternalPaths, FontWeight, SharedString, Window};

use super::home::{kind_version, provider_label};
use super::project::level_color;
use super::widgets::*;
use super::*;
use crate::schedule::{self, ScheduleKind};
use crate::state::format_bytes;
use crate::theme::*;
use model::State;

/// Causa probable de una caída a partir de la última línea de error.
fn diagnose_crash(last_error: &str) -> (&'static str, &'static str) {
    let l = last_error.to_ascii_lowercase();
    if l.contains("outofmemory") {
        (
            "Memoria insuficiente (OutOfMemoryError)",
            "El servidor agotó el heap. Sube la memoria en Arranque o reduce view-distance, entidades o mods.",
        )
    } else if l.contains("unsupportedclassversion") {
        (
            "Java incompatible",
            "El jar necesita una versión mayor de Java. Cambia el Java en Arranque o en Ajustes › Java.",
        )
    } else if l.contains("address already in use") || l.contains("failed to bind") {
        (
            "Puerto ocupado",
            "Otro proceso usa el puerto. Asígnale otro en la pestaña Red o detén la instancia que lo ocupa.",
        )
    } else if l.contains("unable to access jarfile") {
        (
            "Falta el jar del servidor",
            "El archivo jar no está en la carpeta de la instancia. Revisa el nombre del jar en Arranque.",
        )
    } else if l.contains("classnotfound") || l.contains("noclassdeffound") {
        (
            "Falta una dependencia o plugin",
            "Un plugin no encontró una clase o librería. Revisa la pestaña Plugins y la consola.",
        )
    } else if l.contains("eula") {
        (
            "EULA no aceptado",
            "Acepta el EULA de Mojang en eula.txt o desde el asistente de nueva instancia.",
        )
    } else {
        (
            "El proceso terminó con error",
            "Revisa las últimas líneas de la consola para localizar la causa y vuelve a intentarlo.",
        )
    }
}

fn open_with_os(path: &Path, is_dir: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = if is_dir {
            let mut c = Command::new("explorer");
            c.arg(path);
            c
        } else {
            let mut c = Command::new("cmd");
            c.args(["/C", "start", "", &path.to_string_lossy()]);
            c
        };
        let _ = cmd.creation_flags(0x0800_0000).spawn();
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = Command::new(opener).arg(path).spawn();
    }
}

fn file_icon(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "▸";
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".jar") {
        "◈"
    } else if lower.ends_with(".yml") || lower.ends_with(".yaml") {
        "≡"
    } else if lower.ends_with(".json") || lower.ends_with(".toml") {
        "{}"
    } else if lower.ends_with(".properties") || lower.ends_with(".txt") || lower.ends_with(".log") {
        "▤"
    } else if lower.ends_with(".db") || lower.ends_with(".sqlite") {
        "▦"
    } else {
        "·"
    }
}

fn modified_label(meta: &fs::Metadata) -> String {
    meta.modified()
        .ok()
        .map(|t| {
            let dt: chrono::DateTime<Local> = t.into();
            dt.format("%d/%m %H:%M").to_string()
        })
        .unwrap_or_default()
}

impl CubeDeck {
    pub fn view_instance(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(inst) = self.state.board.find_instance(id).cloned() else {
            return div().flex().flex_col().flex_1().items_center().justify_center().child(empty_state(
                "Instancia no encontrada",
                "Vuelve a Inicio para elegir otra instancia.",
            ));
        };
        let subtabs = self.inst_sub_bar(&inst, cx);
        let content: AnyElement = match self.inst_sub {
            InstSub::Resumen => self.instance_summary_view(&inst, window, cx),
            InstSub::Consola => self.instance_console_view(&inst, cx),
            InstSub::Archivos => self.instance_files_view(&inst, cx),
            InstSub::Plugins => self.instance_plugins_view(&inst, window, cx),
            InstSub::Backups => self.instance_backups_view(&inst, window, cx),
            InstSub::Programaciones => self.instance_schedules_view(&inst, cx),
            InstSub::Red => self.instance_network_view(&inst, cx),
            InstSub::Arranque => self.instance_launch_view(&inst, cx),
            InstSub::Actividad => self.instance_activity_view(&inst, cx),
        };
        let _ = window;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(subtabs)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .px(px(PAD_X))
                    .pt(px(12.))
                    .pb(px(14.))
                    .overflow_hidden()
                    .child(content),
            )
    }

    fn inst_sub_bar(&self, inst: &model::Instance, cx: &mut Context<Self>) -> Div {
        let tabs: Vec<AnyElement> = INST_SUBS
            .into_iter()
            .map(|(sub, label)| {
                let active = self.inst_sub == sub;
                div()
                    .id(SharedString::from(format!("inst-sub-{label}")))
                    .flex()
                    .items_center()
                    .h_full()
                    .px(px(12.))
                    .border_b(px(2.))
                    .border_color(if active { navy() } else { rgba(0x00000000) })
                    .text_size(fs(10.))
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_color(if active { navy() } else { mute() })
                    .cursor_pointer()
                    .hover(|s| s.text_color(ink()))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.inst_sub = sub;
                        if sub != InstSub::Arranque {
                            this.launch_for = None;
                        }
                        if sub == InstSub::Consola {
                            this.focus_field = Some(Field::ConsoleInput);
                            window.focus(&this.focus, cx);
                        } else {
                            this.focus_field = None;
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let info = format!(
            "{} {} · :{} · {}",
            provider_label(inst),
            ops::version_from_jar(&inst.jar).unwrap_or_else(|| "—".into()),
            inst.port,
            inst.state.label().to_uppercase()
        );
        div()
            .flex()
            .items_center()
            .flex_none()
            .w_full()
            .h(px(SUBTABS_H))
            .px(px(PAD_X))
            .bg(paper())
            .border_b_1()
            .border_color(rule_soft())
            .child(div().flex().items_center().h_full().children(tabs))
            .child(div().flex_1())
            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(info))
    }

    fn inst_header(&self, inst: &model::Instance, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        let id = inst.id;
        let project = self.state.board.find_project_opt(inst.project);
        let project_name = project.map(|p| p.name.clone()).unwrap_or_else(|| "sin proyecto".to_string());
        let eyebrow_text = format!(
            "INSTANCIA · {} {} · PROYECTO {}",
            provider_label(inst).to_uppercase(),
            ops::version_from_jar(&inst.jar).unwrap_or_else(|| "SIN JAR".into()),
            project_name
        );
        let busy = self.state.running.contains_key(&id) || matches!(inst.state, State::Starting | State::Stopping);
        let running = self.state.running.contains_key(&id);
        let download = self.state.downloads.get(&id).cloned();
        let toggle_label = if busy { "■ Detener" } else { "▶ Iniciar" };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .min_w(px(0.))
                    .flex_1()
                    .child(eyebrow(eyebrow_text, navy()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(DISPLAY)
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(fs(24.))
                                    .text_color(ink())
                                    .child(inst.name.clone()),
                            )
                            .child(pill(inst.state.label().to_uppercase(), if running { ok_bg() } else if inst.state == State::Crashed { err_bg() } else { warn_bg() }, if running { navy() } else if inst.state == State::Crashed { red() } else { mute() }))
                            .when(download.is_some(), |d| {
                                d.child(pill(
                                    format!("DESCARGANDO {}", download.clone().unwrap_or_default().to_uppercase()),
                                    warn_bg(),
                                    amber(),
                                ))
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "inst-open-console",
                        "▤ Consola",
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_instance(id, InstSub::Consola, window, cx);
                        }),
                    ))
                    .child(btn_secondary(
                        "inst-restart",
                        "↻ Reiniciar",
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.restart_instance(id, window, cx);
                        }),
                    ))
                    .child(
                        if busy {
                            btn_secondary(
                                SharedString::from("inst-toggle"),
                                if inst.state == State::Stopping { "■ Deteniendo…" } else { toggle_label },
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.toggle_instance(id, window, cx);
                                }),
                            )
                        } else {
                            btn_primary(
                                "inst-toggle",
                                toggle_label,
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.toggle_instance(id, window, cx);
                                }),
                            )
                        },
                    ),
            )
    }

    // -----------------------------------------------------------------
    // Resumen
    // -----------------------------------------------------------------

    fn instance_summary_view(&mut self, inst: &model::Instance, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::resolve_dir(&root, &inst.dir);
        self.state.request_disk_usage(id);
        let cores = self.state.sys.cpus().len().max(1) as f32;
        let running = self.state.running.get(&id);
        let cpu_text = match running {
            Some(r) if r.ready || r.cpu > 0.0 => format!("{:.0} %", (r.cpu / cores).clamp(0.0, 100.0)),
            _ if running.is_some() => "—".to_string(),
            _ => "—".to_string(),
        };
        let mem_text = match running {
            Some(r) if r.memory_bytes > 0 => format_bytes(r.memory_bytes),
            _ => "—".to_string(),
        };
        let mem_sub = match running {
            Some(r) if r.memory_bytes > 0 => format!(
                "de {} MB · {:.0} %",
                inst.memory_mb,
                (r.memory_bytes as f64 / (inst.memory_mb as f64 * 1024.0 * 1024.0)) * 100.0
            ),
            _ => format!("de {} MB asignada", inst.memory_mb),
        };
        let disk = self.state.disk_usage.get(&id).copied();
        let players = running.map(|r| r.players.clone()).unwrap_or_default();

        let metric_card = |label: &str, glyph_str: &'static str, value: String, sub: String| -> Div {
            card_pad()
                .flex_1()
                .min_w(px(150.))
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(label_section(label))
                        .child(glyph(glyph_str, navy(), 12.)),
                )
                .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(fs(19.)).text_color(ink()).child(value))
                .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(sub))
        };

        let metrics = div()
            .flex()
            .flex_row()
            .gap_3()
            .w_full()
            .child(metric_card("CPU", "◉", cpu_text, format!("{cores:.0} núcleos")))
            .child(metric_card("MEMORIA", "▦", mem_text, mem_sub))
            .child(metric_card("DISCO", "▤", disk.map(format_bytes).unwrap_or_else(|| "…".into()), "carpeta de la instancia".to_string()))
            .child(metric_card(
                "JUGADORES",
                "♟",
                format!("{}", players.len()),
                format!("de 20 · {}", if players.is_empty() { "sin conexiones" } else { "en línea" }),
            ));

        // Gráfica de CPU
        let history: Vec<f32> = running
            .map(|r| r.cpu_history.iter().rev().take(48).rev().map(|v| (v / cores).clamp(0.0, 100.0)).collect())
            .unwrap_or_default();
        let max_val = history.iter().cloned().fold(0.0f32, f32::max);
        let avg = if history.is_empty() { 0.0 } else { history.iter().sum::<f32>() / history.len() as f32 };
        let current = history.last().cloned().unwrap_or(0.0);
        let bars: Vec<Div> = if history.is_empty() {
            vec![div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child("Sin muestras de CPU todavía. Arranca la instancia para ver la gráfica.")]
        } else {
            history
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let h = 4.0 + (v / 100.0).clamp(0.0, 1.0) * 44.0;
                    let recent = i + 6 >= history.len();
                    div()
                        .flex_none()
                        .w(px(7.))
                        .h(px(h))
                        .rounded_t(px(1.))
                        .bg(if recent { navy() } else { rule() })
                })
                .collect()
        };
        let chart = card_pad()
            .w_full()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section("CPU · ÚLTIMOS 30 MINUTOS"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(8.)).h(px(8.)).rounded(px(1.)).bg(rule()))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(format!("media {avg:.0} %")))
                            .child(div().w(px(8.)).h(px(8.)).rounded(px(1.)).bg(navy()))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(format!("ahora {current:.0} % · máx {max_val:.0} %"))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(3.))
                    .h(px(52.))
                    .w_full()
                    .overflow_hidden()
                    .children(bars),
            );

        // Consola en vivo (últimas 16 líneas)
        let lines: Vec<&crate::state::LogLine> = self
            .state
            .log
            .iter()
            .filter(|l| l.instance_id == Some(id) && !l.message.starts_with("Backup") )
            .collect();
        let skip = lines.len().saturating_sub(16);
        let preview_lines: Vec<Div> = lines[skip..]
            .iter()
            .map(|l| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_none().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(l.stamp.clone()))
                    .child(div().flex_none().w(px(34.)).font_family(MONO).text_size(fs(8.)).text_color(level_color(l.level)).child(l.level.label()))
                    .child(div().flex_1().font_family(MONO).text_size(fs(8.)).text_color(level_color(l.level)).child(l.message.clone()))
            })
            .collect();
        let console_preview = console_panel()
            .flex_1()
            .min_w(px(0.))
            .h(px(360.))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(28.))
                    .px(px(12.))
                    .bg(console_head())
                    .border_b_1()
                    .border_color(console_rule())
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(console_info()).child("● consola en vivo"))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(format!("últimas {}", preview_lines.len()))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .min_h(px(0.))
                    .px(px(10.))
                    .py(px(8.))
                    .overflow_hidden()
                    .when(preview_lines.is_empty(), |d| {
                        d.child(div().font_family(MONO).text_size(fs(8.5)).text_color(console_dim()).child("Sin salida. Enciende la instancia para ver su consola aquí."))
                    })
                    .children(preview_lines),
            );

        // Columna derecha
        let java_path = self.state.java_for(inst);
        let java_name = Path::new(&java_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or(java_path.clone());
        let plugin_count = jars::list_jars(&jars::plugins_dir(&dir), &self.state.board.settings.disable_suffix_plugin)
            .map(|v| v.len())
            .unwrap_or(0);
        let mut plugin_line = format!("{plugin_count} activos");
        if inst.state == State::Crashed {
            plugin_line = format!("{plugin_count} · revisa la caída");
        }
        let info_rows = vec![
            kv_row("Dirección", format!("127.0.0.1:{}", inst.port)),
            kv_row("Java", java_name),
            kv_row("Jar", if inst.jar.is_empty() { "descargando…".to_string() } else { inst.jar.clone() }),
            kv_row("Plugins", plugin_line),
            kv_row("Carpeta", inst.dir.clone()),
        ];
        let info_card = card_pad()
            .w(px(260.))
            .flex_none()
            .gap_2()
            .child(label_section("INFORMACIÓN"))
            .children(info_rows);

        let player_rows: Vec<Div> = players
            .iter()
            .map(|(name, joined)| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py(px(3.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(20.))
                            .h(px(20.))
                            .rounded(px(4.))
                            .bg(ok_bg())
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(navy())
                            .child(name.chars().next().unwrap_or('?').to_uppercase().to_string()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(1.))
                            .child(div().text_size(fs(9.5)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(name.clone()))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(mute())
                                    .child(format!("conectado {} · ping —", crate::state::stamp_for(*joined))),
                            ),
                    )
            })
            .collect();
        let players_card = card_pad()
            .w(px(260.))
            .flex_none()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section(format!("JUGADORES · {}", players.len())))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("se detectan en la consola")),
            )
            .when(player_rows.is_empty(), |d| {
                d.child(div().py(px(4.)).text_size(fs(9.)).text_color(mute()).child("Ningún jugador conectado."))
            })
            .children(player_rows);

        let recent_events: Vec<&crate::state::Event> = self
            .state
            .events
            .iter()
            .filter(|e| e.instance_id == Some(id))
            .take(4)
            .collect();
        let event_rows: Vec<Div> = recent_events
            .iter()
            .map(|ev| {
                let color = match crate::state::level_for_kind(&ev.kind) {
                    mc::Level::Error => red(),
                    mc::Level::Warn => amber(),
                    _ => navy(),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .py(px(2.))
                    .child(div().flex_none().font_family(MONO).text_size(fs(7.5)).text_color(mute()).w(px(46.)).child(crate::state::stamp_for(ev.at)))
                    .child(dot(color))
                    .child(div().text_size(fs(9.)).text_color(ink_soft()).flex_1().child(ev.message.clone()))
            })
            .collect();
        let activity_card = card_pad()
            .w(px(260.))
            .flex_none()
            .gap_1()
            .child(label_section("ACTIVIDAD"))
            .when(event_rows.is_empty(), |d| {
                d.child(div().py(px(4.)).text_size(fs(9.)).text_color(mute()).child("Sin eventos para esta instancia."))
            })
            .children(event_rows);

        let side = div().flex().flex_col().gap_3().w(px(260.)).flex_none().child(info_card).child(players_card).child(activity_card);
        let _ = cx;
        // ---- Error y recuperación ----
        let crash_card: AnyElement = if inst.state == State::Crashed {
            let mut recent: Vec<&crate::state::LogLine> = self
                .state
                .log
                .iter()
                .filter(|l| l.instance_id == Some(id))
                .rev()
                .take(10)
                .collect();
            recent.reverse();
            let last_error = self
                .state
                .log
                .iter()
                .rev()
                .find(|l| l.instance_id == Some(id) && l.level == mc::Level::Error)
                .map(|l| l.message.clone());
            let (cause_title, cause_body) = diagnose_crash(last_error.as_deref().unwrap_or(""));
            let stack_text = recent
                .iter()
                .map(|l| format!("{} {} {}", l.stamp, l.level.label(), l.message))
                .collect::<Vec<_>>()
                .join("\n");
            let log_lines: Vec<Div> = recent
                .iter()
                .map(|l| {
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(div().flex_none().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(l.stamp.clone()))
                        .child(div().flex_none().w(px(36.)).font_family(MONO).text_size(fs(8.)).text_color(level_color(l.level)).child(l.level.label()))
                        .child(div().flex_1().font_family(MONO).text_size(fs(8.)).text_color(level_color(l.level)).child(l.message.clone()))
                })
                .collect();
            card_pad()
                .w_full()
                .gap_2()
                .border_color(red())
                .when(true, |d| d.border_2())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(eyebrow("ERROR Y RECUPERACIÓN · ÚLTIMO LOG", red()))
                        .child(pill("CAÍDA", err_bg(), red())),
                )
                .child(
                    div()
                        .font_family(DISPLAY)
                        .font_weight(FontWeight::BOLD)
                        .text_size(fs(15.))
                        .text_color(ink())
                        .child(cause_title),
                )
                .child(div().text_size(fs(10.)).text_color(ink_soft()).child(cause_body))
                .when(!recent.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .w_full()
                            .p(px(10.))
                            .rounded(px(4.))
                            .bg(console_bg())
                            .border_1()
                            .border_color(console_rule())
                            .overflow_hidden()
                            .children(log_lines),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(btn_primary(
                            "crash-retry",
                            "▶ Reintentar arranque",
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                let outcome = this.state.try_start(id, true);
                                this.apply_start_outcome(outcome, window, cx);
                            }),
                        ))
                        .child(btn_secondary(
                            "crash-console",
                            "▤ Ver consola",
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_instance(id, InstSub::Consola, window, cx);
                            }),
                        ))
                        .child(btn_secondary(
                            "crash-mark-stopped",
                            "■ Marcar detenida",
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.state.stop_instance(id, false);
                                this.state.toast_ok("Instancia marcada como detenida");
                                cx.notify();
                            }),
                        ))
                        .child(btn_secondary(
                            "crash-copy",
                            "⧉ Copiar stacktrace",
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(stack_text.clone()));
                                this.state.toast_ok("Stacktrace copiado al portapapeles");
                                cx.notify();
                            })),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let header = self.inst_header(inst, window, cx);
        div()
            .id("inst-summary-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .child(header)
            .child(crash_card)
            .child(metrics)
            .child(chart)
            .child(div().flex().flex_row().gap_3().w_full().items_start().child(console_preview).child(side))
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Consola
    // -----------------------------------------------------------------

    fn console_input_box(&self, field: Field, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.focus_field(&field);
        let buf = self.inputs.get(&field).cloned().unwrap_or_default();
        let value = buf.text;
        let empty = value.is_empty();
        let caret_visible = focused && self.caret_on;
        let is_secondary = field == Field::ConsoleInput2;
        let focus_field = field.clone();
        let mut content = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap();
        if empty {
            if caret_visible {
                content = content.child(caret_bar(console_ink()));
            }
            content = content.child(div().flex_none().text_color(console_dim()).child("escribe un comando…"));
        } else if focused {
            let (before, after) = caret_split(&value, buf.cursor);
            if !before.is_empty() {
                content = content.child(div().flex_none().text_color(console_ink()).child(before));
            }
            if caret_visible {
                content = content.child(caret_bar(console_ink()));
            }
            if !after.is_empty() {
                content = content.child(div().flex_none().text_color(console_ink()).child(after));
            }
        } else {
            content = content.child(div().flex_none().text_color(console_ink()).child(value));
        }
        div()
            .id(if is_secondary { "inst-console-input-2" } else { "inst-console-input" })
            .flex()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w(px(0.))
            .h(px(28.))
            .px(px(10.))
            .rounded(px(3.))
            .bg(console_head())
            .border_1()
            .border_color(if focused { gpui::rgb(0x4F7BA6) } else { console_rule() })
            .font_family(MONO)
            .text_size(fs(9.))
            .cursor_text()
            .child(content)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.focus_input(focus_field.clone(), window, cx);
            }))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn console_panel_for(
        &mut self,
        inst: &model::Instance,
        field: Field,
        scroll_id: &'static str,
        scroll: ScrollHandle,
        is_secondary: bool,
        header_extra: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = inst.id;
        let lines: Vec<&crate::state::LogLine> = self
            .state
            .log
            .iter()
            .filter(|l| l.instance_id == Some(id))
            .collect();
        let start = lines.len().saturating_sub(400);
        let line_els: Vec<Div> = lines[start..]
            .iter()
            .map(|l| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_none().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(l.stamp.clone()))
                    .child(div().flex_none().w(px(38.)).font_family(MONO).text_size(fs(8.)).text_color(level_color(l.level)).child(l.level.label()))
                    .child(div().flex_1().min_w(px(0.)).font_family(MONO).text_size(fs(8.5)).text_color(level_color(l.level)).child(l.message.clone()))
            })
            .collect();
        let running = self.state.running.contains_key(&id);
        let state_text = if running {
            "EN VIVO".to_string()
        } else {
            inst.state.label().to_uppercase()
        };
        let input_box = self.console_input_box(field.clone(), cx);
        let focused_panel = self.focus_field(&field)
            || (!is_secondary
                && self.focus_field != Some(Field::ConsoleInput2)
                && !self.console_split);
        let send_button = if is_secondary {
            div()
                .id("inst-console-send-2")
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .h(px(28.))
                .px(px(12.))
                .rounded(px(3.))
                .bg(navy())
                .text_color(paper3())
                .font_family(MONO)
                .text_size(fs(8.5))
                .cursor_pointer()
                .hover(|s| s.bg(navy_hover()))
                .child("Enviar ↵")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send_console_input2(window, cx)))
        } else {
            div()
                .id("inst-console-send")
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .h(px(28.))
                .px(px(12.))
                .rounded(px(3.))
                .bg(navy())
                .text_color(paper3())
                .font_family(MONO)
                .text_size(fs(8.5))
                .cursor_pointer()
                .hover(|s| s.bg(navy_hover()))
                .child("Enviar ↵")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send_console_input(window, cx)))
        };
        console_panel()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .overflow_hidden()
            .when(focused_panel, |d| d.border_color(gpui::rgb(0x3F648A)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .h(px(30.))
                    .px(px(12.))
                    .bg(console_head())
                    .border_b_1()
                    .border_color(console_rule())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w(px(0.))
                            .child(div().flex_none().w(px(6.)).h(px(6.)).rounded(px(3.)).bg(if running { console_ok() } else { console_dim() }))
                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(console_ink()).child(inst.name.clone()))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(format!(
                                "{} · :{} · {state_text}",
                                kind_version(inst).to_uppercase(),
                                inst.port
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when_some(header_extra, |d, extra| d.child(extra))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(console_dim())
                                    .child(format!(
                                        "{} envíos",
                                        self.state
                                            .console_history
                                            .get(&id)
                                            .map(|v| v.len())
                                            .unwrap_or(0)
                                    )),
                            )
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(format!("{} líneas", lines.len())))
                            .child(
                                div()
                                    .id(if is_secondary { "inst-console-more-2" } else { "inst-console-more" })
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(3.))
                                    .font_family(MONO)
                                    .text_size(fs(9.))
                                    .text_color(console_info())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(console_rule()))
                                    .child("⋯")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.console_menu = !this.console_menu;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id(if is_secondary { "inst-console-clear-2" } else { "inst-console-clear" })
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(3.))
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(console_info())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(console_rule()))
                                    .child("limpiar")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.state.clear_console(id);
                                        this.state.toast_ok("Consola limpiada en memoria (los eventos siguen en SQLite).");
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(self.console_menu, |d| {
                let copy_id = id;
                let clear_id = id;
                let menu_btn = |id: &'static str, label: &'static str| {
                    div()
                        .id(id)
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(3.))
                        .font_family(MONO)
                        .text_size(fs(8.))
                        .text_color(console_info())
                        .cursor_pointer()
                        .hover(|s| s.bg(console_rule()))
                        .child(label)
                };
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_none()
                        .px(px(12.))
                        .py(px(6.))
                        .bg(console_head())
                        .border_b_1()
                        .border_color(console_rule())
                        .child(
                            menu_btn(
                                if is_secondary { "inst-console-menu-copy-2" } else { "inst-console-menu-copy" },
                                "Copiar salida (últimas 200)",
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                let mut recent: Vec<String> = this
                                    .state
                                    .log
                                    .iter()
                                    .filter(|l| l.instance_id == Some(copy_id))
                                    .rev()
                                    .take(200)
                                    .map(|l| format!("{} {} {}", l.stamp, l.level.label(), l.message))
                                    .collect();
                                recent.reverse();
                                if recent.is_empty() {
                                    this.state.toast_ok("No hay líneas que copiar.");
                                } else {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(recent.join("\n")));
                                    this.state.toast_ok("Últimas líneas de la consola copiadas al portapapeles.");
                                }
                                this.console_menu = false;
                                cx.notify();
                            })),
                        )
                        .child(
                            menu_btn(
                                if is_secondary { "inst-console-menu-clear-2" } else { "inst-console-menu-clear" },
                                "Limpiar consola",
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.state.clear_console(clear_id);
                                this.state.toast_ok("Consola limpiada en memoria (los eventos siguen en SQLite).");
                                this.console_menu = false;
                                cx.notify();
                            })),
                        )
                        .child(
                            menu_btn(
                                if is_secondary { "inst-console-menu-logs-2" } else { "inst-console-menu-logs" },
                                "Ir al registro de logs",
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.console_menu = false;
                                this.open_tab(Tab::Logs, window, cx);
                            })),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(fs(7.5))
                                .text_color(console_dim())
                                .child("clic en ⋯ o Esc para cerrar"),
                        ),
                )
            })
            .child(
                div()
                    .id(scroll_id)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_h(px(0.))
                    .px(px(12.))
                    .py(px(8.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .when(line_els.is_empty(), |d| {
                        d.child(div().font_family(MONO).text_size(fs(8.5)).text_color(console_dim()).child(
                            if running {
                                "Proceso lanzado. Esperando salida del servidor…"
                            } else {
                                "Sin salida todavía. Pulsa «Iniciar» para lanzar el servidor; aquí verás su consola y podrás enviar comandos."
                            },
                        ))
                    })
                    .children(line_els),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_none()
                    .px(px(10.))
                    .py(px(8.))
                    .bg(console_bg())
                    .border_t_1()
                    .border_color(console_rule())
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(console_dim()).child(">"))
                    .child(input_box)
                    .child(send_button),
            )
            .into_any_element()
    }

    fn instance_console_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let companions: Vec<(i64, String)> = {
            let mut list: Vec<&model::Instance> = self
                .state
                .board
                .instances
                .iter()
                .filter(|i| i.id != id)
                .collect();
            list.sort_by_key(|i| (u8::from(i.project != inst.project), i.name.to_lowercase()));
            list.into_iter().map(|i| (i.id, i.name.clone())).collect()
        };
        if self.console_split {
            let valid = self
                .split_instance
                .map(|sid| companions.iter().any(|(cid, _)| *cid == sid))
                .unwrap_or(false);
            if !valid {
                self.split_instance = companions.first().map(|(cid, _)| *cid);
            }
            if self.split_instance.is_none() {
                self.console_split = false;
            }
        }
        let toggle_btn = div()
            .id("console-mode-toggle")
            .flex()
            .items_center()
            .gap_1()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(3.))
            .font_family(MONO)
            .text_size(fs(8.))
            .text_color(console_info())
            .cursor_pointer()
            .hover(|s| s.bg(console_rule()))
            .child(if self.console_split { "◫ Única" } else { "◫ Dividir" })
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                if !this.console_split && this.state.board.instances.len() < 2 {
                    this.state
                        .toast_err("Necesitas al menos otra instancia para dividir la consola.");
                } else {
                    this.console_split = !this.console_split;
                    if this.console_split && this.split_instance.is_none() {
                        this.split_instance = this
                            .state
                            .board
                            .instances
                            .iter()
                            .find(|i| i.id != this.active_instance.unwrap_or(0))
                            .map(|i| i.id);
                        this.focus_field = Some(Field::ConsoleInput2);
                    }
                }
                cx.notify();
            }))
            .into_any_element();

        let mut row = div().flex().flex_row().gap_2().flex_1().min_h(px(0.)).w_full();
        let scroll_a = self.console_scroll.clone();
        row = row.child(self.console_panel_for(
            inst,
            Field::ConsoleInput,
            "inst-console-scroll",
            scroll_a,
            false,
            Some(toggle_btn),
            cx,
        ));
        if self.console_split {
            if let Some(sid) = self.split_instance {
                if let Some(other) = self.state.board.find_instance(sid).cloned() {
                    let scroll_b = self.console_scroll2.clone();
                    let others = companions.clone();
                    let switch_btn = div()
                        .id("console-switch-companion")
                        .flex()
                        .items_center()
                        .gap_1()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(3.))
                        .font_family(MONO)
                        .text_size(fs(8.))
                        .text_color(console_info())
                        .cursor_pointer()
                        .hover(|s| s.bg(console_rule()))
                        .child("⇄ cambiar")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            if !others.is_empty() {
                                let idx = others
                                    .iter()
                                    .position(|(cid, _)| Some(*cid) == this.split_instance)
                                    .unwrap_or(0);
                                let next = others[(idx + 1) % others.len()].0;
                                this.split_instance = Some(next);
                                this.split_history_idx = None;
                                this.focus_field = Some(Field::ConsoleInput2);
                                window.focus(&this.focus, cx);
                            }
                            cx.notify();
                        }))
                        .into_any_element();
                    row = row.child(self.console_panel_for(
                        &other,
                        Field::ConsoleInput2,
                        "inst-console-scroll-2",
                        scroll_b,
                        true,
                        Some(switch_btn),
                        cx,
                    ));
                }
            }
        }
        row.into_any_element()
    }

    // -----------------------------------------------------------------
    // Archivos
    // -----------------------------------------------------------------

    fn instance_files_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let root = self.state.root.clone().unwrap_or_default();
        let base = ops::resolve_dir(&root, &inst.dir);
        let base = fs::canonicalize(&base).unwrap_or(base);
        let rel = self.files_rel.clone();
        let _dir = if rel.is_empty() { base.clone() } else { base.join(rel.replace('/', "\\")).join(rel.split('/').next().filter(|_| cfg!(not(windows))).unwrap_or("")) };
        let dir = if rel.is_empty() {
            base.clone()
        } else {
            #[cfg(windows)]
            {
                base.join(rel.replace('/', "\\"))
            }
            #[cfg(not(windows))]
            {
                base.join(&rel)
            }
        };
        let filter = self.text(&Field::FilesFilter).to_lowercase();

        let mut entries: Vec<(String, bool, u64, String)> = Vec::new();
        let mut total_size = 0u64;
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let Ok(meta) = entry.metadata() else { continue };
                let is_dir = meta.is_dir();
                let size = if is_dir { 0 } else { meta.len() };
                if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                    continue;
                }
                total_size += size;
                entries.push((name, is_dir, size, modified_label(&meta)));
            }
        }
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        let count = entries.len();

        // Migas de pan
        let mut crumbs: Vec<AnyElement> = vec![div()
            .id("crumb-root")
            .px(px(6.))
            .py(px(2.))
            .rounded(px(3.))
            .font_family(MONO)
            .text_size(fs(9.))
            .text_color(navy())
            .cursor_pointer()
            .hover(|s| s.bg(paper2()))
            .child(inst.name.clone())
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.files_rel.clear();
                cx.notify();
            }))
            .into_any_element()];
        let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
        let base_for_crumb = base.clone();
        for (i, part) in parts.iter().enumerate() {
            let upto = parts[..=i].join("/");
            let seg = part.to_string();
            crumbs.push(div().font_family(MONO).text_size(fs(9.)).text_color(rule()).child("›").into_any_element());
            crumbs.push(
                div()
                    .id(SharedString::from(format!("crumb-{i}")))
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(3.))
                    .font_family(MONO)
                    .text_size(fs(9.))
                    .text_color(if i + 1 == parts.len() { ink() } else { navy() })
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(seg)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.files_rel = upto.clone();
                        this.set_text(Field::FilesFilter, "");
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let _ = base_for_crumb;

        let rows: Vec<AnyElement> = entries
            .iter()
            .map(|(name, is_dir, size, modified)| {
                let name_c = name.clone();
                let name_owned = name.clone();
                let name_del = name.clone();
                let name_edit = name.clone();
                let path = dir.join(name);
                let path_open = path.clone();
                let path_open_row = path_open.clone();
                let path_open_btn = path_open.clone();
                let path_rename = path.clone();
                let path_delete = path.clone();
                let _dir_for_enter = path.clone();
                let is_dir = *is_dir;
                let is_db = !is_dir && dbview::is_sqlite_file(&path);
                let path_db_row = path.clone();
                let path_db_btn = path.clone();
                let type_label = dbview::file_type_label(name, is_dir);
                let size_text = if is_dir { "—".to_string() } else { format_bytes(*size) };
                let icon = file_icon(name, is_dir);
                div()
                    .id(SharedString::from(format!("file-row-{name}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(8.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(div().w(px(16.)).font_family(MONO).text_size(fs(9.5)).text_color(if is_dir { navy() } else { mute() }).child(icon))
                    .child(div().flex_1().min_w(px(0.)).text_size(fs(10.)).text_color(if is_dir { navy() } else { ink() }).when(is_dir, |d| d.font_weight(FontWeight::SEMIBOLD)).child(name.clone()))
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).w(px(80.)).child(size_text))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).w(px(100.)).child(modified.clone()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).w(px(64.)).child(type_label))
                    .child(
                        div()
                            .id(SharedString::from(format!("file-open-{name}")))
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(navy())
                            .cursor_pointer()
                            .hover(|s| s.bg(paper3()))
                            .child("abrir")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                if is_dir {
                                    this.enter_rel(&name_owned, cx);
                                } else if is_db {
                                    this.open_db_view(id, path_db_btn.clone(), cx);
                                } else {
                                    this.open_file_in_editor(id, path_open_btn.clone(), window, cx);
                                }
                            })),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("file-rename-{name}")))
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .cursor_pointer()
                            .hover(|s| s.bg(paper3()))
                            .child("renombrar")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                let target = path_rename.clone();
                                let current = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                                this.set_text(Field::ModalInput, current);
                                let hint = "Escribe el nuevo nombre del archivo o carpeta.".to_string();
                                this.open_modal(
                                    Modal::Prompt {
                                        title: "Renombrar".into(),
                                        hint,
                                        action: PromptAction::RenameFile { instance_id: id, path: target.clone() },
                                    },
                                    window,
                                    cx,
                                );
                                this.focus_field = Some(Field::ModalInput);
                                window.focus(&this.focus, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("file-delete-{name}")))
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(red())
                            .cursor_pointer()
                            .hover(|s| s.bg(err_bg()))
                            .child("borrar")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                if this.state.prefs.confirm_delete {
                                    this.open_modal(
                                        Modal::ConfirmDeleteFile {
                                            instance_id: id,
                                            path: path_delete.clone(),
                                            is_dir,
                                        },
                                        window,
                                        cx,
                                    );
                                } else {
                                    let result = if is_dir {
                                        fs::remove_dir_all(&path_delete)
                                    } else {
                                        fs::remove_file(&path_delete)
                                    };
                                    match result {
                                        Ok(()) => {
                                            this.state.log_event(Some(id), "info", &format!("Borrado: {name_del}"));
                                            this.state.toast_ok(format!("Borrado: {name_del}"));
                                        }
                                        Err(e) => this.state.toast_err(format!("No se pudo borrar: {e}")),
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if is_dir {
                            this.enter_rel(&name_c, cx);
                        } else if is_db {
                            this.open_db_view(id, path_db_row.clone(), cx);
                        } else {
                            let _ = &name_edit;
                            this.open_file_in_editor(id, path_open_row.clone(), window, cx);
                        }
                    }))
                    .into_any_element()
            })
            .collect();

        let dir_new_file = dir.clone();
        let dir_new_folder = dir.clone();
        let dir_upload = dir.clone();
        let filter_input = self.render_input(Field::FilesFilter, "Filtrar por nombre…", 200., false, cx);
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .w_full()
            .child(div().flex().items_center().flex_wrap().gap_1().flex_1().children(crumbs))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(filter_input)
                    .child(btn_secondary(
                        "files-new-file",
                        "+ Archivo",
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.set_text(Field::ModalInput, "");
                            let dir_now = dir_new_file.clone();
                            let hint = "Nombre del archivo nuevo (por ejemplo notas.txt).".to_string();
                            this.open_modal(
                                Modal::Prompt {
                                    title: "Nuevo archivo".into(),
                                    hint,
                                    action: PromptAction::NewFile { instance_id: id, dir: dir_now },
                                },
                                window,
                                cx,
                            );
                        }),
                    ))
                    .child(btn_secondary(
                        "files-new-folder",
                        "+ Carpeta",
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.set_text(Field::ModalInput, "");
                            let dir_now = dir_new_folder.clone();
                            let hint = "Nombre de la carpeta nueva.".to_string();
                            this.open_modal(
                                Modal::Prompt {
                                    title: "Nueva carpeta".into(),
                                    hint,
                                    action: PromptAction::NewFolder { instance_id: id, dir: dir_now },
                                },
                                window,
                                cx,
                            );
                        }),
                    ))
                    .child(btn_secondary(
                        "files-upload",
                        "⇧ Subir archivo",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let dest_dir = dir_upload.clone();
                            this.pick_file("Subir archivo", cx, move |this, file, _cx| {
                                let Some(name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
                                    return;
                                };
                                match fs::copy(&file, dest_dir.join(&name)) {
                                    Ok(_) => {
                                        this.state.log_event(Some(id), "info", &format!("Archivo subido: {name}"));
                                        this.state.toast_ok(format!("Subido: {name}"));
                                    }
                                    Err(e) => this.state.toast_err(format!("No se pudo subir: {e}")),
                                }
                            });
                        }),
                    )),
            );

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · ARCHIVOS", navy()))
                    .child(title("Archivos de la instancia", 24.)),
            );
        let show_db = self.db_view.instance_id == Some(id) && self.db_view.path.is_some();
        let dir_drop = dir.clone();
        let rel_drop = rel.clone();
        let list_pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_none()
                    .px(px(12.))
                    .py(px(4.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child(div().w(px(16.)).child(""))
                    .child(div().flex_1().child("NOMBRE"))
                    .child(div().w(px(80.)).child("TAMAÑO"))
                    .child(div().w(px(100.)).child("MODIFICADO"))
                    .child(div().w(px(64.)).child("TIPO"))
                    .child(div().w(px(170.)).child("ACCIONES")),
            )
            .child(
                div()
                    .id("files-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(18.)).text_size(fs(9.5)).text_color(mute()).child(if filter.is_empty() {
                            "Esta carpeta está vacía."
                        } else {
                            "Ningún archivo coincide con el filtro."
                        }))
                    })
                    .children(rows),
            );
        let mut content = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(list_pane);
        if show_db {
            content = content.child(self.db_panel_for(id, cx));
        }
        let body = card()
            .id("files-drop-body")
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .child(div().flex().items_center().flex_none().px(px(10.)).pt(px(8.)).pb(px(6.)).child(toolbar))
            .child(content)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .px(px(12.))
                    .py(px(6.))
                    .border_t_1()
                    .border_color(rule_soft())
                    .bg(paper2())
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child(format!("{count} elementos · {}", format_bytes(total_size)))
                    .child("suelta archivos aquí · los .jar van a /plugins · clic en un archivo para abrir el editor integrado"),
            )
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _window, cx| {
                let inside_plugins = rel_drop == "plugins" || rel_drop.starts_with("plugins/");
                let jar_target = if inside_plugins {
                    None
                } else {
                    Some(dir_drop.join("plugins"))
                };
                let (copied_here, copied_plugins, skipped, errors) =
                    copy_dropped_files(paths.paths(), &dir_drop, jar_target.as_deref());
                for name in &copied_here {
                    this.state.log_event(Some(id), "info", &format!("Archivo soltado: {name}"));
                }
                for name in &copied_plugins {
                    this.state.log_event(Some(id), "info", &format!("Plugin desplegado: {name}"));
                }
                let mut parts: Vec<String> = Vec::new();
                if !copied_here.is_empty() {
                    parts.push(format!("{} archivo(s) en esta carpeta", copied_here.len()));
                }
                if !copied_plugins.is_empty() {
                    parts.push(format!("{} .jar en /plugins", copied_plugins.len()));
                }
                if !parts.is_empty() {
                    this.state.toast_ok(format!("Soltado: {}", parts.join(" · ")));
                }
                for err in &errors {
                    this.state.toast_err(format!("No se pudo copiar: {err}"));
                }
                if skipped > 0 {
                    this.state.toast_err(format!("{skipped} elemento(s) ignorados: sólo se aceptan archivos"));
                }
                cx.notify();
            }))
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn db_panel_for(&mut self, inst_id: i64, cx: &mut Context<Self>) -> AnyElement {
        let view = self.db_view.clone();
        let Some(path) = view.path.clone() else {
            return div().into_any_element();
        };
        let path_vacuum = path.clone();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let wal_text = if view.wal { "WAL activo" } else { "sin WAL" };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .flex_none()
            .px(px(12.))
            .py(px(8.))
            .bg(paper2())
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.))
                    .child(div().flex_none().font_family(MONO).text_size(fs(10.)).text_color(navy()).child("▤"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink())
                                    .truncate()
                                    .child(format!("{file_name} · SQLite")),
                            )
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(mute())
                                    .child(format!(
                                        "{} {} · {} · {}",
                                        view.tables.len(),
                                        if view.tables.len() == 1 { "tabla" } else { "tablas" },
                                        format_bytes(view.file_size),
                                        wal_text
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_none()
                    .child(
                        div()
                            .id("db-vacuum")
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rule())
                            .bg(paper3())
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(navy())
                            .cursor_pointer()
                            .hover(|s| s.border_color(navy()))
                            .child("Vacuum")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_modal(
                                    Modal::ConfirmVacuum {
                                        instance_id: inst_id,
                                        path: path_vacuum.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("db-refresh")
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rule())
                            .bg(paper3())
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(navy())
                            .cursor_pointer()
                            .hover(|s| s.border_color(navy()))
                            .child("↻")
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.db_view.refresh_tables();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("db-close")
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .font_family(MONO)
                            .text_size(fs(9.))
                            .text_color(mute())
                            .cursor_pointer()
                            .hover(|s| s.bg(paper3()))
                            .child("✕")
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.close_db_view(cx))),
                    ),
            );
        let tabs_row = div()
            .flex()
            .items_center()
            .gap_1()
            .flex_none()
            .px(px(10.))
            .pt(px(6.))
            .border_b_1()
            .border_color(rule_soft())
            .children(
                [dbview::DbTab::Tables, dbview::DbTab::Query, dbview::DbTab::Structure]
                    .into_iter()
                    .map(|t| {
                        let active = view.tab == t;
                        div()
                            .id(SharedString::from(format!("db-tab-{}", t.label())))
                            .px(px(10.))
                            .py(px(5.))
                            .border_b(px(2.))
                            .border_color(if active { navy() } else { rgba(0x00000000) })
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(if active { navy() } else { mute() })
                            .cursor_pointer()
                            .hover(|s| s.text_color(ink()))
                            .child(t.label())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.db_view.tab = t;
                                if t == dbview::DbTab::Query
                                    && this.db_view.query.trim().is_empty()
                                {
                                    let table = this
                                        .db_view
                                        .selected
                                        .clone()
                                        .unwrap_or_else(|| "sqlite_master".into());
                                    let q = format!(
                                        "SELECT * FROM {} LIMIT 20",
                                        dbview::quote_ident(&table)
                                    );
                                    this.db_view.query = q.clone();
                                    this.set_text(Field::DbQuery, q);
                                    this.db_view.run_query_text();
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                    }),
            );
        let body: AnyElement = match view.tab {
            dbview::DbTab::Tables => {
                let mut col = div().flex().flex_col().flex_1().min_h(px(0.));
                if let Some(err) = db_error_box(&view) {
                    col = col.child(err);
                }
                if view.tables.is_empty() && view.error.is_none() {
                    col = col.child(
                        div()
                            .p(px(12.))
                            .text_size(fs(9.))
                            .text_color(mute())
                            .child("La base de datos no tiene tablas de usuario."),
                    );
                } else if !view.tables.is_empty() {
                    let table_rows: Vec<AnyElement> = view
                        .tables
                        .iter()
                        .map(|t| {
                            let name = t.name.clone();
                            let active = view.selected.as_deref() == Some(t.name.as_str());
                            div()
                                .id(SharedString::from(format!("db-table-{}", t.name)))
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .px(px(8.))
                                .py(px(5.))
                                .rounded(px(3.))
                                .when(active, |d| d.bg(paper3()).border_1().border_color(navy()))
                                .when(!active, |d| d.cursor_pointer().hover(|s| s.bg(paper2())))
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(8.5))
                                        .text_color(if active { navy() } else { ink() })
                                        .child(t.name.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(7.5))
                                        .text_color(mute())
                                        .child(format!("{} reg · {} cols", t.rows, t.cols)),
                                )
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.db_view.select_table(&name);
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                        .collect();
                    let selected = view.selected.clone().unwrap_or_default();
                    let start = if view.rows.is_empty() { 0 } else { view.offset + 1 };
                    let end = view.offset + view.rows.len();
                    let limit = view.limit;
                    let grid = if selected.is_empty() {
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(fs(9.))
                            .text_color(mute())
                            .child("Elige una tabla a la izquierda.")
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .flex_none()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .border_b_1()
                                    .border_color(rule_soft())
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .truncate()
                                            .font_family(MONO)
                                            .text_size(fs(8.))
                                            .text_color(navy())
                                            .child(format!("SELECT * FROM {selected} LIMIT {limit}")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .flex_none()
                                            .child(
                                                div()
                                                    .id("db-prev-page")
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(3.))
                                                    .font_family(MONO)
                                                    .text_size(fs(8.))
                                                    .text_color(if view.offset > 0 { navy() } else { rule() })
                                                    .when(view.offset > 0, |d| d.cursor_pointer().hover(|s| s.bg(paper2())))
                                                    .child("‹")
                                                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                                        this.db_view.offset = this.db_view.offset.saturating_sub(this.db_view.limit.max(1));
                                                        this.db_view.reload_table();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("db-next-page")
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(3.))
                                                    .font_family(MONO)
                                                    .text_size(fs(8.))
                                                    .text_color(navy())
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(paper2()))
                                                    .child("más ›")
                                                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                                        let limit = this.db_view.limit.max(1);
                                                        if ((this.db_view.offset + limit) as i64)
                                                            < this.db_view.total_rows
                                                        {
                                                            this.db_view.offset += limit;
                                                            this.db_view.reload_table();
                                                        }
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            )
                            .child(db_grid(&view.columns, &view.rows))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .flex_none()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .border_t_1()
                                    .border_color(rule_soft())
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(mute())
                                    .child(format!(
                                        "{start}-{end} de {} filas · solo lectura",
                                        view.total_rows
                                    ))
                                    .child("candado activo"),
                            )
                    };
                    col = col.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h(px(0.))
                            .w_full()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .w(px(138.))
                                    .flex_none()
                                    .h_full()
                                    .p(px(6.))
                                    .border_r_1()
                                    .border_color(rule_soft())
                                    .children(table_rows),
                            )
                            .child(grid),
                    );
                }
                col.into_any_element()
            }
            dbview::DbTab::Query => {
                let input = self.render_input(Field::DbQuery, "SELECT * FROM rewards LIMIT 20", 260., false, cx);
                let mut col = div().flex().flex_col().flex_1().min_h(px(0.)).gap_2();
                if let Some(err) = db_error_box(&view) {
                    col = col.child(err);
                }
                col = col
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_none()
                            .px(px(10.))
                            .pt(px(8.))
                            .child(div().flex_1().min_w(px(0.)).child(input))
                            .child(btn_primary(
                                "db-run-query",
                                "Ejecutar",
                                cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    this.db_view.query = this.text(&Field::DbQuery);
                                    this.db_view.run_query_text();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .font_family(MONO)
                            .text_size(fs(7.5))
                            .text_color(mute())
                            .child("Solo lectura: SELECT, PRAGMA, WITH o EXPLAIN · Enter ejecuta · máx. 200 filas"),
                    );
                if let Some((cols, rows)) = view.query_result.clone() {
                    col = col
                        .child(
                            div()
                                .px(px(12.))
                                .font_family(MONO)
                                .text_size(fs(8.))
                                .text_color(navy())
                                .child(format!("{} filas devueltas", rows.len())),
                        )
                        .child(db_grid(&cols, &rows));
                } else if view.error.is_none() {
                    col = col.child(
                        div()
                            .p(px(12.))
                            .text_size(fs(9.))
                            .text_color(mute())
                            .child("Escribe una consulta y pulsa Ejecutar para ver los resultados."),
                    );
                }
                col.into_any_element()
            }
            dbview::DbTab::Structure => {
                let mut col = div().flex().flex_col().flex_1().min_h(px(0.));
                if let Some(err) = db_error_box(&view) {
                    col = col.child(err);
                }
                let sql_text = if view.structure.trim().is_empty() {
                    "Selecciona una tabla en la pestaña Tablas para ver su CREATE.".to_string()
                } else {
                    view.structure.clone()
                };
                col = col.child(
                    div()
                        .id("db-structure-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_y_scroll()
                        .p(px(12.))
                        .font_family(MONO)
                        .text_size(fs(9.))
                        .text_color(ink_soft())
                        .child(sql_text),
                );
                col.into_any_element()
            }
        };
        div()
            .flex()
            .flex_col()
            .w(px(430.))
            .flex_none()
            .h_full()
            .bg(paper())
            .border_l_1()
            .border_color(rule_soft())
            .child(head)
            .child(tabs_row)
            .child(body)
            .into_any_element()
    }

    fn enter_rel(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.files_rel.is_empty() {
            self.files_rel = name.to_string();
        } else {
            self.files_rel = format!("{}/{}", self.files_rel, name);
        }
        self.set_text(Field::FilesFilter, "");
        cx.notify();
    }

    // -----------------------------------------------------------------
    // Plugins
    // -----------------------------------------------------------------

    fn instance_plugins_view(&mut self, inst: &model::Instance, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let root = self.state.root.clone().unwrap_or_default();
        let dir = jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir));
        let suffix = self.state.board.settings.disable_suffix_plugin.clone();
        let jars_list = jars::list_jars(&dir, &suffix).unwrap_or_default();
        let active_n = jars_list.iter().filter(|j| j.active).count();
        let total_n = jars_list.len();
        let dir_for_upload = dir.clone();
        let dir_for_open = dir.clone();
        let library = inst
            .project
            .and_then(|pid| self.state.board.find_project(pid).cloned())
            .map(|p| self.project_library_dir(&p));
        let inst_dir_rel = inst.dir.clone();
        let dir_up_header = dir_for_upload.clone();
        let dir_up_zone = dir_for_upload.clone();
        let dir_for_drop = dir.clone();

        // Cabecera fiel a Pencil: INSTANCIA · CAPA CUBEDECK / Plugins de esta instancia.
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · CAPA CUBEDECK", navy()))
                    .child(title("Plugins de esta instancia", 24.)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "plugins-upload",
                        "⇪ Desplegar .jar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let target = dir_up_header.clone();
                            this.pick_file("Desplegar plugin", cx, move |this, file, _cx| {
                                let Some(name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
                                    return;
                                };
                                if let Err(e) = fs::create_dir_all(&target) {
                                    this.state.toast_err(format!("No se pudo crear la carpeta plugins: {e}"));
                                } else {
                                    match fs::copy(&file, target.join(&name)) {
                                        Ok(_) => {
                                            this.state.log_event(Some(id), "info", &format!("Plugin desplegado: {name}"));
                                            if this.state.running.contains_key(&id) {
                                                let _ = this.state.send_command(id, "reload confirm");
                                                this.state.toast_ok(format!("{name} copiado a /plugins y recarga en caliente enviada"));
                                            } else {
                                                this.state.toast_ok(format!("{name} copiado a /plugins · se aplicará al arrancar"));
                                            }
                                        }
                                        Err(e) => this.state.toast_err(format!("No se pudo copiar el plugin: {e}")),
                                    }
                                }
                            });
                        }),
                    ))
                    .child(btn_secondary(
                        "plugins-reload-all",
                        "↻ Recargar todos",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            match this.state.send_command(id, "reload confirm") {
                                Ok(()) => this.state.toast_ok("Recargando todos los plugins (reload confirm)…"),
                                Err(_) => this.state.toast_err("Arranca la instancia para recargar plugins."),
                            }
                            cx.notify();
                        }),
                    ))
                    .child(btn_secondary(
                        "plugins-from-project",
                        "▭ Desde plugins del proyecto",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let Some(lib) = library.clone() else {
                                this.state.toast_err("Esta instancia no pertenece a un proyecto.");
                                cx.notify();
                                return;
                            };
                            let lib_jars = jars::list_jars(&lib, &this.state.board.settings.disable_suffix_plugin).unwrap_or_default();
                            if lib_jars.is_empty() {
                                this.state.toast_err("La biblioteca del proyecto está vacía. Añade plugins en la pestaña del proyecto.");
                                cx.notify();
                                return;
                            }
                            let target_dir = jars::plugins_dir(&ops::resolve_dir(&this.state.root.clone().unwrap_or_default(), &inst_dir_rel));
                            let _ = fs::create_dir_all(&target_dir);
                            let mut copied = 0usize;
                            for jar in &lib_jars {
                                let dest = target_dir.join(&jar.file_name);
                                let needs = match (fs::metadata(&jar.path), fs::metadata(&dest)) {
                                    (Ok(a), Ok(b)) => a.len() != b.len(),
                                    (Ok(_), Err(_)) => true,
                                    _ => false,
                                };
                                if needs && fs::copy(&jar.path, &dest).is_ok() {
                                    copied += 1;
                                }
                            }
                            this.state.log_event(Some(id), "info", &format!("Plugins copiados desde la biblioteca del proyecto: {copied}"));
                            this.state.toast_ok(format!("{copied} plugin(s) copiados desde el proyecto"));
                            cx.notify();
                        }),
                    )),
            );

        // Zona de arrastre / despliegue.
        let drop_zone = div()
            .id("plugins-dropzone")
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .w_full()
            .flex_none()
            .px(px(12.))
            .py(px(9.))
            .rounded(px(4.))
            .bg(paper3())
            .border_1()
            .border_dashed()
            .border_color(navy())
            .cursor_pointer()
            .hover(|s| s.bg(hover_bg()))
            .child(glyph("⇧", navy(), 12.))
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(9.))
                    .text_color(ink_soft())
                    .child("Suelta el .jar · se copia a /plugins y se recarga sólo ese plugin"),
            )
            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(rule()).child("·"))
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .text_color(mute())
                    .child(format!("desactivar = plugin.jar.{suffix}")),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                let target = dir_up_zone.clone();
                this.pick_file("Desplegar plugin", cx, move |this, file, _cx| {
                    let Some(name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
                        return;
                    };
                    if let Err(e) = fs::create_dir_all(&target) {
                        this.state.toast_err(format!("No se pudo crear la carpeta plugins: {e}"));
                    } else {
                        match fs::copy(&file, target.join(&name)) {
                            Ok(_) => {
                                this.state.log_event(Some(id), "info", &format!("Plugin desplegado: {name}"));
                                this.state.toast_ok(format!("{name} copiado a /plugins"));
                            }
                            Err(e) => this.state.toast_err(format!("No se pudo copiar el plugin: {e}")),
                        }
                    }
                });
            }))
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _window, cx| {
                let target = dir_for_drop.clone();
                let _ = fs::create_dir_all(&target);
                let mut copied: Vec<String> = Vec::new();
                let mut skipped = 0usize;
                for p in paths.paths() {
                    let is_jar = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("jar"))
                        .unwrap_or(false);
                    if !is_jar || !p.is_file() {
                        skipped += 1;
                        continue;
                    }
                    let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_string()) else {
                        continue;
                    };
                    match fs::copy(p, target.join(&name)) {
                        Ok(_) => copied.push(name),
                        Err(e) => this.state.toast_err(format!("No se pudo copiar {name}: {e}")),
                    }
                }
                if !copied.is_empty() {
                    for name in &copied {
                        this.state.log_event(Some(id), "info", &format!("Plugin desplegado: {name}"));
                    }
                    if this.state.running.contains_key(&id) {
                        let _ = this.state.send_command(id, "reload confirm");
                        this.state.toast_ok(format!(
                            "{} plugin(s) soltados en /plugins · recarga en caliente enviada",
                            copied.len()
                        ));
                    } else {
                        this.state.toast_ok(format!(
                            "{} plugin(s) soltados en /plugins · se aplicará al arrancar",
                            copied.len()
                        ));
                    }
                }
                if skipped > 0 {
                    this.state.toast_err(format!("{skipped} elemento(s) ignorados: sólo se aceptan .jar"));
                }
                cx.notify();
            }));

        let table_header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(26.))
            .px(px(14.))
            .bg(paper2())
            .font_family(MONO)
            .text_size(fs(7.5))
            .text_color(mute())
            .child(div().flex_1().child("PLUGIN"))
            .child(div().w(px(110.)).child("ESTADO"))
            .child(div().w(px(76.)).child(""))
            .child(div().w(px(64.)).child("SALUD"))
            .child(div().w(px(66.)).flex().justify_center().child("ON / OFF"))
            .child(div().w(px(28.)).child(""));

        let rows: Vec<AnyElement> = jars_list
            .iter()
            .map(|jar| {
                let path = jar.path.clone();
                let active = jar.active;
                let name = jar.name.clone();
                let name_toggle = name.clone();
                let name_reload = name.clone();
                let file_name = jar.file_name.clone();
                let size = format_bytes(jar.size);
                let empty = jar.size == 0;
                let is_hot = name.to_ascii_lowercase().contains("aurora");
                let origin = if inst.project.is_some() { "proyecto" } else { "local" };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(14.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .bg(paper3())
                            .border_1()
                            .border_color(if empty { red() } else { rule_soft() })
                            .text_color(if empty { red() } else { navy() })
                            .text_size(fs(10.))
                            .child(if empty { "!" } else { "⬡" }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(fs(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink())
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(mute())
                                    .child(format!("{origin} · {file_name} · {size}")),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(110.))
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(if active { ink_soft() } else { mute() })
                            .child(if active { "activo" } else { "desactivado" }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(76.))
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(if is_hot { navy() } else { rule() })
                            .child(if is_hot { "⚡ hot" } else { "—" }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(64.))
                            .child(if empty {
                                pill("aviso", err_bg(), red())
                            } else {
                                pill("ok", ok_bg(), navy())
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(66.))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id(SharedString::from(format!("plugin-toggle-{}", jar.file_name)))
                                    .flex()
                                    .items_center()
                                    .w(px(36.))
                                    .h(px(18.))
                                    .rounded(px(9.))
                                    .bg(if active { navy() } else { rule_soft() })
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(12.))
                                            .h(px(12.))
                                            .rounded(px(6.))
                                            .bg(paper3())
                                            .ml(if active { px(21.) } else { px(3.) }),
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        match jars::toggle(&path, &this.state.board.settings.disable_suffix_plugin) {
                                            Ok(_) => {
                                                let new_name = jars::base_name(&file_name, &this.state.board.settings.disable_suffix_plugin);
                                                this.state.log_event(Some(id), "info", &format!("Plugin alternado: {new_name}"));
                                                this.state.toast_ok(format!(
                                                    "{name_toggle} {}",
                                                    if active { "desactivado (.jar.null)" } else { "activado" }
                                                ));
                                            }
                                            Err(e) => this.state.toast_err(format!("No se pudo renombrar: {e}")),
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("plugin-menu-{}", jar.file_name)))
                            .flex_none()
                            .w(px(28.))
                            .flex()
                            .justify_end()
                            .font_family(MONO)
                            .text_size(fs(9.))
                            .text_color(rule())
                            .cursor_pointer()
                            .hover(|s| s.text_color(navy()))
                            .child("···")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                match this.state.send_command(id, "reload confirm") {
                                    Ok(()) => this.state.toast_ok(format!("Recarga en caliente enviada para {name_reload}")),
                                    Err(_) => this.state.toast_err("Arranca la instancia para recargar en caliente."),
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let table_card = card()
            .w_full()
            .flex_none()
            .child(table_header)
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(14.))
                        .py(px(16.))
                        .text_size(fs(9.5))
                        .text_color(mute())
                        .child("No hay plugins en esta instancia. Despliega un .jar con el botón «Desplegar .jar»; se guardará en la carpeta plugins de la instancia."),
                )
            })
            .children(rows);

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .flex_none()
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child(format!(
                        "{active_n} activos de {total_n} · sufijo actual «.jar.{suffix}» · hot-reload con «reload confirm»",
                    )),
            )
            .child(
                div()
                    .id("plugins-open-folder")
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(navy())
                    .cursor_pointer()
                    .child(format!("▭ Abrir carpeta · {}", dir.to_string_lossy()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if let Err(e) = fs::create_dir_all(&dir_for_open) {
                            this.state.toast_err(format!("No se pudo abrir: {e}"));
                        } else {
                            open_with_os(&dir_for_open, true);
                        }
                        cx.notify();
                    })),
            );

        div()
            .id("plugins-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .child(header)
            .child(drop_zone)
            .child(table_card)
            .child(footer)
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Backups
    // -----------------------------------------------------------------

    fn instance_backups_view(&mut self, inst: &model::Instance, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let root = self.state.root.clone().unwrap_or_default();
        let inst_dir = ops::resolve_dir(&root, &inst.dir);
        let backup_dir = ops::instance_backup_dir(&root, &inst.name);
        let backups = ops::list_backups(&backup_dir);
        let total_size: u64 = backups.iter().map(|b| b.size).sum();
        self.state.request_disk_usage(id);
        let dir_size = self
            .state
            .disk_usage
            .get(&id)
            .copied()
            .map(format_bytes)
            .unwrap_or_else(|| "…".to_string());
        let disk_bytes = self.state.disk_usage.get(&id).copied().unwrap_or(0);
        let retention = self.state.prefs.backup_retention;
        let now = Local::now();
        let with_world = inst_dir.join("world").is_dir();
        let contents = if with_world {
            "config + plugins + mundo".to_string()
        } else {
            "config + plugins".to_string()
        };

        // Cabecera fiel a Pencil: INSTANCIA · COPIAS DE SEGURIDAD / Backups con config y plugins.
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · COPIAS DE SEGURIDAD", navy()))
                    .child(title("Backups con config y plugins", 24.)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "backup-create",
                        "＋ Crear backup",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.state.spawn_backup(id, "manual");
                            this.state.toast_ok("Creando backup en segundo plano…");
                            cx.notify();
                        }),
                    ))
                    .child(btn_secondary(
                        "backup-program",
                        "⏱ Programar",
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.inst_sub = InstSub::Programaciones;
                            cx.notify();
                        }),
                    )),
            );

        let info_line = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .flex_none()
            .px(px(2.))
            .child(glyph("✦", navy(), 12.))
            .child(
                div()
                    .text_size(fs(9.5))
                    .text_color(mute())
                    .child("CubeDeck guarda una copia antes de cada despliegue: vuelves atrás sin perder el mundo."),
            );

        let table_header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(26.))
            .px(px(14.))
            .bg(paper2())
            .font_family(MONO)
            .text_size(fs(7.5))
            .text_color(mute())
            .child(div().flex_1().child("BACKUP"))
            .child(div().w(px(170.)).child("CONTENIDO"))
            .child(div().w(px(56.)).child("ORIGEN"))
            .child(div().w(px(160.)).child(""));

        let rows: Vec<AnyElement> = backups
            .iter()
            .map(|b| {
                let path_restore = b.path.clone();
                let path_delete = b.path.clone();
                let name_restore = b.name.clone();
                let name_delete = b.name.clone();
                let kind = b.kind.clone();
                let is_auto = kind == "auto";
                let friendly = friendly_backup_name(&b.name, &kind);
                let sub = format!("{} · {}", friendly_time(b.modified_at, now), format_bytes(b.size));
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .w_full()
                    .px(px(14.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rule_soft())
                            .bg(paper3())
                            .text_color(navy())
                            .text_size(fs(10.))
                            .child("▤"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(friendly))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(sub)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(170.))
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .child(contents.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(56.))
                            .child(pill(
                                kind.clone(),
                                if is_auto { warn_bg() } else { paper() },
                                if is_auto { mute() } else { ink_soft() },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .flex_none()
                            .w(px(160.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("backup-restore-{name_restore}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_1()
                                    .h(px(26.))
                                    .px(px(10.))
                                    .rounded(px(4.))
                                    .bg(paper3())
                                    .border_1()
                                    .border_color(rule())
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(ink())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(paper2()))
                                    .child("↻ Restaurar")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        this.open_modal(
                                            Modal::ConfirmRestore {
                                                instance_id: id,
                                                zip: path_restore.clone(),
                                                name: name_restore.clone(),
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("backup-delete-{name_delete}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(4.))
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(red())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(err_bg()))
                                    .child("✕")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        match ops::delete_backup(&path_delete) {
                                            Ok(()) => {
                                                this.state.log_event(Some(id), "info", &format!("Backup borrado: {name_delete}"));
                                                this.state.toast_ok("Backup borrado");
                                            }
                                            Err(e) => this.state.toast_err(e),
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element()
            })
            .collect();

        let table_card = card()
            .w_full()
            .flex_none()
            .child(table_header)
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(14.))
                        .py(px(18.))
                        .text_size(fs(9.5))
                        .text_color(mute())
                        .child("Todavía no hay backups. Crea uno manual o programa copias automáticas en Programaciones."),
                )
            })
            .children(rows);

        // ---- LATERAL: ALMACENAMIENTO / POLÍTICA ----
        let total_with_instance = total_size.saturating_add(disk_bytes);
        let fill = if total_with_instance > 0 {
            (total_size as f32 / total_with_instance as f32).clamp(0.06, 1.0)
        } else {
            0.06
        };
        let daily_label = self
            .state
            .schedules
            .iter()
            .find(|s| s.instance_id == id && s.kind == ScheduleKind::Backup)
            .map(|s| format!("{} · {}", s.schedule_label(), if s.enabled { "activo" } else { "pausado" }))
            .unwrap_or_else(|| "sin programar".to_string());
        let before_deploy_label = if self.state.prefs.backup_before_deploy {
            "automático"
        } else {
            "desactivado"
        };
        let policy_rows: Vec<Div> = vec![
            kv_row("Antes de desplegar", before_deploy_label),
            kv_row("Diario", daily_label),
            kv_row("Al detener", "manual".to_string()),
        ];
        let rail = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_none()
            .w(px(236.))
            .h_full()
            .px(px(14.))
            .py(px(12.))
            .bg(paper2())
            .border_l_1()
            .border_color(rule())
            .overflow_hidden()
            .child(label_section("ALMACENAMIENTO"))
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(fs(15.))
                    .text_color(ink())
                    .child(format!("{} en {} copias", format_bytes(total_size), backups.len())),
            )
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded(px(3.))
                    .bg(rule_soft())
                    .child(div().w(gpui::relative(fill)).h(px(6.)).rounded(px(3.)).bg(navy())),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(7.5))
                    .text_color(mute())
                    .child(format!(
                        "instancia {dir_size} · retención {retention} copias automáticas",
                    )),
            )
            .child(div().pt(px(4.)).child(hrule_soft()))
            .child(label_section("POLÍTICA"))
            .children(policy_rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .py(px(5.))
                    .child(div().text_size(fs(9.5)).text_color(mute()).child("Retención"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(btn_ghost(
                                "retention-minus",
                                "−",
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let next = crate::prefs::clamp_backup_retention(this.state.prefs.backup_retention.saturating_sub(1));
                                    this.state.prefs.backup_retention = next;
                                    this.state.persist_prefs();
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .justify_center()
                                    .w(px(22.))
                                    .font_family(MONO)
                                    .text_size(fs(9.))
                                    .text_color(ink())
                                    .child(retention.to_string()),
                            )
                            .child(btn_ghost(
                                "retention-plus",
                                "＋",
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    let next = crate::prefs::clamp_backup_retention(this.state.prefs.backup_retention + 1);
                                    this.state.prefs.backup_retention = next;
                                    this.state.persist_prefs();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(paper3())
                    .border_1()
                    .border_color(rule_soft())
                    .child(eyebrow("ANTES DE RESTAURAR", navy()))
                    .child(
                        div()
                            .text_size(fs(9.))
                            .text_color(ink_soft())
                            .child("Restaurar sustituye todo el contenido actual de la instancia (config, plugins y mundo). Detenla antes si está en marcha."),
                    ),
            );

        let left = div()
            .id("backups-left")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(table_card);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(header)
            .child(info_line)
            .child(div().flex().flex_row().gap_3().flex_1().min_h(px(0.)).w_full().child(left).child(rail))
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Programaciones
    // -----------------------------------------------------------------

    fn instance_schedules_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let now = Local::now();
        let hour_input = self.render_input(Field::ScheduleHour, "04", 52., true, cx);
        let minute_input = self.render_input(Field::ScheduleMinute, "00", 52., true, cx);
        let kind = self.schedule_kind;
        let days = self.schedule_days;

        let day_buttons: Vec<AnyElement> = ["L", "M", "X", "J", "V", "S", "D"]
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let on = days[i];
                div()
                    .id(SharedString::from(format!("sched-day-{i}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(24.))
                    .h(px(24.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if on { navy() } else { rule_soft() })
                    .bg(if on { navy() } else { paper3() })
                    .text_color(if on { paper3() } else { mute() })
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .cursor_pointer()
                    .child(*d)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.schedule_days[i] = !this.schedule_days[i];
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let form = card_pad()
            .w_full()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section("NUEVA TAREA PROGRAMADA"))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("hora local · se ejecuta una vez por minuto")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .id("sched-kind-backup")
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(if kind == ScheduleKind::Backup { navy() } else { rule_soft() })
                            .bg(if kind == ScheduleKind::Backup { ok_bg() } else { paper3() })
                            .text_size(fs(9.5))
                            .text_color(if kind == ScheduleKind::Backup { navy() } else { ink_soft() })
                            .cursor_pointer()
                            .child("◈ Backup")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.schedule_kind = ScheduleKind::Backup;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("sched-kind-restart")
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(if kind == ScheduleKind::Restart { navy() } else { rule_soft() })
                            .bg(if kind == ScheduleKind::Restart { ok_bg() } else { paper3() })
                            .text_size(fs(9.5))
                            .text_color(if kind == ScheduleKind::Restart { navy() } else { ink_soft() })
                            .cursor_pointer()
                            .child("↻ Reinicio")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.schedule_kind = ScheduleKind::Restart;
                                cx.notify();
                            })),
                    )
                    .child(div().w(px(1.)).h(px(20.)).bg(rule_soft()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("HORA"))
                    .child(hour_input)
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(rule()).child(":"))
                    .child(minute_input)
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("DÍAS"))
                    .children(day_buttons)
                    .child(div().flex_1())
                    .child(btn_primary(
                        "sched-add",
                        "＋ Añadir tarea",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let hour = this.text(&Field::ScheduleHour).trim().parse::<u8>().ok().filter(|h| *h < 24);
                            let minute = this.text(&Field::ScheduleMinute).trim().parse::<u8>().ok().filter(|m| *m < 60);
                            let selected: Vec<u8> = this
                                .schedule_days
                                .iter()
                                .enumerate()
                                .filter(|(_, on)| **on)
                                .map(|(i, _)| i as u8)
                                .collect();
                            match (hour, minute) {
                                (None, _) => this.schedule_error = Some("La hora debe ser un número entre 0 y 23.".into()),
                                (_, None) => this.schedule_error = Some("Los minutos deben ser un número entre 0 y 59.".into()),
                                (Some(_), Some(_)) if selected.is_empty() => {
                                    this.schedule_error = Some("Elige al menos un día de la semana.".into())
                                }
                                (Some(h), Some(m)) => {
                                    let days = if selected.len() == 7 { Vec::new() } else { selected };
                                    let kind = this.schedule_kind;
                                    this.state.add_schedule(id, kind, h, m, days);
                                    this.schedule_error = None;
                                    this.schedule_form_open = false;
                                    this.state.toast_ok("Tarea programada añadida");
                                }
                            }
                            cx.notify();
                        }),
                    )),
            )
            .when(self.schedule_error.is_some(), |d| {
                d.child(div().text_size(fs(9.5)).text_color(red()).child(self.schedule_error.clone().unwrap_or_default()))
            });

        let mine: Vec<schedule::Schedule> = self
            .state
            .schedules
            .iter()
            .filter(|s| s.instance_id == id)
            .cloned()
            .collect();
        let active_count = mine.iter().filter(|s| s.enabled).count();
        let paused_count = mine.len() - active_count;

        // Cabecera fiel a Pencil: INSTANCIA · TAREAS AUTOMÁTICAS / Programaciones.
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · TAREAS AUTOMÁTICAS", navy()))
                    .child(title("Programaciones", 24.)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "sched-new",
                        "＋ Nueva tarea",
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.schedule_form_open = !this.schedule_form_open;
                            this.schedule_error = None;
                            cx.notify();
                        }),
                    ))
                    .child(btn_secondary(
                        "sched-runs",
                        "⏱ Ejecuciones",
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.schedule_runs_open = !this.schedule_runs_open;
                            cx.notify();
                        }),
                    )),
            );

        // Barra "Siguiente" con cuenta atrás.
        let mut upcoming: Vec<(chrono::DateTime<Local>, &schedule::Schedule)> = mine
            .iter()
            .filter(|s| s.enabled)
            .map(|s| (schedule::next_run(s, now), s))
            .collect();
        upcoming.sort_by_key(|(dt, _)| *dt);
        let next_bar = if let Some((dt, sched)) = upcoming.first() {
            let countdown = schedule::countdown(*dt, now);
            let same_day = dt.date_naive() == now.date_naive();
            let next_label = if same_day {
                format!("hoy {}", dt.format("%H:%M"))
            } else {
                format!("{} {}", dt.format("%a").to_string().trim_end_matches('.'), dt.format("%H:%M"))
            };
            let title_text = match sched.kind {
                ScheduleKind::Backup => format!("Siguiente: backup de {}", inst.name),
                ScheduleKind::Restart => format!("Siguiente: reinicio de {}", inst.name),
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .w_full()
                .flex_none()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(6.))
                .bg(paper3())
                .border_1()
                .border_color(navy())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w(px(0.))
                        .child(glyph("◷", navy(), 15.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .child(div().text_size(fs(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(title_text))
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(fs(8.))
                                        .text_color(mute())
                                        .child(format!("{next_label} · avisa 5 min antes · pospone si hay jugadores en pruebas")),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(MONO)
                        .text_size(fs(8.5))
                        .text_color(navy())
                        .child(countdown),
                )
        } else {
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .flex_none()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(6.))
                .bg(paper3())
                .border_1()
                .border_color(rule())
                .child(glyph("◷", mute(), 15.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().text_size(fs(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(ink_soft()).child("Sin tareas programadas"))
                        .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("Pulsa «＋ Nueva tarea» para programar un reinicio o un backup")),
                )
        };

        let table_header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(26.))
            .px(px(14.))
            .bg(paper2())
            .font_family(MONO)
            .text_size(fs(7.5))
            .text_color(mute())
            .child(div().flex_1().child("TAREA"))
            .child(div().w(px(150.)).child("PRÓXIMA"))
            .child(div().w(px(86.)).child("ESTADO"))
            .child(div().w(px(84.)).child(""));

        let rows: Vec<AnyElement> = mine
            .iter()
            .map(|s| {
                let sid = s.id;
                let enabled = s.enabled;
                let next = schedule::next_run(s, now);
                let same_day = next.date_naive() == now.date_naive();
                let next_label = if same_day {
                    format!("hoy {}", next.format("%H:%M"))
                } else {
                    format!("{} {}", next.format("%a").to_string().trim_end_matches('.'), next.format("%H:%M"))
                };
                let glyph_s = match s.kind {
                    ScheduleKind::Backup => "◈",
                    ScheduleKind::Restart => "↻",
                };
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .px(px(14.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(26.))
                                    .h(px(26.))
                                    .rounded(px(4.))
                                    .bg(paper3())
                                    .border_1()
                                    .border_color(rule_soft())
                                    .text_color(navy())
                                    .text_size(fs(11.))
                                    .child(glyph_s),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .min_w(px(0.))
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(s.label()))
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(8.))
                                            .text_color(mute())
                                            .child(format!("{} · {}", s.days_label(), s.time_label())),
                                    ),
                            ),
                    )
                    .child(div().flex_none().w(px(150.)).font_family(MONO).text_size(fs(8.5)).text_color(ink_soft()).child(next_label))
                    .child(
                        div()
                            .flex_none()
                            .w(px(86.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("sched-toggle-{sid}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(18.))
                                    .px(px(7.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(if enabled { navy() } else { rule_soft() })
                                    .bg(if enabled { ok_bg() } else { warn_bg() })
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(if enabled { navy() } else { mute() })
                                    .cursor_pointer()
                                    .child(if enabled { "activo" } else { "pausado" })
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.state.toggle_schedule(sid);
                                        let now_on = this.state.schedules.iter().any(|s| s.id == sid && s.enabled);
                                        this.state.toast_ok(if now_on { "Tarea activada" } else { "Tarea pausada" });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_1()
                            .flex_none()
                            .w(px(84.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("sched-run-{sid}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(11.))
                                    .border_1()
                                    .border_color(rule_soft())
                                    .bg(paper3())
                                    .text_color(navy())
                                    .text_size(fs(8.))
                                    .cursor_pointer()
                                    .hover(|s| s.border_color(navy()))
                                    .child("▶")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.state.run_schedule_now(sid);
                                        let running = this.state.running.contains_key(&id);
                                        let is_restart = this.state.schedules.iter().any(|s| s.id == sid && s.kind == ScheduleKind::Restart);
                                        if is_restart && !running {
                                            this.state.toast_err("La instancia no está en marcha");
                                        } else {
                                            this.state.toast_ok("Tarea lanzada");
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("sched-del-{sid}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(4.))
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(red())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(err_bg()))
                                    .child("✕")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.state.remove_schedule(sid);
                                        this.state.toast_ok("Tarea eliminada");
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element()
            })
            .collect();

        let table = card()
            .w_full()
            .flex_none()
            .child(table_header)
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(14.))
                        .py(px(18.))
                        .text_size(fs(9.5))
                        .text_color(mute())
                        .child("Sin tareas programadas. Crea un reinicio o un backup con hora y días de la semana."),
                )
            })
            .children(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(14.))
                    .py(px(7.))
                    .font_family(MONO)
                    .text_size(fs(7.5))
                    .text_color(mute())
                    .child(format!("{active_count} activas · {paused_count} pausadas"))
                    .child("clic en el estado para activar o pausar"),
            );

        let runs: Vec<&crate::state::Event> = self
            .state
            .events
            .iter()
            .filter(|e| {
                e.instance_id == Some(id)
                    && (e.kind == "backup"
                        || e.kind == "error"
                        || e.message.to_ascii_lowercase().contains("reinicio")
                        || e.message.to_ascii_lowercase().contains("programad")
                        || e.message.to_ascii_lowercase().contains("pospuesto"))
            })
            .take(8)
            .collect();
        let run_rows: Vec<Div> = runs
            .iter()
            .map(|ev| {
                let failed = ev.kind == "error" || ev.message.to_ascii_lowercase().contains("fall");
                let color = if failed { red() } else { navy() };
                let time = Local
                    .timestamp_opt(ev.at, 0)
                    .single()
                    .map(|d| {
                        if d.date_naive() == now.date_naive() {
                            d.format("%H:%M").to_string()
                        } else {
                            d.format("%d/%m").to_string()
                        }
                    })
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .py(px(4.))
                    .child(div().flex_none().w(px(38.)).font_family(MONO).text_size(fs(7.5)).text_color(rule()).child(time))
                    .child(div().flex_none().mt(px(3.)).child(dot(color)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().text_size(fs(9.)).font_weight(FontWeight::MEDIUM).text_color(ink_soft()).child(short_event_title(&ev.message)))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(7.5))
                                    .text_color(if failed { red() } else { mute() })
                                    .child(if failed { "falló · revisa consola".to_string() } else { format!("ok · {}", ev.kind) }),
                            ),
                    )
            })
            .collect();

        let mut left = div()
            .id("sched-left")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(next_bar);
        if self.schedule_form_open {
            left = left.child(form);
        }
        left = left.child(table);

        let mut root_row = div().flex().flex_row().gap_3().flex_1().min_h(px(0.)).w_full().child(left);
        if self.schedule_runs_open {
            let rail = div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_none()
                .w(px(236.))
                .h_full()
                .px(px(14.))
                .py(px(12.))
                .bg(paper2())
                .border_l_1()
                .border_color(rule())
                .overflow_hidden()
                .child(label_section("ÚLTIMAS EJECUCIONES"))
                .when(run_rows.is_empty(), |d| {
                    d.child(div().text_size(fs(9.)).text_color(mute()).child("Todavía no se ha ejecutado ninguna tarea."))
                })
                .children(run_rows)
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p(px(10.))
                        .rounded(px(4.))
                        .bg(paper3())
                        .border_1()
                        .border_color(rule_soft())
                        .child(eyebrow("LO PROPIO DE CUBEDECK", navy()))
                        .child(
                            div()
                                .text_size(fs(9.))
                                .text_color(ink_soft())
                                .child("Si hay jugadores en una instancia de pruebas, el reinicio se pospone en vez de cortarlos."),
                        ),
                );
            root_row = root_row.child(rail);
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(header)
            .child(root_row)
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Red
    // -----------------------------------------------------------------

    fn instance_network_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        let port = inst.port;
        let occupied = ops::port_in_use(port);
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::resolve_dir(&root, &inst.dir);
        let props_text = fs::read_to_string(dir.join("server.properties")).unwrap_or_default();
        let props = mc::Properties::parse(&props_text);
        let rcon_on = props.get("enable-rcon").map(prop_bool).unwrap_or(false);
        let rcon_port = props
            .get("rcon.port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or_else(|| {
                let mut candidate = port.saturating_add(4);
                if candidate == port {
                    candidate = port.saturating_add(5);
                }
                candidate
            });
        let sharing: Vec<String> = self
            .state
            .board
            .instances
            .iter()
            .filter(|o| o.id != id && o.port == port)
            .map(|o| format!("{} ({})", o.name, o.state.label()))
            .collect();
        let proxy = self
            .state
            .board
            .instances
            .iter()
            .find(|o| {
                o.id != id
                    && (o.jar.to_ascii_lowercase().starts_with("velocity-")
                        || o.name.to_ascii_lowercase().contains("velocity"))
                    && (inst.project.is_none() || o.project == inst.project)
            })
            .cloned();
        let route_text = match &proxy {
            Some(p) => format!(
                "Ruta: jugador → 127.0.0.1:{} ({}) → {} 127.0.0.1:{port}. En local el jugador nunca ve el puerto del backend.",
                p.port, p.name, inst.name
            ),
            None => format!(
                "Ruta: jugador → 127.0.0.1:{port} ({}). En local el jugador se conecta directamente a esta instancia.",
                inst.name
            ),
        };

        // Cabecera fiel a Pencil: INSTANCIA · RED Y PUERTOS / Red de la instancia.
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · RED Y PUERTOS", navy()))
                    .child(title("Red de la instancia", 24.)),
            )
            .child(btn_primary(
                "net-assign-port",
                "＋ Asignar puerto",
                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    match this.state.assign_free_port(id) {
                        Ok(new_port) => {
                            if this.state.running.contains_key(&id) {
                                this.state.toast_ok(format!("Puerto {new_port} guardado; reinicia la instancia para aplicarlo"));
                            } else {
                                this.state.toast_ok(format!("Puerto cambiado a {new_port}"));
                            }
                        }
                        Err(e) => this.state.toast_err(e),
                    }
                    cx.notify();
                }),
            ));

        let route_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .flex_none()
            .px(px(14.))
            .py(px(9.))
            .rounded(px(4.))
            .bg(paper3())
            .border_1()
            .border_color(rule())
            .child(glyph("⇄", navy(), 13.))
            .child(div().font_family(MONO).text_size(fs(9.)).text_color(ink_soft()).child(route_text));

        let tunnel_message = format!(
            "Abrir un túnel requiere un servicio externo (por ejemplo playit.gg, ngrok o frp). CubeDeck no puede abrir puertos en tu router por ti.\n\n1. Instala o ejecuta el cliente del túnel que prefieras.\n2. Apúntalo a 127.0.0.1:{port} (el puerto de esta instancia).\n3. Comparte la dirección pública que te dé el túnel.\n\nEl puerto local sigue siendo 127.0.0.1:{port}."
        );
        let local_card = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .px(px(14.))
            .py(px(10.))
            .rounded(px(4.))
            .bg(paper3())
            .border_1()
            .border_color(rule())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .flex_1()
                    .min_w(px(0.))
                    .child(glyph("⇪", navy(), 14.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(fs(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink())
                                    .child(format!("127.0.0.1:{port} · sólo esta máquina")),
                            )
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.5))
                                    .text_color(mute())
                                    .child("En local no hay que abrir puertos. Para compartir una prueba se usa un túnel, no una IP pública."),
                            ),
                    ),
            )
            .child(btn_secondary(
                "net-tunnel",
                "⇪ Abrir túnel",
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_modal(
                        Modal::Info {
                            title: "Compartir por túnel".into(),
                            message: tunnel_message.clone(),
                        },
                        window,
                        cx,
                    );
                }),
            ));

        let mut reserved_port = port.saturating_add(1);
        if reserved_port == rcon_port || reserved_port == port {
            reserved_port = reserved_port.saturating_add(1);
        }
        let mut free_port = reserved_port.saturating_add(1);
        if free_port == rcon_port || free_port == port {
            free_port = free_port.saturating_add(1);
        }

        let net_row = |p: u16, iface: &str, usage: String, assigned: bool| -> AnyElement {
            div()
                .flex()
                .items_center()
                .w_full()
                .px(px(14.))
                .py(px(9.))
                .border_b_1()
                .border_color(rule_soft())
                .child(
                    div()
                        .flex_none()
                        .w(px(96.))
                        .font_family(MONO)
                        .text_size(fs(9.5))
                        .text_color(if assigned { navy() } else { mute() })
                        .child(format!(":{p}")),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(150.))
                        .font_family(MONO)
                        .text_size(fs(8.5))
                        .text_color(if assigned { ink_soft() } else { mute() })
                        .child(iface.to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .font_family(MONO)
                        .text_size(fs(9.))
                        .text_color(if assigned { ink_soft() } else { mute() })
                        .child(usage),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(110.))
                        .child(if assigned {
                            pill("asignado", ok_bg(), navy())
                        } else {
                            pill("libre", warn_bg(), mute())
                        }),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(40.))
                        .flex()
                        .justify_end()
                        .font_family(MONO)
                        .text_size(fs(9.))
                        .text_color(rule())
                        .child("···"),
                )
                .into_any_element()
        };

        let table_header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(26.))
            .px(px(14.))
            .bg(paper2())
            .font_family(MONO)
            .text_size(fs(7.5))
            .text_color(mute())
            .child(div().w(px(96.)).child("PUERTO"))
            .child(div().w(px(150.)).child("INTERFAZ"))
            .child(div().flex_1().child("USO"))
            .child(div().w(px(110.)).child(""))
            .child(div().w(px(40.)).child(""));

        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(net_row(
            port,
            "127.0.0.1",
            format!("primario · {}", if occupied { "en uso" } else { "libre" }),
            true,
        ));
        rows.push(net_row(
            rcon_port,
            "127.0.0.1",
            format!(
                "rcon · {}",
                if rcon_on && ops::port_in_use(rcon_port) {
                    "en uso"
                } else {
                    "libre"
                }
            ),
            rcon_on,
        ));
        rows.push(net_row(reserved_port, "0.0.0.0", "reservado · libre".to_string(), false));
        rows.push(net_row(free_port, "0.0.0.0", "libre".to_string(), false));

        let table_card = card()
            .w_full()
            .flex_none()
            .child(table_header)
            .children(rows);

        let mut col = div()
            .id("net-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .child(header)
            .child(route_bar)
            .child(local_card)
            .child(table_card);
        if !sharing.is_empty() {
            col = col.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .bg(err_bg())
                    .text_size(fs(9.5))
                    .text_color(red())
                    .child(format!(
                        "⚠ Dos instancias en el mismo puerto avisan antes de arrancar: {}",
                        sharing.join(", ")
                    )),
            );
        }
        col.into_any_element()
    }

    // -----------------------------------------------------------------
    // Arranque
    // -----------------------------------------------------------------

    fn sync_launch_inputs(&mut self, inst: &model::Instance) {
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::resolve_dir(&root, &inst.dir);
        let props = fs::read_to_string(dir.join("server.properties"))
            .map(|t| mc::Properties::parse(&t))
            .unwrap_or_default();
        let java = self.state.java_for(inst);
        self.set_text(Field::LaunchJava, java);
        self.set_text(Field::LaunchFlags, inst.flags.clone());
        self.set_text(Field::LaunchMemory, inst.memory_mb.to_string());
        self.set_text(Field::LaunchJar, inst.jar.clone());
        let port = props
            .get("server-port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(inst.port);
        self.set_text(Field::LaunchPort, port.to_string());
        self.set_text(
            Field::LaunchMaxPlayers,
            props.get("max-players").unwrap_or("20").to_string(),
        );
        let online = props.get("online-mode").map(prop_bool).unwrap_or(true);
        self.set_text(Field::LaunchOnlineMode, if online { "true" } else { "false" });
        self.set_text(
            Field::LaunchViewDistance,
            props.get("view-distance").unwrap_or("10").to_string(),
        );
        self.set_text(
            Field::LaunchDifficulty,
            props.get("difficulty").unwrap_or("normal").to_string(),
        );
        self.set_text(Field::LaunchMotd, props.get("motd").unwrap_or("").to_string());
        self.launch_for = Some(inst.id);
    }

    fn save_launch(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(inst) = self.state.board.find_instance(id).cloned() else {
            return;
        };
        let max_limit = self.state.board.settings.max_memory_mb;
        let memory = match self.text(&Field::LaunchMemory).trim().parse::<u32>() {
            Ok(m) if m > max_limit => {
                self.state
                    .toast_err(format!("La memoria supera el límite configurado ({max_limit} MB)."));
                cx.notify();
                return;
            }
            Ok(m) if m >= 256 => m,
            _ => {
                self.state
                    .toast_err("La memoria debe ser un número de MB (mínimo 256).".to_string());
                cx.notify();
                return;
            }
        };
        let port = match self.text(&Field::LaunchPort).trim().parse::<u16>() {
            Ok(p) if p > 0 => p,
            _ => {
                self.state
                    .toast_err("El puerto debe ser un número entre 1 y 65535.".to_string());
                cx.notify();
                return;
            }
        };
        if let Some(other) = self
            .state
            .board
            .instances
            .iter()
            .find(|o| o.id != id && o.port == port)
        {
            self.state.toast_err(format!("El puerto {port} ya lo usa {}.", other.name));
            cx.notify();
            return;
        }
        let max_players = match self.text(&Field::LaunchMaxPlayers).trim().parse::<u32>() {
            Ok(n) if (1..=1000).contains(&n) => n,
            _ => {
                self.state.toast_err("max-players debe ser un número entre 1 y 1000.".to_string());
                cx.notify();
                return;
            }
        };
        let view_distance = match self.text(&Field::LaunchViewDistance).trim().parse::<u32>() {
            Ok(n) if (3..=32).contains(&n) => n,
            _ => {
                self.state.toast_err("view-distance debe ser un número entre 3 y 32.".to_string());
                cx.notify();
                return;
            }
        };
        let difficulty = self.text(&Field::LaunchDifficulty).trim().to_ascii_lowercase();
        if !matches!(difficulty.as_str(), "peaceful" | "easy" | "normal" | "hard") {
            self.state
                .toast_err("difficulty debe ser peaceful, easy, normal o hard.".to_string());
            cx.notify();
            return;
        }
        let online_raw = self.text(&Field::LaunchOnlineMode).trim().to_ascii_lowercase();
        let online = match online_raw.as_str() {
            "true" | "1" | "yes" | "on" | "sí" | "si" => true,
            "false" | "0" | "no" | "off" => false,
            _ => {
                self.state
                    .toast_err("online-mode debe ser true o false.".to_string());
                cx.notify();
                return;
            }
        };
        let java = self.text(&Field::LaunchJava).trim().to_string();
        let flags = self.text(&Field::LaunchFlags).trim().to_string();
        let jar = self.text(&Field::LaunchJar).trim().to_string();
        let motd = self.text(&Field::LaunchMotd).trim().to_string();
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::resolve_dir(&root, &inst.dir);
        if jar.contains(['/', '\\']) || jar.contains("..") {
            self.state.toast_err("El jar debe ser un nombre de archivo dentro de la carpeta de la instancia.".to_string());
            cx.notify();
            return;
        }
        if !jar.is_empty() && !dir.join(&jar).is_file() {
            self.state
                .toast_err(format!("No existe el jar «{jar}» en la carpeta de la instancia."));
            cx.notify();
            return;
        }
        if let Some(entry) = self.state.board.instances.iter_mut().find(|i| i.id == id) {
            entry.java = java.clone();
            entry.flags = flags.clone();
            entry.memory_mb = memory;
            entry.port = port;
            entry.jar = jar.clone();
        }
        if let Some(store) = &self.state.store {
            if let Some(updated) = self.state.board.find_instance(id) {
                let _ = store.save_instance(updated);
            }
        }
        let path = dir.join("server.properties");
        let text = fs::read_to_string(&path).unwrap_or_default();
        let mut props = mc::Properties::parse(&text);
        props.set("server-port", &port.to_string());
        props.set("max-players", &max_players.to_string());
        props.set("online-mode", if online { "true" } else { "false" });
        props.set("view-distance", &view_distance.to_string());
        props.set("difficulty", &difficulty);
        props.set("motd", &motd);
        if !text.is_empty() || dir.is_dir() {
            let _ = fs::write(&path, props.render());
        }
        let running = self.state.running.contains_key(&id);
        self.state.log_event(
            Some(id),
            "info",
            &format!(
                "Arranque de {} guardado{}",
                inst.name,
                if running { " · reiniciando" } else { "" }
            ),
        );
        if let Some(updated) = self.state.board.find_instance(id).cloned() {
            self.sync_launch_inputs(&updated);
        }
        if running {
            self.state.stop_instance(id, true);
            self.state.toast_ok("Arranque guardado · reiniciando instancia…");
        } else {
            self.state.toast_ok("Arranque guardado · se aplicará al arrancar");
        }
        cx.notify();
    }

    fn instance_launch_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let id = inst.id;
        if self.launch_for != Some(id) {
            self.sync_launch_inputs(inst);
        }
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::resolve_dir(&root, &inst.dir);
        let props_text = fs::read_to_string(dir.join("server.properties")).unwrap_or_default();
        let props = mc::Properties::parse(&props_text);

        // Cabecera fiel a Pencil: INSTANCIA · ARRANQUE / Java, jar y variables.
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · ARRANQUE", navy()))
                    .child(title("Java, jar y variables", 24.)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "launch-save",
                        "▣ Guardar y reiniciar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| this.save_launch(id, cx)),
                    ))
                    .child(btn_secondary(
                        "launch-reset",
                        "↺ Restablecer",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if let Some(inst) = this.state.board.find_instance(id).cloned() {
                                this.sync_launch_inputs(&inst);
                                this.state.toast_ok("Cambios descartados");
                            }
                            cx.notify();
                        }),
                    )),
            );

        // ---- JAVA DE ESTA INSTANCIA ----
        let current_java = self.text(&Field::LaunchJava);
        let current_eff = if current_java.trim().is_empty() {
            self.state.board.settings.default_java.clone()
        } else {
            current_java.clone()
        };
        let mut java_rows: Vec<AnyElement> = Vec::new();
        let mut listed_current = false;
        let mut java_entries: Vec<(String, String, String)> = self
            .state
            .javas
            .iter()
            .take(6)
            .map(|j| (format!("{} {}", j.vendor, j.version), j.path.clone(), j.source.clone()))
            .collect();
        if let Some(pos) = java_entries
            .iter()
            .position(|(_, p, _)| p.eq_ignore_ascii_case(&current_eff))
        {
            listed_current = true;
            let _ = pos;
        }
        if !listed_current && !current_eff.trim().is_empty() {
            let origin = if current_eff.eq_ignore_ascii_case("java") {
                "PATH".to_string()
            } else {
                "manual".to_string()
            };
            java_entries.insert(0, ("Java seleccionado".to_string(), current_eff.clone(), origin));
        }
        for (label, path, origin) in java_entries {
            let selected = current_eff.eq_ignore_ascii_case(&path);
            let click_path = path.clone();
            java_rows.push(
                div()
                    .id(SharedString::from(format!("launch-java-{path}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .px(px(14.))
                    .py(px(7.))
                    .when(selected, |d| d.bg(ok_bg()))
                    .cursor_pointer()
                    .hover(|s| s.bg(hover_bg()))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(if selected { navy() } else { rule() })
                            .bg(paper3())
                            .when(selected, |d| d.child(div().w(px(6.)).h(px(6.)).rounded(px(3.)).bg(navy()))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(180.))
                            .font_family(DISPLAY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(fs(10.))
                            .text_color(ink())
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(path.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(origin),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_text(Field::LaunchJava, click_path.clone());
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let detected = self.state.javas.len();
        let java_card = card()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px(px(14.))
                    .py(px(9.))
                    .child(label_section("JAVA DE ESTA INSTANCIA"))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(format!("{detected} detectados · puedes elegir otro")),
                    ),
            )
            .child(
                div()
                    .px(px(14.))
                    .pb(px(6.))
                    .child(
                        div()
                            .id("launch-pick-java")
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .px(px(12.))
                            .py(px(7.))
                            .rounded(px(4.))
                            .border_1()
                            .border_dashed()
                            .border_color(rule())
                            .cursor_pointer()
                            .hover(|s| s.border_color(navy()).bg(hover_bg()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(glyph("▭", navy(), 12.))
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(9.))
                                            .text_color(navy())
                                            .child("Elegir un Java manualmente…"),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(mute())
                                    .child("abre el explorador"),
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.pick_file("Elegir java.exe", cx, |this, path, _cx| {
                                    this.set_text(Field::LaunchJava, path.to_string_lossy().to_string());
                                });
                            })),
                    ),
            )
            .when(!java_rows.is_empty(), |d| d.child(div().w_full().h(px(1.)).bg(rule_soft())))
            .children(java_rows);

        // ---- COMANDO GENERADO ----
        let java_display = self.text(&Field::LaunchJava);
        let java_trim = java_display.trim();
        let program = if java_trim.is_empty() || java_trim.eq_ignore_ascii_case("java") || java_trim.eq_ignore_ascii_case("java.exe") {
            "java".to_string()
        } else {
            let file_name = std::path::Path::new(java_trim)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| java_trim.to_string());
            if file_name.eq_ignore_ascii_case("java.exe") || file_name.eq_ignore_ascii_case("java") {
                "java".to_string()
            } else if java_trim.contains(' ') {
                format!("\"{java_trim}\"")
            } else {
                java_trim.to_string()
            }
        };
        let memory_live = self
            .text(&Field::LaunchMemory)
            .trim()
            .parse::<u32>()
            .unwrap_or(inst.memory_mb);
        let flags_live = self.text(&Field::LaunchFlags);
        let jar_live_raw = self.text(&Field::LaunchJar);
        let jar_live = if jar_live_raw.trim().is_empty() {
            "server.jar".to_string()
        } else {
            jar_live_raw.trim().to_string()
        };
        let mut cmd_parts = vec![program, format!("-Xmx{memory_live}M")];
        for flag in flags_live.split_whitespace() {
            cmd_parts.push(flag.to_string());
        }
        cmd_parts.push("-jar".to_string());
        cmd_parts.push(jar_live);
        cmd_parts.push("nogui".to_string());
        let command = cmd_parts.join(" ");
        let command_strip = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w_full()
            .flex_none()
            .px(px(14.))
            .py(px(9.))
            .rounded(px(4.))
            .bg(console_bg())
            .border_1()
            .border_color(console_rule())
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(7.5))
                    .text_color(console_dim())
                    .child("COMANDO GENERADO"),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(9.5))
                    .text_color(console_ink())
                    .child(command),
            );

        // ---- PESTAÑAS INTERNAS ----
        let launch_tabs: [(&str, u8); 3] = [
            ("Arranque (java -jar)", 0),
            ("server.properties", 1),
            ("Variables personalizadas", 2),
        ];
        let tabs_row = div()
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .flex_none()
            .border_b_1()
            .border_color(rule_soft())
            .children(
                launch_tabs
                    .into_iter()
                    .map(|(label, idx)| {
                        let active = self.launch_tab == idx;
                        div()
                            .id(SharedString::from(format!("launch-tab-{idx}")))
                            .px(px(12.))
                            .py(px(7.))
                            .border_b(px(2.))
                            .border_color(if active { navy() } else { rgba(0x00000000) })
                            .text_size(fs(10.))
                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if active { navy() } else { mute() })
                            .cursor_pointer()
                            .hover(|s| s.text_color(ink()))
                            .child(label)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.launch_tab = idx;
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>(),
            );

        // ---- TABLA DE VARIABLES ----
        let table_header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(26.))
            .px(px(14.))
            .bg(paper2())
            .font_family(MONO)
            .text_size(fs(7.5))
            .text_color(mute())
            .child(div().w(px(190.)).child("VARIABLE"))
            .child(div().flex_1().child("VALOR"))
            .child(div().w(px(170.)).flex().justify_end().child("ORIGEN"));

        let mut rows: Vec<AnyElement> = Vec::new();
        let row_label = |name: &str, value_el: AnyElement, origin: &str| -> AnyElement {
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .px(px(14.))
                .py(px(5.))
                .border_b_1()
                .border_color(rule_soft())
                .child(
                    div()
                        .flex_none()
                        .w(px(190.))
                        .font_family(MONO)
                        .text_size(fs(9.5))
                        .text_color(ink_soft())
                        .child(name.to_string()),
                )
                .child(div().flex_1().min_w(px(0.)).child(value_el))
                .child(
                    div()
                        .flex_none()
                        .w(px(170.))
                        .flex()
                        .justify_end()
                        .font_family(MONO)
                        .text_size(fs(8.))
                        .text_color(mute())
                        .child(origin.to_string()),
                )
                .into_any_element()
        };
        let readonly_value = |value: &str| -> AnyElement {
            div()
                .flex()
                .items_center()
                .w_full()
                .h(px(30.))
                .px(px(9.))
                .rounded(px(4.))
                .bg(paper3())
                .border_1()
                .border_color(rule_soft())
                .font_family(MONO)
                .text_size(fs(10.))
                .text_color(mute())
                .whitespace_nowrap()
                .overflow_hidden()
                .child(value.to_string())
                .into_any_element()
        };

        let custom_rows: Vec<(String, String)> = props
            .entries()
            .into_iter()
            .filter(|(k, _)| !is_known_server_property(k))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();

        let tab = self.launch_tab;
        if tab == 0 || tab == 1 {
            if tab == 0 {
                let el = self.render_input(Field::LaunchJar, "server.jar", 0., true, cx);
                rows.push(row_label("jar", el, "arranque"));
                let el = self.render_input(Field::LaunchMemory, "2048", 0., true, cx);
                rows.push(row_label("memory", el, "arranque · MB"));
                let el = self.render_input(Field::LaunchFlags, "-XX:+UseG1GC …", 0., true, cx);
                rows.push(row_label("jvm.flags", el, "arranque"));
                rows.push(row_label("nogui", readonly_value("true"), "arranque"));
            }
            let el = self.render_input(Field::LaunchPort, "25565", 0., true, cx);
            rows.push(row_label("server-port", el, "server.properties"));
            let el = self.render_input(Field::LaunchOnlineMode, "true", 0., true, cx);
            rows.push(row_label("online-mode", el, "server.properties"));
            let el = self.render_input(Field::LaunchMaxPlayers, "20", 0., true, cx);
            rows.push(row_label("max-players", el, "server.properties"));
            let el = self.render_input(Field::LaunchViewDistance, "10", 0., true, cx);
            rows.push(row_label("view-distance", el, "server.properties"));
            let el = self.render_input(Field::LaunchDifficulty, "normal", 0., true, cx);
            rows.push(row_label("difficulty", el, "server.properties"));
            let el = self.render_input(Field::LaunchMotd, "A Minecraft Server", 0., true, cx);
            rows.push(row_label("motd", el, "server.properties"));
        }
        if tab == 0 || tab == 2 {
            if custom_rows.is_empty() && tab == 2 {
                rows.push(
                    div()
                        .px(px(14.))
                        .py(px(16.))
                        .text_size(fs(9.5))
                        .text_color(mute())
                        .child("Sin variables personalizadas. Pulsa «Añadir variable» para escribir una clave=valor en server.properties.")
                        .into_any_element(),
                );
            }
            for (k, v) in &custom_rows {
                rows.push(row_label(k, readonly_value(v), "personalizada"));
            }
        }
        if tab == 1 {
            let extra: Vec<(String, String)> = props
                .entries()
                .into_iter()
                .filter(|(k, _)| {
                    is_known_server_property(k)
                        && !matches!(
                            *k,
                            "server-port"
                                | "online-mode"
                                | "max-players"
                                | "view-distance"
                                | "difficulty"
                                | "motd"
                        )
                })
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            for (k, v) in &extra {
                rows.push(row_label(k, readonly_value(v), "server.properties"));
            }
        }

        let table_card = card().w_full().flex_none().child(table_header).children(rows);

        // ---- PIE: añadir variable ----
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .flex_none()
            .pt(px(2.))
            .child(btn_secondary(
                "launch-add-variable",
                "＋ Añadir variable",
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_text(Field::ModalInput, "");
                    let hint = "Escribe clave=valor. Se guarda en server.properties; si la clave no está en el panel se marca como personalizada.".to_string();
                    this.open_modal(
                        Modal::Prompt {
                            title: "Añadir variable".into(),
                            hint,
                            action: PromptAction::AddVariable { instance_id: id },
                        },
                        window,
                        cx,
                    );
                }),
            ))
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child("las personalizadas sobrescriben a server.properties"),
            );

        div()
            .id("launch-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .child(header)
            .child(java_card)
            .child(command_strip)
            .child(tabs_row)
            .child(table_card)
            .child(footer)
            .into_any_element()
    }

    // -----------------------------------------------------------------
    // Actividad
    // -----------------------------------------------------------------

    fn instance_activity_view(&mut self, inst: &model::Instance, cx: &mut Context<Self>) -> AnyElement {
        let _ = cx;
        let id = inst.id;
        let rows: Vec<Div> = self
            .state
            .events
            .iter()
            .filter(|e| e.instance_id == Some(id))
            .take(100)
            .map(|ev| {
                let level = crate::state::level_for_kind(&ev.kind);
                let color = match level {
                    mc::Level::Error => red(),
                    mc::Level::Warn => amber(),
                    _ => navy(),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .px(px(12.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).w(px(60.)).child(crate::state::stamp_for(ev.at)))
                    .child(dot(color))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).w(px(56.)).child(level.label()))
                    .child(div().text_size(fs(10.)).text_color(ink_soft()).flex_1().child(ev.message.clone()))
                    .child(chip(ev.kind.clone()))
            })
            .collect();
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(eyebrow("INSTANCIA · ACTIVIDAD", navy()))
                    .child(title("Actividad de la instancia", 24.)),
            );
        let body = card()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .bg(paper2())
                    .child(label_section(format!("ACTIVIDAD DE {} · ÚLTIMOS 100 EVENTOS", inst.name.to_uppercase())))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("persistido en SQLite")),
            )
            .when(rows.is_empty(), |d| {
                d.child(div().p(px(18.)).text_size(fs(10.)).text_color(mute()).child("Sin eventos registrados para esta instancia."))
            })
            .child(div().id("inst-activity-list").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().children(rows))
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(header)
            .child(body)
            .into_any_element()
    }
}

trait BoardExt {
    fn find_project_opt(&self, id: Option<i64>) -> Option<&model::Project>;
}

impl BoardExt for model::Board {
    fn find_project_opt(&self, id: Option<i64>) -> Option<&model::Project> {
        id.and_then(|pid| self.find_project(pid))
    }
}

fn prop_bool(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on" | "sí" | "si"
    )
}

fn is_known_server_property(key: &str) -> bool {
    matches!(
        key,
        "motd"
            | "server-port"
            | "max-players"
            | "online-mode"
            | "level-name"
            | "gamemode"
            | "difficulty"
            | "allow-nether"
            | "view-distance"
            | "simulation-distance"
            | "spawn-protection"
            | "pvp"
            | "enable-command-block"
            | "white-list"
            | "enforce-secure-profile"
            | "enable-status"
            | "enable-rcon"
            | "rcon.port"
            | "rcon.password"
    )
}

fn short_event_title(message: &str) -> String {
    let trimmed = message.trim();
    let mut out: String = trimmed.chars().take(42).collect();
    if trimmed.chars().count() > 42 {
        out.push('…');
    }
    out
}

fn friendly_backup_name(file_name: &str, kind: &str) -> String {
    let label = if kind == "auto" { "auto" } else { "manual" };
    let stem = file_name.strip_suffix(".zip").unwrap_or(file_name);
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() >= 2 && parts[0].len() == 8 && parts[1].len() == 6 {
        return format!(
            "{label} · {}/{}/{} {}:{}",
            &parts[0][6..8],
            &parts[0][4..6],
            &parts[0][0..4],
            &parts[1][0..2],
            &parts[1][2..4]
        );
    }
    format!("{label} · {stem}")
}

fn friendly_time(at: std::time::SystemTime, now: chrono::DateTime<chrono::Local>) -> String {
    let dt: chrono::DateTime<chrono::Local> = at.into();
    if dt.date_naive() == now.date_naive() {
        format!("hoy {}", dt.format("%H:%M"))
    } else {
        dt.format("%d/%m %H:%M").to_string()
    }
}

/// Rejilla de solo lectura para el visor SQLite: cabecera de columnas y filas.
fn db_grid(columns: &[String], rows: &[Vec<String>]) -> Div {
    let head = div()
        .flex()
        .items_center()
        .gap_2()
        .flex_none()
        .px(px(10.))
        .py(px(5.))
        .bg(paper2())
        .border_b_1()
        .border_color(rule_soft())
        .children(columns.iter().map(|c| {
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .font_family(MONO)
                .text_size(fs(8.))
                .text_color(mute())
                .child(c.clone())
        }));
    let body: Vec<AnyElement> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_none()
                .px(px(10.))
                .py(px(4.))
                .when(i % 2 == 1, |d| d.bg(paper2()))
                .border_b_1()
                .border_color(rule_soft())
                .children(r.iter().map(|v| {
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .font_family(MONO)
                        .text_size(fs(8.5))
                        .text_color(ink_soft())
                        .child(v.clone())
                }))
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .child(head)
        .child(
            div()
                .id("db-grid-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .when(rows.is_empty(), |d| {
                    d.child(div().p(px(10.)).text_size(fs(9.)).text_color(mute()).child("Sin filas."))
                })
                .children(body),
        )
}

/// Tarjeta de error para el visor SQLite.
fn db_error_box(view: &dbview::DbView) -> Option<AnyElement> {
    view.error.as_ref().map(|e| {
        div()
            .m(px(8.))
            .p(px(9.))
            .rounded(px(4.))
            .bg(err_bg())
            .border_1()
            .border_color(red())
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(red()).child("ERROR SQLITE"))
            .child(div().text_size(fs(9.)).text_color(ink_soft()).child(e.clone()))
            .into_any_element()
    })
}

/// Copia los archivos soltados sobre la vista Archivos. Los .jar van a
/// `jar_target` (normalmente `<dir>/plugins`) cuando se sueltan fuera de
/// plugins; el resto va a `dir`. Devuelve (en_esta_carpeta, jars_en_plugins,
/// ignorados, errores).
fn copy_dropped_files(
    paths: &[std::path::PathBuf],
    dir: &Path,
    jar_target: Option<&Path>,
) -> (Vec<String>, Vec<String>, usize, Vec<String>) {
    let mut here = Vec::new();
    let mut jars = Vec::new();
    let mut skipped = 0usize;
    let mut errors = Vec::new();
    for p in paths {
        if !p.is_file() {
            skipped += 1;
            continue;
        }
        let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        let is_jar = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("jar"))
            .unwrap_or(false);
        let dest_dir = if is_jar {
            jar_target.unwrap_or(dir)
        } else {
            dir
        };
        if let Err(e) = fs::create_dir_all(dest_dir) {
            errors.push(format!("{e}"));
            continue;
        }
        match fs::copy(p, dest_dir.join(&name)) {
            Ok(_) => {
                if is_jar && jar_target.is_some() {
                    jars.push(name);
                } else {
                    here.push(name);
                }
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    (here, jars, skipped, errors)
}

#[cfg(test)]
mod drop_tests {
    use super::*;

    #[test]
    fn dropped_files_route_jars_to_plugins_and_keep_the_rest() {
        let base = std::env::temp_dir().join(format!("cubedeck_drop_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        let dst = base.join("inst");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("notas.txt"), "hola").unwrap();
        fs::write(src.join("AuroraCore-1.4.jar"), b"jar").unwrap();
        let carpeta = src.join("carpeta");
        fs::create_dir_all(&carpeta).unwrap();

        let (here, jars, skipped, errors) = copy_dropped_files(
            &[
                src.join("notas.txt"),
                src.join("AuroraCore-1.4.jar"),
                carpeta.clone(),
            ],
            &dst,
            Some(&dst.join("plugins")),
        );
        assert_eq!(here, vec!["notas.txt"]);
        assert_eq!(jars, vec!["AuroraCore-1.4.jar"]);
        assert_eq!(skipped, 1);
        assert!(errors.is_empty());
        assert!(dst.join("notas.txt").is_file());
        assert!(dst.join("plugins").join("AuroraCore-1.4.jar").is_file());

        // Dentro de plugins, un .jar se queda en la carpeta actual.
        let (here2, jars2, _, _) = copy_dropped_files(
            &[src.join("AuroraCore-1.4.jar")],
            &dst.join("plugins"),
            None,
        );
        assert_eq!(here2, vec!["AuroraCore-1.4.jar"]);
        assert!(jars2.is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}