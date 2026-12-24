//! Log unificado: consolas y eventos mezclados con filtro por instancia,
//! gravedad y texto.

use std::collections::HashMap;
use std::fs;

use chrono::Local;
use gpui::prelude::*;
use gpui::{div, px, rgb, AnyElement, ClickEvent, Context, Div, SharedString, Window};

use super::home::state_color;
use super::project::level_color;
use super::widgets::*;
use super::*;
use crate::state::{level_for_kind, LogLine};
use crate::theme::*;
use mc::Level;

fn bucket(level: Level) -> usize {
    match level {
        Level::Error => 0,
        Level::Warn => 1,
        _ => 2,
    }
}

impl CubeDeck {
    fn log_filtered(&self) -> Vec<&LogLine> {
        let text = self.text(&Field::LogFilter).to_lowercase();
        self.state
            .log
            .iter()
            .filter(|line| {
                if let Some(id) = self.log_instance {
                    if line.instance_id != Some(id) {
                        return false;
                    }
                }
                if !self.log_levels[bucket(line.level)] {
                    return false;
                }
                if !text.is_empty() {
                    let hit = line.message.to_lowercase().contains(&text)
                        || line.source.to_lowercase().contains(&text);
                    if !hit {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn view_logs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        let instances = self.state.board.instances.clone();
        let filter_text = self.text(&Field::LogFilter);

        // Pills de instancia
        let mut pills: Vec<AnyElement> = Vec::new();
        let all_active = self.log_instance.is_none();
        pills.push(
            div()
                .id("log-all")
                .flex()
                .items_center()
                .gap_1()
                .h(px(24.))
                .px(px(9.))
                .rounded(px(12.))
                .border_1()
                .border_color(if all_active { navy() } else { rule_soft() })
                .bg(if all_active { paper3() } else { paper() })
                .font_family(MONO)
                .text_size(px(8.5))
                .text_color(if all_active { ink() } else { mute() })
                .cursor_pointer()
                .child("● Todos")
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.log_instance = None;
                    cx.notify();
                }))
                .into_any_element(),
        );
        for inst in &instances {
            let id = inst.id;
            let active = self.log_instance == Some(id);
            pills.push(
                div()
                    .id(SharedString::from(format!("log-inst-{id}")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(24.))
                    .px(px(9.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(if active { navy() } else { rule_soft() })
                    .bg(if active { paper3() } else { paper() })
                    .font_family(MONO)
                    .text_size(px(8.5))
                    .text_color(if active { ink() } else { mute() })
                    .cursor_pointer()
                    .child(dot(state_color(inst.state)))
                    .child(inst.name.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.log_instance = if this.log_instance == Some(id) { None } else { Some(id) };
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let level_pills: Vec<AnyElement> = [("ERROR", 0usize, red()), ("WARN", 1, rgb(0x9A6A12)), ("INFO", 2, navy())]
            .into_iter()
            .map(|(label, idx, color)| {
                let on = self.log_levels[idx];
                div()
                    .id(SharedString::from(format!("log-level-{label}")))
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .px(px(10.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(if on { color } else { rule_soft() })
                    .bg(if on { paper3() } else { paper() })
                    .font_family(MONO)
                    .text_size(px(8.5))
                    .text_color(if on { color } else { rule() })
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.log_levels[idx] = !this.log_levels[idx];
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let filter_input = self.render_input(Field::LogFilter, "filtrar la línea de tiempo…", 210., false, cx);

        let top = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .w_full()
            .h(px(46.))
            .px(px(PAD_X))
            .bg(paper())
            .border_b_1()
            .border_color(rule_soft())
            .children(pills)
            .child(div().w(px(1.)).h(px(20.)).bg(rule_soft()).mx(px(2.)))
            .children(level_pills)
            .child(div().flex_1())
            .child(div().flex().items_center().gap_1().child(glyph("⌕", mute(), 12.)).child(filter_input));

        let filtered = self.log_filtered();
        let shown: Vec<&LogLine> = filtered.iter().rev().take(400).copied().collect();
        let row_els: Vec<Div> = shown
            .iter()
            .map(|line| {
                let is_error = line.level == Level::Error;
                let is_warn = line.level == Level::Warn;
                let is_event = line.source == "cubedeck";
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(12.))
                    .py(px(3.))
                    .font_family(MONO)
                    .text_size(px(8.5))
                    .when(is_error, |d| d.bg(rgb(0x2B1619)))
                    .when(!is_error && is_warn, |d| d.bg(rgb(0x1B1A16)))
                    .child(div().flex_none().w(px(54.)).text_color(console_dim()).child(line.stamp.clone()))
                    .child(
                        div()
                            .flex_none()
                            .w(px(100.))
                            .text_color(if is_event { rgb(0x7DB7D9) } else if is_error { console_error() } else if is_warn { console_warn() } else { console_info() })
                            .when(is_event, |d| d.child("[cubedeck]"))
                            .when(!is_event, |d| d.child(line.source.clone())),
                    )
                    .child(div().flex_none().w(px(40.)).text_color(level_color(line.level)).child(line.level.label()))
                    .child(div().flex_1().min_w(px(0.)).text_color(level_color(line.level)).child(line.message.clone()))
            })
            .collect();

        let console_area = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .p(px(12.))
            .child(
                console_panel()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_none()
                            .h(px(24.))
                            .px(px(12.))
                            .bg(console_head())
                            .border_b_1()
                            .border_color(console_rule())
                            .font_family(MONO)
                            .text_size(px(7.5))
                            .text_color(console_dim())
                            .child(div().w(px(54.)).child("HORA"))
                            .child(div().w(px(100.)).child("ORIGEN"))
                            .child(div().w(px(40.)).child("NIVEL"))
                            .child(div().flex_1().child("MENSAJE")),
                    )
                    .child(
                        div()
                            .id("logs-list")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .py(px(4.))
                            .when(row_els.is_empty(), |d| {
                                d.child(div().p(px(14.)).font_family(MONO).text_size(px(8.5)).text_color(console_dim()).child(
                                    "No hay líneas que coincidan con el filtro. Arranca una instancia o cambia los filtros.",
                                ))
                            })
                            .children(row_els),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_none()
                            .h(px(24.))
                            .px(px(12.))
                            .bg(console_head())
                            .border_t_1()
                            .border_color(console_rule())
                            .font_family(MONO)
                            .text_size(px(8.))
                            .text_color(console_dim())
                            .child(format!("{} de {} eventos · {} mostrados", filtered.len(), self.state.log.len(), shown.len()))
                            .child("consolas y eventos ordenados por hora"),
                    ),
            );

        // Agrupación de errores y avisos
        let mut groups: Vec<(String, usize, usize, String)> = Vec::new();
        for line in &filtered {
            if !matches!(line.level, Level::Error | Level::Warn) {
                continue;
            }
            let key: String = line.message.chars().take(64).collect();
            if let Some(entry) = groups.iter_mut().find(|(m, _, _, _)| *m == key) {
                entry.1 += 1;
                if line.level == Level::Error {
                    entry.2 += 1;
                }
            } else {
                groups.push((
                    key,
                    if line.level == Level::Warn { 1 } else { 0 },
                    if line.level == Level::Error { 1 } else { 0 },
                    if line.source == "cubedeck" { "cube".into() } else { line.source.clone() },
                ));
            }
        }
        groups.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)));
        let group_rows: Vec<Div> = groups
            .iter()
            .take(5)
            .map(|(msg, warns, errors, source)| {
                let total = warns + errors;
                let color = if *errors > 0 { red() } else { rgb(0x9A6A12) };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .w_full()
                    .p(px(8.))
                    .rounded(px(4.))
                    .bg(paper3())
                    .border_1()
                    .border_color(color)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .child(div().font_family(MONO).text_size(px(8.5)).text_color(ink()).truncate().child(msg.clone()))
                            .child(div().font_family(MONO).text_size(px(8.)).text_color(color).child(source.clone())),
                    )
                    .child(div().font_family(MONO).text_size(px(7.5)).text_color(mute()).child(format!("{total} ocurrencias · {errors} error(es)")))
            })
            .collect();

        let errors = filtered.iter().filter(|l| l.level == Level::Error).count();
        let warnings = filtered.iter().filter(|l| l.level == Level::Warn).count();
        let mut per_source: HashMap<String, usize> = HashMap::new();
        for line in &filtered {
            *per_source.entry(line.source.clone()).or_insert(0) += 1;
        }
        let busiest = per_source
            .into_iter()
            .max_by_key(|(_, n)| *n)
            .map(|(s, _)| s)
            .unwrap_or_else(|| "—".into());

        let mut export_lines: Vec<String> = Vec::new();
        for line in filtered.iter().rev() {
            export_lines.push(format!("{} {} {} {}", line.stamp, line.source, line.level.label(), line.message));
        }
        let export_text = export_lines.join("\n");

        let right = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_none()
            .w(px(262.))
            .h_full()
            .px(px(14.))
            .py(px(12.))
            .bg(paper())
            .border_l_1()
            .border_color(rule_soft())
            .child(label_section("ERRORES AGRUPADOS"))
            .when(group_rows.is_empty(), |d| {
                d.child(div().text_size(px(9.)).text_color(mute()).child("Sin errores ni avisos con los filtros actuales."))
            })
            .children(group_rows)
            .child(div().pt(px(6.)).child(hrule_soft()))
            .child(label_section("ESTA SESIÓN"))
            .child(kv_row("Eventos", format!("{}", self.state.log.len())))
            .child(kv_row("Errores", format!("{errors}")))
            .child(kv_row("Avisos", format!("{warnings}")))
            .child(kv_row("Más ruidosa", busiest))
            .child(kv_row("Instancias activas", format!("{}", self.state.running.len())))
            .child(div().flex_1())
            .child(btn_secondary(
                "logs-export",
                "⇩ Guardar sesión .log",
                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    let Some(root) = this.state.root.clone() else {
                        return;
                    };
                    let dir = root.join("logs");
                    let _ = fs::create_dir_all(&dir);
                    let file = dir.join(format!("session-{}.log", Local::now().format("%Y%m%d-%H%M%S")));
                    match fs::write(&file, export_text.as_bytes()) {
                        Ok(()) => {
                            this.state.toast_ok(format!("Sesión guardada en {}", file.display()));
                            this.state.log_event(None, "info", &format!("Log de sesión exportado: {}", file.display()));
                        }
                        Err(e) => this.state.toast_err(format!("No se pudo guardar el log: {e}")),
                    }
                    cx.notify();
                }),
            ));

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(top)
            .child(div().flex().flex_row().flex_1().min_h(px(0.)).w_full().child(console_area).child(right))
    }
}
