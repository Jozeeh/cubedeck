//! Vista de Inicio: cabecera, proyectos, instancias sueltas, resúmenes y rail.

use std::fs;

use chrono::{Local, TimeZone};
use gpui::prelude::*;
use gpui::{div, rgb, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window};

use super::widgets::*;
use crate::state::stamp_for;
use super::*;
use crate::theme::*;
use model::State;

pub fn provider_label(inst: &Instance) -> String {
    let jar = inst.jar.to_ascii_lowercase();
    if jar.starts_with("paper-") || jar == "server.jar" {
        "Paper".to_string()
    } else if jar.starts_with("velocity-") {
        "Velocity".to_string()
    } else if jar.starts_with("purpur-") {
        "Purpur".to_string()
    } else if jar.starts_with("fabric-") {
        "Fabric".to_string()
    } else if jar.starts_with("vanilla-") {
        "Vanilla".to_string()
    } else if jar.is_empty() {
        "Descargando".to_string()
    } else {
        "Servidor".to_string()
    }
}

pub fn kind_version(inst: &Instance) -> String {
    let kind = provider_label(inst);
    match ops::version_from_jar(&inst.jar) {
        Some(v) => format!("{kind} {v}"),
        None => kind,
    }
}

pub fn state_color(state: State) -> gpui::Rgba {
    match state {
        State::Running => navy(),
        State::Starting | State::Stopping => rgb(0x3E6E9B),
        State::Crashed => red(),
        State::Stopped => rule(),
    }
}

pub fn relative_time(at: i64) -> String {
    let now = Local::now().timestamp();
    let diff = (now - at).max(0);
    if diff < 60 {
        format!("hace {diff} s")
    } else if diff < 3600 {
        format!("hace {} min", diff / 60)
    } else if diff < 86_400 {
        format!("hace {} h", diff / 3600)
    } else {
        format!("hace {} d", diff / 86_400)
    }
}

impl CubeDeck {
    fn plugin_count_of(&self, inst: &Instance) -> usize {
        let Some(root) = &self.state.root else {
            return 0;
        };
        let dir = ops::resolve_dir(root, &inst.dir);
        let suffix = &self.state.board.settings.disable_suffix_plugin;
        jars::list_jars(&jars::plugins_dir(&dir), suffix).map(|v| v.len()).unwrap_or(0)
    }

    fn project_tags(&self, project_id: i64) -> Vec<String> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for inst in self.state.board.instances_of(project_id) {
            let kind = provider_label(inst).to_lowercase();
            if let Some(entry) = counts.iter_mut().find(|(k, _)| *k == kind) {
                entry.1 += 1;
            } else {
                counts.push((kind, 1));
            }
        }
        counts
            .into_iter()
            .map(|(k, n)| if n > 1 { format!("{k} ×{n}") } else { k })
            .collect()
    }

    fn add_plugin_from_disk(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.state.root.clone() else {
            return;
        };
        let target_dir = if let Some(id) = self.console_target() {
            self.state.board.find_instance(id).map(|inst| {
                jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir))
            })
        } else {
            None
        };
        let target_dir = match target_dir {
            Some(dir) => dir,
            None => match self.active_project.and_then(|pid| self.state.board.find_project(pid).cloned()) {
                Some(project) => root.join("library").join(ops::slugify(&project.name)),
                None => {
                    self.state.toast_err("Abre una instancia o un proyecto para añadir el plugin.");
                    return;
                }
            },
        };
        if let Err(e) = fs::create_dir_all(&target_dir) {
            self.state.toast_err(format!("No se pudo crear la carpeta de plugins: {e}"));
            return;
        }
        self.pick_file("Añadir plugin", cx, move |this, file, _cx| {
            let Some(file_name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
                return;
            };
            match fs::copy(&file, target_dir.join(&file_name)) {
                Ok(_) => {
                    if this.state.prefs.remove_jar_after_copy {
                        let _ = fs::remove_file(&file);
                    }
                    this.state.log_event(None, "info", &format!("Plugin añadido: {file_name} → {}", target_dir.display()));
                    this.state.toast_ok(format!("Plugin añadido: {file_name}"));
                }
                Err(e) => this.state.toast_err(format!("No se pudo copiar el plugin: {e}")),
            }
        });
    }

    fn import_folder(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.pick_folder("Importar instancia", cx, |this, folder, cx| {
            match this.state.import_instance(&folder) {
                Ok(id) => {
                    let name = this.instance_name(id);
                    this.state.toast_ok(format!("Instancia importada: {name}"));
                    this.activate_instance(id, InstSub::Resumen, cx);
                }
                Err(e) => this.state.toast_err(e),
            }
        });
    }

    pub fn view_home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        let total_instances = self.state.board.instances.len();
        let total_projects = self.state.board.projects.len();
        let running = self.state.board.running_count();
        let last_event = self
            .state
            .events
            .first()
            .map(|e| format!("último evento {} ({})", relative_time(e.at), e.kind))
            .unwrap_or_else(|| "sin actividad todavía".to_string());
        let java_line = match self.state.javas.first() {
            Some(j) => format!("Java {} detectado", j.major),
            None => "Sin Java detectado".to_string(),
        };

        let hero = div()
            .flex()
            .items_end()
            .justify_between()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_w(px(0.))
                    .child(eyebrow(
                        format!(
                            "SERVIDORES LOCALES · {total_instances} {} · {total_projects} {}",
                            if total_instances == 1 { "INSTANCIA" } else { "INSTANCIAS" },
                            if total_projects == 1 { "PROYECTO" } else { "PROYECTOS" }
                        ),
                        navy(),
                    ))
                    .child(title("Proyectos e instancias", 28.))
                    .child(
                        div()
                            .text_size(fs(10.))
                            .text_color(mute())
                            .child(format!("{running} de {total_instances} instancias en marcha · {last_event} · {java_line}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "home-new-project",
                        "+ Nuevo proyecto",
                        cx.listener(|this, _: &ClickEvent, window, cx| this.open_modal(Modal::NewProject, window, cx)),
                    ))
                    .child(btn_secondary(
                        "home-new-instance",
                        "▤ Nueva instancia",
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.start_new_wizard();
                            this.open_modal(Modal::Wizard, window, cx);
                        }),
                    ))
                    .child(btn_secondary(
                        "home-import",
                        "▭ Importar carpeta",
                        cx.listener(|this, _: &ClickEvent, window, cx| this.import_folder(window, cx)),
                    )),
            );

        // ---- Proyectos ----
        let project_cards: Vec<Div> = self
            .state
            .board
            .projects
            .clone()
            .iter()
            .map(|project| {
                let id = project.id;
                let instances = self.state.board.instances_of(id);
                let n = instances.len();
                let run = self.state.board.running_in(id);
                let last = self
                    .state
                    .events
                    .iter()
                    .find(|e| e.instance_id.map(|iid| instances.iter().any(|x| x.id == iid)).unwrap_or(false))
                    .map(|e| relative_time(e.at))
                    .unwrap_or_else(|| "sin actividad".to_string());
                let tags = self.project_tags(id);
                let name = project.name.clone();
                let desc = if project.description.is_empty() {
                    "Sin descripción".to_string()
                } else {
                    project.description.clone()
                };
                let tag_el: Vec<Div> = {
                    let mut v: Vec<Div> = tags.into_iter().map(chip).collect();
                    if v.is_empty() {
                        v.push(chip("vacío"));
                    }
                    v
                };
                card()
                    .flex_1()
                    .min_w(px(360.))
                    .p(px(16.))
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(chip("Proyecto"))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(mute())
                                    .child(format!("◈ {n} {}", if n == 1 { "instancia" } else { "instancias" })),
                            ),
                    )
                    .child(
                        div()
                            .font_family(DISPLAY)
                            .font_weight(FontWeight::BOLD)
                            .text_size(fs(17.))
                            .text_color(ink())
                            .child(name),
                    )
                    .child(div().text_size(fs(9.5)).text_color(mute()).child(desc))
                    .child(div().flex().flex_wrap().gap_1().children(tag_el))
                    .child(hrule_soft().pt(px(2.)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(dot(if run > 0 { navy() } else { rule() }))
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(8.))
                                            .text_color(mute())
                                            .child(format!("{run} / {n} en marcha · {last}")),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("open-project-{id}")))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .h(px(26.))
                                    .px(px(12.))
                                    .rounded(px(4.))
                                    .bg(navy())
                                    .text_color(paper3())
                                    .text_size(fs(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .cursor_pointer()
                                    .hover(|s| s.bg(navy_hover()))
                                    .child("→ Abrir")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                        this.open_project(id, ProjectSub::Instancias, cx);
                                    })),
                            ),
                    )
            })
            .collect();

        let projects_section = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label_section(format!("PROYECTOS · {total_projects}")))
                    .when(!self.state.board.projects.is_empty(), |d| {
                        d.child(
                            div()
                                .id("home-all-projects")
                                .text_size(fs(9.))
                                .text_color(navy())
                                .cursor_pointer()
                                .child("ver todos")
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    if let Some(p) = this.state.board.projects.first() {
                                        let id = p.id;
                                        this.open_project(id, ProjectSub::Instancias, cx);
                                    }
                                })),
                        )
                    }),
            )
            .when(project_cards.is_empty(), |d| {
                d.child(
                    card_pad()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(div().text_size(fs(10.)).text_color(mute()).child("Todavía no hay proyectos. Crea uno para agrupar instancias, plugins y backups.")),
                )
            })
            .child(div().flex().flex_row().flex_wrap().gap_3().items_start().children(project_cards));

        // ---- Instancias sueltas ----
        let loose = self.state.board.loose_instances().into_iter().cloned().collect::<Vec<_>>();
        let loose_count = loose.len();
        let _running_loose = loose.iter().filter(|i| i.state == State::Running).count();
        let loose_rows: Vec<AnyElement> = loose
            .iter()
            .map(|inst| {
                let id = inst.id;
                let plugins = self.plugin_count_of(inst);
                let kind_ver = kind_version(inst);
                let name = inst.name.clone();
                let port = inst.port;
                let state = inst.state;
                let suffix = self.state.board.settings.disable_suffix_plugin.clone();
                let _ = suffix;
                let busy = self.state.running.contains_key(&id) || matches!(state, State::Starting | State::Stopping);
                let downloading = self.state.downloads.get(&id).cloned();
                let active_time = self
                    .state
                    .running
                    .get(&id)
                    .map(|r| format!("activa {} s", r.started.elapsed().as_secs()))
                    .unwrap_or_else(|| match state {
                        State::Running => "en marcha".into(),
                        State::Crashed => "caída · revisar".into(),
                        State::Starting => "arrancando…".into(),
                        State::Stopping => "deteniendo…".into(),
                        _ => "detenida".into(),
                    });
                let dot_color = state_color(state);
                div()
                    .id(SharedString::from(format!("loose-row-{id}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .py(px(9.))
                    .px(px(4.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_instance(id, InstSub::Resumen, window, cx);
                    }))
                    .child(dot(dot_color))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().text_size(fs(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(name))
                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(kind_ver)),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .w(px(70.))
                            .child(format!(":{port}")),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .w(px(110.))
                            .child(match &downloading {
                                Some(label) => format!("jar · {label}"),
                                None => format!("{plugins} plugins"),
                            }),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(if state == State::Crashed { red() } else { mute() })
                            .child(active_time),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("loose-toggle-{id}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(if busy { navy() } else { rule() })
                            .bg(paper3())
                            .text_color(if busy { navy() } else { mute() })
                            .text_size(fs(9.))
                            .cursor_pointer()
                            .hover(|s| s.border_color(navy()))
                            .child(if busy { "■" } else { "▶" })
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.toggle_instance(id, window, cx);
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let instances_section = div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label_section(format!("INSTANCIAS SUELTAS · {loose_count}")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(btn_ghost(
                                "loose-start-all",
                                "iniciar todas",
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    let ids: Vec<i64> = this
                                        .state
                                        .board
                                        .instances
                                        .iter()
                                        .filter(|i| i.project.is_none() && i.state == State::Stopped)
                                        .map(|i| i.id)
                                        .collect();
                                    for id in ids {
                                        let outcome = this.state.try_start(id, true);
                                        if let StartOutcome::Failed(msg) = outcome {
                                            this.state.toast_err(msg);
                                            break;
                                        }
                                    }
                                    let _ = window;
                                    let _ = cx;
                                }),
                            ))
                            .child(btn_ghost(
                                "loose-manage",
                                "gestionar",
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    if let Some(first) = this.state.board.loose_instances().first().map(|i| i.id) {
                                        this.open_instance(first, InstSub::Resumen, _window, cx);
                                    } else {
                                        this.state.toast_ok("No hay instancias sueltas.");
                                    }
                                }),
                            )),
                    ),
            )
            .when(loose_rows.is_empty(), |d| {
                d.child(
                    div()
                        .py(px(10.))
                        .text_size(fs(10.))
                        .text_color(mute())
                        .child("Sin instancias sueltas: todas viven dentro de un proyecto."),
                )
            })
            .children(loose_rows);

        // ---- Resúmenes ----
        let java_rows: Vec<AnyElement> = {
            let mut rows = Vec::new();
            if let Some(j) = self.state.javas.first() {
                rows.push(kv_row(&format!("Java {} · {}", j.major, j.vendor), j.source.clone()));
            } else {
                rows.push(div().text_size(fs(9.5)).text_color(red()).child("⚠ Sin Java detectado en PATH, JAVA_HOME ni Program Files"));
            }
            let jar_ok = self
                .state
                .board
                .instances
                .iter()
                .filter(|i| {
                    self.state
                        .root
                        .as_ref()
                        .map(|r| ops::resolve_dir(r, &i.dir).join(&i.jar).is_file())
                        .unwrap_or(false)
                })
                .count();
            rows.push(kv_row("Instancias con jar", format!("{jar_ok} / {total_instances}")));
            rows.push(kv_row("Java detectados", format!("{}", self.state.javas.len())));
            if let Some(task) = self.state.schedules.first() {
                let n = self.state.schedules.len();
                rows.push(kv_row("Programaciones activas", format!("{n} · {task}", task = task.time_label())));
            }
            rows.into_iter().map(|d| d.into_any_element()).collect()
        };

        let now = Local::now();
        let mut upcoming: Vec<(chrono::DateTime<Local>, String, i64)> = self
            .state
            .schedules
            .iter()
            .filter(|s| s.enabled)
            .map(|s| {
                let name = self.instance_name(s.instance_id);
                (
                    crate::schedule::next_run(s, now),
                    format!("{} {}", s.kind.verb(), name),
                    s.instance_id,
                )
            })
            .collect();
        upcoming.sort_by_key(|(dt, _, _)| *dt);
        let task_rows: Vec<AnyElement> = if upcoming.is_empty() {
            vec![div()
                .py(px(6.))
                .text_size(fs(9.5))
                .text_color(mute())
                .child("Sin tareas programadas. Añádelas en Programaciones de cada instancia.")
                .into_any_element()]
        } else {
            upcoming
                .into_iter()
                .take(3)
                .map(|(dt, label, iid)| {
                    div()
                        .id(SharedString::from(format!("home-task-{iid}-{}", dt.timestamp())))
                        .flex()
                        .items_center()
                        .gap_2()
                        .py(px(3.))
                        .cursor_pointer()
                        .hover(|s| s.bg(paper2()))
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(fs(9.))
                                .text_color(navy())
                                .child(dt.format("%H:%M").to_string()),
                        )
                        .child(div().flex_1().text_size(fs(9.5)).text_color(ink_soft()).child(label))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.inst_sub = InstSub::Programaciones;
                            this.open_instance(iid, InstSub::Programaciones, window, cx);
                        }))
                        .into_any_element()
                })
                .collect()
        };

        let last_deploy = self.state.events.iter().find(|e| e.kind == "deploy").cloned();
        let deploy_rows: Vec<AnyElement> = match &last_deploy {
            Some(ev) => {
                let targets = self.state.prefs.deploy_targets.clone();
                let mut rows = vec![
                    div()
                        .text_size(fs(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink())
                        .child(ev.message.clone()),
                    div()
                        .font_family(MONO)
                        .text_size(fs(8.))
                        .text_color(mute())
                        .child(format!(
                            "{} · {} destinos configurados · {}",
                            relative_time(ev.at),
                            targets.len(),
                            stamp_for(ev.at)
                        )),
                ];
                if !targets.is_empty() {
                    rows.push(
                        div().flex().flex_wrap().gap_1().pt(px(2.)).children(
                            targets.into_iter().take(3).map(chip).collect::<Vec<_>>(),
                        ),
                    );
                }
                rows.into_iter().map(|d| d.into_any_element()).collect()
            }
            None => vec![div()
                .py(px(4.))
                .text_size(fs(9.5))
                .text_color(mute())
                .child("Todavía no se ha desplegado ninguna instancia. Configura destinos en Ajustes › Despliegue.")
                .into_any_element()],
        };

        let summary_card = |label: &str, glyph_str: &'static str, rows: Vec<AnyElement>| -> Div {
            card_pad()
                .flex_1()
                .min_w(px(240.))
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(label_section(label))
                        .child(glyph(glyph_str, navy(), 13.)),
                )
                .children(rows)
        };

        let bottom = div()
            .flex()
            .flex_row()
            .gap_3()
            .w_full()
            .items_start()
            .child(summary_card("PREFLIGHT", "✓", java_rows))
            .child(summary_card("PRÓXIMAS TAREAS", "◷", task_rows))
            .child(summary_card("ÚLTIMO DESPLIEGUE", "⇪", deploy_rows));

        let main = div()
            .id("home-scroll")
            .flex()
            .flex_col()
            .gap_4()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_y_scroll()
            .px(px(PAD_X))
            .py(px(16.))
            .child(hero)
            .child(projects_section)
            .child(instances_section)
            .child(bottom);

        // ---- Rail ----
        let actions: Vec<(&'static str, &'static str, &'static str, usize)> = vec![
            ("＋", "Crear proyecto", "Agrupa varias instancias", 0),
            ("▤", "Crear instancia", "Elige tipo, versión y puerto", 1),
            ("⧉", "Duplicar instancia", "Copia su carpeta", 2),
            ("⇩", "Importar instancia", "Desde una carpeta", 3),
            ("⬡", "Añadir plugin", "Al proyecto o instancia activa", 4),
        ];

        let action_rows: Vec<AnyElement> = actions
            .into_iter()
            .map(|(icon, label, desc, kind)| {
                div()
                    .id(SharedString::from(format!("rail-action-{kind}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .py(px(5.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(hover_bg()))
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
                            .border_color(rule_soft())
                            .text_color(navy())
                            .text_size(fs(11.))
                            .child(icon),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(label))
                            .child(div().text_size(fs(8.5)).text_color(mute()).child(desc)),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match kind {
                        0 => this.open_modal(Modal::NewProject, window, cx),
                        1 => {
                            this.start_new_wizard();
                            this.open_modal(Modal::Wizard, window, cx);
                        }
                        2 => {
                            if this.state.board.instances.is_empty() {
                                this.state.toast_ok("Todavía no hay instancias que duplicar.");
                            } else {
                                this.open_modal(Modal::PickInstanceToDuplicate, window, cx);
                            }
                        }
                        3 => this.import_folder(window, cx),
                        _ => this.add_plugin_from_disk(window, cx),
                    }))
                    .into_any_element()
            })
            .collect();

        let event_rows: Vec<AnyElement> = self
            .state
            .events
            .iter()
            .take(6)
            .map(|ev| {
                let color = match crate::state::level_for_kind(&ev.kind) {
                    mc::Level::Error => red(),
                    mc::Level::Warn => amber(),
                    _ => navy(),
                };
                let iid = ev.instance_id;
                div()
                    .id(SharedString::from(format!("rail-event-{}", ev.id)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .py(px(3.))
                    .when(iid.is_some(), |d| d.cursor_pointer().hover(|s| s.bg(hover_bg())))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(7.5))
                            .text_color(mute())
                            .w(px(34.))
                            .child(Local.timestamp_opt(ev.at, 0).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()),
                    )
                    .child(dot(color))
                    .child(div().flex_1().min_w(px(0.)).truncate().text_size(fs(9.)).text_color(ink_soft()).child(ev.message.clone()))
                    .when_some(iid, |d, id| {
                        d.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_instance(id, InstSub::Actividad, window, cx);
                        }))
                    })
                    .into_any_element()
            })
            .collect();

        let rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(RAIL_W))
            .h_full()
            .bg(paper2())
            .border_l_1()
            .border_color(rule_soft())
            .px(px(18.))
            .py(px(16.))
            .gap_2()
            .child(label_section("ACCIONES"))
            .children(action_rows)
            .child(div().pt(px(4.)).child(hrule_soft()))
            .child(label_section("ACTIVIDAD"))
            .when(event_rows.is_empty(), |d| {
                d.child(div().text_size(fs(9.)).text_color(mute()).child("Sin actividad todavía."))
            })
            .children(event_rows)
            .child(
                div()
                    .id("rail-open-logs")
                    .mt(px(2.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(fs(9.))
                    .text_color(navy())
                    .cursor_pointer()
                    .hover(|s| s.text_color(ink()))
                    .child("☰ Ver registro de logs →")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_tab(Tab::Logs, window, cx);
                    })),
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
                    .child(eyebrow("ATAJO", navy()))
                    .child(
                        div()
                            .text_size(fs(9.))
                            .text_color(ink_soft())
                            .child("Los .jar se guardan una sola vez por proyecto. Si una instancia necesita otra versión, se marca y se sincroniza por separado."),
                    ),
            );

        div().flex().flex_row().flex_1().min_h(px(0.)).w_full().child(main).child(rail)
    }
}
