//! Vista de proyecto: cabecera, sub-pestañas y biblioteca de plugins compartida.

use std::fs;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{div, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window};

use super::home::{kind_version, state_color};
use super::widgets::*;
use crate::state::stamp_for;
use super::*;
use crate::state::StartOutcome;
use crate::theme::*;
use model::State;

impl CubeDeck {
    pub fn project_library_dir(&self, project: &model::Project) -> PathBuf {
        let root = self.state.root.clone().unwrap_or_default();
        root.join("library").join(ops::slugify(&project.name))
    }

    pub fn deploy_instance_to_targets(&mut self, id: i64, cx: &mut Context<Self>) {
        let targets = self.state.prefs.deploy_targets.clone();
        if targets.is_empty() {
            self.state.toast_err("Añade un destino en Ajustes › Despliegue antes de desplegar.");
            cx.notify();
            return;
        }
        let name = self.instance_name(id);
        let with_backup = self.state.prefs.backup_before_deploy;
        if with_backup {
            self.state.spawn_backup(id, "auto");
        }
        for target in &targets {
            self.state.spawn_deploy(id, target.clone());
        }
        self.state.toast_ok(format!(
            "{}{name} en {} destinos…",
            if with_backup { "Backup automático + desplegando " } else { "Desplegando " },
            targets.len()
        ));
        cx.notify();
    }

    fn deploy_project(&mut self, pid: i64, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self.state.board.instances_of(pid).iter().map(|i| i.id).collect();
        if ids.is_empty() {
            self.state.toast_err("El proyecto no tiene instancias que desplegar.");
            cx.notify();
            return;
        }
        let targets = self.state.prefs.deploy_targets.clone();
        if targets.is_empty() {
            self.state.toast_err("Añade un destino en Ajustes › Despliegue antes de desplegar.");
            cx.notify();
            return;
        }
        if self.state.prefs.backup_before_deploy {
            for id in &ids {
                self.state.spawn_backup(*id, "auto");
            }
        }
        for id in &ids {
            for target in &targets {
                self.state.spawn_deploy(*id, target.clone());
            }
        }
        self.state.toast_ok(format!("Desplegando {} instancias en {} destinos…", ids.len(), targets.len()));
        cx.notify();
    }

    fn start_project(&mut self, pid: i64, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self
            .state
            .board
            .instances_of(pid)
            .iter()
            .filter(|i| !i.state.is_busy() && i.state != State::Running)
            .map(|i| i.id)
            .collect();
        if ids.is_empty() {
            self.state.toast_ok("No hay instancias detenidas en este proyecto.");
            cx.notify();
            return;
        }
        for id in ids {
            let outcome = self.state.try_start(id, false);
            match outcome {
                StartOutcome::Started(_) | StartOutcome::Restarting(_) => {}
                other => {
                    self.apply_start_outcome(other, window, cx);
                    break;
                }
            }
        }
        cx.notify();
    }

    fn project_sub_bar(&self, id: i64, cx: &mut Context<Self>) -> Div {
        let mut tabs: Vec<AnyElement> = Vec::new();
        for (sub, label) in PROJECT_SUBS {
            let active = self.project_sub == sub;
            tabs.push(
                div()
                    .id(SharedString::from(format!("project-sub-{}", label.to_lowercase())))
                    .flex()
                    .items_center()
                    .h_full()
                    .px(px(12.))
                    .border_b(px(2.))
                    .border_color(if active { navy() } else { rgba(0x00000000) })
                    .text_size(fs(10.5))
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_color(if active { navy() } else { mute() })
                    .cursor_pointer()
                    .hover(|s| s.text_color(ink()))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.project_sub = sub;
                        if sub == ProjectSub::Ajustes {
                            this.sync_project_inputs();
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let path = self
            .state
            .board
            .find_project(id)
            .map(|p| {
                let root = self.state.root.clone().unwrap_or_default();
                ops::project_dir(&root, p).to_string_lossy().to_string()
            })
            .unwrap_or_default();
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
            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(path))
    }

    pub fn view_project(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(project) = self.state.board.find_project(id).cloned() else {
            return div().flex().flex_col().flex_1().items_center().justify_center().child(empty_state(
                "Proyecto no encontrado",
                "Puede que se haya eliminado. Vuelve a Inicio para elegir otro.",
            ));
        };
        let instances = self.state.board.instances_of(id).into_iter().cloned().collect::<Vec<_>>();
        let n = instances.len();
        let run = self.state.board.running_in(id);
        let desc = if project.description.is_empty() {
            "Carpeta con varias instancias. Los jars y plugins se guardan una vez y se copian a cada servidor.".to_string()
        } else {
            project.description.clone()
        };

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .pt(px(14.))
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
                            .w(px(34.))
                            .h(px(34.))
                            .rounded(px(6.))
                            .bg(navy())
                            .text_color(paper3())
                            .text_size(fs(15.))
                            .child("⇪"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_family(DISPLAY)
                                            .font_weight(FontWeight::BOLD)
                                            .text_size(fs(22.))
                                            .text_color(ink())
                                            .child(project.name.clone()),
                                    )
                                    .child(chip(format!("{run} / {n} EN MARCHA"))),
                            )
                            .child(div().text_size(fs(9.5)).text_color(mute()).child(desc)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(btn_primary(
                        "proj-start",
                        "▶ Arrancar proyecto",
                        cx.listener(move |this, _: &ClickEvent, window, cx| this.start_project(id, window, cx)),
                    ))
                    .child(btn_secondary(
                        "proj-consoles",
                        "▤ Consolas",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.project_sub = ProjectSub::Consolas;
                            cx.notify();
                        }),
                    ))
                    .child(btn_secondary(
                        "proj-deploy",
                        "⇪ Desplegar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| this.deploy_project(id, cx)),
                    )),
            );

        let content: AnyElement = match self.project_sub {
            ProjectSub::Instancias => self.project_instances_view(id, &instances, window, cx),
            ProjectSub::Biblioteca => self.project_library_view(cx),
            ProjectSub::Consolas => self.project_consoles_view(id, &instances, cx),
            ProjectSub::Plugins => self.project_plugins_body(id, cx),
            ProjectSub::Backups => self.project_backups_view(&instances, cx),
            ProjectSub::Red => self.project_network_view(id, &instances, cx),
            ProjectSub::Actividad => self.project_activity_view(id, &instances, cx),
            ProjectSub::Ajustes => self.project_settings_view(id, &project, &instances, cx),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(self.project_sub_bar(id, cx))
            .child(
                div()
                    .id("project-scroll")
                    .flex()
                    .flex_col()
                    .gap_4()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(PAD_X))
                    .pb(px(20.))
                    .child(header)
                    .child(content),
            )
    }

    fn project_instances_view(&mut self, pid: i64, instances: &[model::Instance], window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = pid;
        let _ = window;
        let cards: Vec<Div> = instances
            .iter()
            .map(|inst| {
                let id = inst.id;
                let active = self.state.running.contains_key(&id) || inst.state == State::Running;
                let running = self.state.running.get(&id);
                let cpu = running.map(|r| format!("{:.0} %", r.cpu)).unwrap_or_else(|| "—".into());
                let mem = match running {
                    Some(r) if r.memory_bytes > 0 => format!("{} / {} MB", crate::state::format_bytes(r.memory_bytes), inst.memory_mb),
                    _ => format!("— / {} MB", inst.memory_mb),
                };
                let jug = match running {
                    Some(r) => format!("{} / 20", r.players.len()),
                    None => "— / 20".into(),
                };
                let plugin_count = self
                    .state
                    .root
                    .as_ref()
                    .map(|root| {
                        let dir = ops::resolve_dir(root, &inst.dir);
                        jars::list_jars(&jars::plugins_dir(&dir), &self.state.board.settings.disable_suffix_plugin)
                            .map(|v| v.len())
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                let warning = inst.state == State::Crashed;
                let state_label = inst.state.label().to_string();
                let state_col = state_color(inst.state);
                let name = inst.name.clone();
                let lower_jar = inst.jar.to_ascii_lowercase();
                let lower_name = inst.name.to_ascii_lowercase();
                let kind = if lower_jar.contains("velocity")
                    || lower_name.contains("velocity")
                    || lower_name.contains("proxy")
                {
                    "Proxy".to_string()
                } else {
                    "Backend".to_string()
                };
                let kv = kind_version(inst);
                let port = inst.port;
                let play_glyph = if active { "■" } else { "▶" };
                card()
                    .flex_1()
                    .min_w(px(250.))
                    .border_color(if active { navy() } else { rule() })
                    .when(active, |d| d.border_t(px(3.)))
                    .overflow_hidden()
                    .child(
                        div()
                            .id(SharedString::from(format!("proj-inst-{id}")))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(12.))
                            .cursor_pointer()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(chip(kind))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(dot(state_col))
                                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(state_label)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(fs(14.)).text_color(ink()).child(name))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(format!("{kv} · :{port}"))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .w_full()
                                    .px(px(8.))
                                    .py(px(6.))
                                    .rounded(px(3.))
                                    .bg(paper2())
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .child(eyebrow("CPU", mute()))
                                            .child(div().font_family(MONO).text_size(fs(9.)).text_color(ink_soft()).child(cpu)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .child(eyebrow("RAM", mute()))
                                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(ink_soft()).child(mem)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .child(eyebrow("JUG", mute()))
                                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(ink_soft()).child(jug)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(8.))
                                            .text_color(mute())
                                            .child(format!("{plugin_count} plugins")),
                                    )
                                    .when(warning, |d| {
                                        d.child(div().font_family(MONO).text_size(fs(8.)).text_color(red()).child("▲ 1 aviso"))
                                    }),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_instance(id, InstSub::Resumen, window, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .border_t_1()
                            .border_color(rule_soft())
                            .child(
                                div()
                                    .id(SharedString::from(format!("proj-console-{id}")))
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .gap_1()
                                    .h(px(28.))
                                    .border_r_1()
                                    .border_color(rule_soft())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(paper2()))
                                    .text_size(fs(9.))
                                    .text_color(ink_soft())
                                    .child("▤ Consola")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.open_instance(id, InstSub::Consola, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("proj-config-{id}")))
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .gap_1()
                                    .h(px(28.))
                                    .border_r_1()
                                    .border_color(rule_soft())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(paper2()))
                                    .text_size(fs(9.))
                                    .text_color(ink_soft())
                                    .child("⚙ Config")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.open_instance(id, InstSub::Arranque, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("proj-toggle-{id}")))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(40.))
                                    .h(px(28.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(paper2()))
                                    .text_color(navy())
                                    .text_size(fs(10.))
                                    .child(play_glyph)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.toggle_instance(id, window, cx);
                                    })),
                            ),
                    )
            })
            .collect();

        // Franja inferior (Pencil 02): plugins del proyecto, consolas unificadas y alta rápida.
        let root = self.state.root.clone().unwrap_or_default();
        let suffix = self.state.board.settings.disable_suffix_plugin.clone();
        let lib_jars = self
            .state
            .board
            .find_project(pid)
            .cloned()
            .map(|p| {
                let dir = self.project_library_dir(&p);
                jars::list_jars(&dir, &suffix).unwrap_or_default()
            })
            .unwrap_or_default();
        let lib_count = lib_jars.len();
        let plugin_rows: Vec<AnyElement> = lib_jars
            .iter()
            .take(6)
            .map(|jar| {
                let canonical = jars::base_name(&jar.file_name, &suffix);
                let using = instances
                    .iter()
                    .filter(|inst| {
                        let dir = jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir));
                        jars::list_jars(&dir, &suffix)
                            .unwrap_or_default()
                            .iter()
                            .any(|f| jars::base_name(&f.file_name, &suffix) == canonical)
                    })
                    .count();
                let status = if instances.is_empty() {
                    "sin instancias".to_string()
                } else if using == instances.len() {
                    format!("{using} instancias · al día")
                } else {
                    format!("{using} de {} instancias", instances.len())
                };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .py(px(5.))
                    .child(dot(if jar.active { navy() } else { rule() }))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(ink())
                            .child(jar.file_name.clone()),
                    )
                    .child(div().font_family(MONO).text_size(fs(7.5)).text_color(mute()).child(status))
                    .into_any_element()
            })
            .collect();
        let plugins_card = card_pad()
            .flex_1()
            .min_w(px(220.))
            .h_full()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section("PLUGINS DEL PROYECTO"))
                    .child(
                        div()
                            .id("proj-lower-plugins")
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(navy())
                            .cursor_pointer()
                            .child("gestionar")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.project_sub = ProjectSub::Plugins;
                                this.sync_project_plugins(pid, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(fs(11.))
                    .text_color(ink())
                    .child(format!("{lib_count} {} en la biblioteca", if lib_count == 1 { "jar" } else { "jars" })),
            )
            .when(plugin_rows.is_empty(), |d| {
                d.child(div().text_size(fs(9.)).text_color(mute()).child("Sin jars en la biblioteca del proyecto. Añádelos desde Plugins."))
            })
            .children(plugin_rows)
            .child(div().flex_1())
            .child(
                div()
                    .font_family(MONO)
                    .text_size(fs(7.5))
                    .text_color(mute())
                    .child("Se sincronizan por instancia al desplegar."),
            );

        let inst_ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
        let console_active = instances
            .iter()
            .filter(|i| self.state.running.contains_key(&i.id) || i.state == State::Running)
            .count();
        let mut recent: Vec<&crate::state::LogLine> = self
            .state
            .log
            .iter()
            .filter(|l| l.instance_id.map(|id| inst_ids.contains(&id)).unwrap_or(false))
            .rev()
            .take(14)
            .collect();
        recent.reverse();
        let console_rows: Vec<AnyElement> = recent
            .iter()
            .map(|l| {
                let origin = l
                    .instance_id
                    .and_then(|id| self.state.board.find_instance(id))
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| "—".into());
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .w_full()
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .child(div().flex_none().text_color(console_dim()).child(format!("[{origin}]")))
                    .child(div().flex_none().text_color(console_dim()).child(l.stamp.clone()))
                    .child(div().flex_none().text_color(level_color(l.level)).child(l.level.label()))
                    .child(div().flex_1().min_w(px(0.)).text_color(console_ink()).child(l.message.clone()))
                    .into_any_element()
            })
            .collect();
        let console_card = div()
            .id("proj-lower-console")
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(280.))
            .h_full()
            .rounded(px(4.))
            .bg(console_bg())
            .border_1()
            .border_color(console_rule())
            .overflow_hidden()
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
                            .child(dot(if console_active > 0 { console_ok() } else { console_dim() }))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(console_ink())
                                    .child(format!("consolas unificadas · {console_active} activas")),
                            ),
                    )
                    .child(
                        div()
                            .id("proj-lower-open-consoles")
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(console_info())
                            .cursor_pointer()
                            .child("abrir pestaña logs")
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.project_sub = ProjectSub::Consolas;
                                cx.notify();
                            })),
                    ),
            )
            .when(console_rows.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(12.))
                        .font_family(MONO)
                        .text_size(fs(8.))
                        .text_color(console_dim())
                        .child("Sin líneas todavía: arranca una instancia para ver su consola aquí."),
                )
            })
            .child(
                div()
                    .id("proj-lower-console-lines")
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_h(px(0.))
                    .p(px(12.))
                    .overflow_y_scroll()
                    .children(console_rows),
            );

        let template_rows: Vec<AnyElement> = [
            ("paper", "Paper survival", "1.21.4", "paper-1"),
            ("velocity", "Velocity proxy", "3.4.0", "velocity-proxy"),
            ("fabric", "Fabric mods", "1.21.1", "fabric-1"),
            ("vanilla", "Servidor vacío", "1.21.4", "vanilla-1"),
        ]
        .into_iter()
        .map(|(kind, label, version, base)| {
            div()
                .id(SharedString::from(format!("proj-template-{kind}")))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .w_full()
                .px(px(6.))
                .py(px(3.))
                .rounded(px(3.))
                .cursor_pointer()
                .hover(|s| s.bg(paper3()))
                .child(div().text_size(fs(8.5)).text_color(ink_soft()).child(label))
                .child(div().font_family(MONO).text_size(fs(7.5)).text_color(mute()).child(version))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.start_new_wizard();
                    this.wizard.kind = kind.to_string();
                    this.set_text(Field::WizardVersion, version);
                    this.wizard.project_id = Some(pid);
                    let existing: Vec<String> =
                        this.state.board.instances.iter().map(|i| i.name.clone()).collect();
                    let unique = ops::unique_name(&existing, base);
                    this.set_text(Field::WizardName, unique);
                    this.open_modal(Modal::Wizard, window, cx);
                }))
                .into_any_element()
        })
        .collect();

        let new_card = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .flex_none()
            .w(px(200.))
            .h_full()
            .p(px(12.))
            .rounded(px(4.))
            .border_1()
            .border_dashed()
            .border_color(rule())
            .bg(paper2())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(22.))
                    .h(px(22.))
                    .rounded(px(11.))
                    .border_1()
                    .border_color(navy())
                    .text_color(navy())
                    .text_size(fs(12.))
                    .child("+"),
            )
            .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(fs(10.5)).text_color(ink()).child("Añadir instancia"))
            .child(div().text_size(fs(8.)).text_color(mute()).child("dentro de esta carpeta"))
            .child(
                div()
                    .id("proj-lower-new-instance")
                    .mt(px(3.))
                    .px(px(12.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rule())
                    .bg(paper3())
                    .text_size(fs(9.))
                    .text_color(ink())
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child("Crear instancia")
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.start_new_wizard();
                        this.wizard.project_id = Some(pid);
                        this.open_modal(Modal::Wizard, window, cx);
                    })),
            )
            .child(
                div()
                    .w_full()
                    .mt(px(4.))
                    .pt(px(4.))
                    .border_t_1()
                    .border_color(rule_soft())
                    .text_center()
                    .font_family(MONO)
                    .text_size(fs(7.))
                    .text_color(mute())
                    .child("PLANTILLAS"),
            )
            .children(template_rows);

        let lower = div()
            .flex()
            .items_stretch()
            .gap_3()
            .w_full()
            .h(px(270.))
            .child(plugins_card)
            .child(console_card)
            .child(new_card);

        let mut col = div().flex().flex_col().gap_3().w_full();
        if cards.is_empty() {
            col = col.child(
                card_pad().w_full().items_center().gap_3().child(
                    div()
                        .text_size(fs(10.))
                        .text_color(mute())
                        .child("Este proyecto no tiene instancias todavía. Crea una y asígnala a este proyecto."),
                ).child(btn_primary(
                    "proj-new-instance",
                    "+ Nueva instancia",
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.start_new_wizard();
                        this.open_modal(Modal::Wizard, window, cx);
                    }),
                )),
            );
        } else {
            col = col.child(div().flex().flex_row().flex_wrap().gap_3().items_start().children(cards));
        }
        col = col.child(lower);
        col.into_any_element()
    }

    fn project_library_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let root = self.state.root.clone().unwrap_or_default();
        let dir = root.join("cache").join("jars");
        let mut rows: Vec<Div> = Vec::new();
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut files: Vec<(String, u64)> = entries
                .flatten()
                .filter(|e| e.path().is_file())
                .filter(|e| e.file_name().to_string_lossy().ends_with(".jar"))
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().to_string(),
                        e.metadata().map(|m| m.len()).unwrap_or(0),
                    )
                })
                .collect();
            files.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, size) in files {
                rows.push(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .py(px(7.))
                        .px(px(10.))
                        .border_b_1()
                        .border_color(rule_soft())
                        .child(div().font_family(MONO).text_size(fs(9.5)).text_color(ink()).child(name))
                        .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(crate::state::format_bytes(size))),
                );
            }
        }
        let _ = cx;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(14.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(label_section("BIBLIOTECA DE JARS COMPARTIDA · CACHE/JARS"))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(dir.to_string_lossy().to_string())),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(18.)).text_size(fs(10.)).text_color(mute()).child("Todavía no hay jars descargados. Se guardan aquí al crear instancias con descarga oficial."))
                    })
                    .children(rows),
            )
            .child(
                card_pad().w_full().gap_1().child(label_section("CÓMO FUNCIONA")).child(
                    div()
                        .text_size(fs(9.5))
                        .text_color(ink_soft())
                        .child("Cada jar se descarga una sola vez a esta caché compartida y se copia a la carpeta de la instancia. Si dos instancias usan la misma versión, reutilizan el mismo archivo."),
                ),
            )
            .into_any_element()
    }

    fn project_consoles_view(&mut self, pid: i64, instances: &[model::Instance], cx: &mut Context<Self>) -> AnyElement {
        let _ = pid;
        let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
        let lines: Vec<&crate::state::LogLine> = self
            .state
            .log
            .iter()
            .filter(|l| l.instance_id.map(|id| ids.contains(&id)).unwrap_or(false))
            .collect();
        let start = lines.len().saturating_sub(300);
        let active = instances.iter().filter(|i| self.state.running.contains_key(&i.id)).count();
        let line_els: Vec<Div> = lines[start..]
            .iter()
            .map(|l| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_none().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child(l.stamp.clone()))
                    .child(div().flex_none().w(px(58.)).font_family(MONO).text_size(fs(8.)).text_color(console_info()).child(format!("[{}]", l.source)))
                    .child(div().flex_1().font_family(MONO).text_size(fs(8.5)).text_color(level_color(l.level)).child(l.message.clone()))
            })
            .collect();
        let _ = cx;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(360.))
            .w_full()
            .child(
                console_panel()
                    .flex_1()
                    .min_h(px(360.))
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
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(console_info())
                                    .child(format!("● CONSOLAS UNIFICADAS · {active} ACTIVAS")),
                            )
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(console_dim()).child("últimas 300 líneas")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1()
                            .min_h(px(0.))
                            .p(px(10.))
                            .overflow_hidden()
                            .when(line_els.is_empty(), |d| {
                                d.child(div().font_family(MONO).text_size(fs(8.5)).text_color(console_dim()).child("Sin salida todavía. Arranca una instancia del proyecto para ver su consola aquí."))
                            })
                            .children(line_els),
                    ),
            )
            .into_any_element()
    }

    fn project_plugins_body(&mut self, pid: i64, cx: &mut Context<Self>) -> AnyElement {
        let Some(project) = self.state.board.find_project(pid).cloned() else {
            return div().into_any_element();
        };
        let root = self.state.root.clone().unwrap_or_default();
        let library = self.project_library_dir(&project);
        let suffix = self.state.board.settings.disable_suffix_plugin.clone();
        let lib_jars = jars::list_jars(&library, &suffix).unwrap_or_default();
        let instances: Vec<model::Instance> = self.state.board.instances_of(pid).into_iter().cloned().collect();

        let rows: Vec<AnyElement> = lib_jars
            .iter()
            .map(|jar| {
                let path = jar.path.clone();
                let file_name = jar.file_name.clone();
                let name = jar.name.clone();
                let active = jar.active;
                let mut using = 0usize;
                let mut pending = 0usize;
                for inst in &instances {
                    let dir = jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir));
                    let files = jars::list_jars(&dir, &suffix).unwrap_or_default();
                    let canonical = jars::base_name(&file_name, &suffix);
                    if files.iter().any(|f| jars::base_name(&f.file_name, &suffix) == canonical) {
                        using += 1;
                    } else {
                        pending += 1;
                    }
                }
                let status_text = if pending == 0 && using == instances.len() && !instances.is_empty() {
                    format!("{} instancias · al día", using)
                } else if using == 0 {
                    format!("0 instancias · pendiente en {}", pending)
                } else {
                    format!("{using} instancias · pendiente en {pending}")
                };
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .py(px(7.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(dot(if active { navy() } else { rule() }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().font_family(MONO).text_size(fs(9.5)).text_color(ink()).child(name.clone()))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(file_name.clone())),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(if pending == 0 && !instances.is_empty() { navy() } else { mute() })
                            .w(px(190.))
                            .child(status_text),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("lib-toggle-{}", jar.file_name)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(52.))
                            .h(px(22.))
                            .rounded(px(11.))
                            .bg(if active { navy() } else { rule_soft() })
                            .cursor_pointer()
                            .child(
                                div()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .rounded(px(8.))
                                    .bg(paper3())
                                    .ml(if active { px(32.) } else { px(2.) }),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                match jars::toggle(&path, &this.state.board.settings.disable_suffix_plugin) {
                                    Ok(_) => {
                                        this.state.log_event(Some(pid), "info", &format!("Plugin de biblioteca alternado: {name}"));
                                        this.state.toast_ok(format!("{name} {}", if active { "desactivado" } else { "activado" }));
                                    }
                                    Err(e) => this.state.toast_err(format!("No se pudo renombrar: {e}")),
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let inst_rows: Vec<AnyElement> = instances
            .iter()
            .map(|inst| {
                let iid = inst.id;
                let dir = jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir));
                let files = jars::list_jars(&dir, &suffix).unwrap_or_default();
                let active_n = files.iter().filter(|f| f.active).count();
                let name = inst.name.clone();
                let state_label = inst.state.label().to_string();
                div()
                    .id(SharedString::from(format!("proj-plugins-inst-{iid}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(paper2()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(glyph("▤", navy(), 12.))
                            .child(div().text_size(fs(10.)).text_color(ink()).child(name)),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(format!("{active_n} / {} activos · {state_label}", files.len())),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_instance(iid, InstSub::Plugins, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        let count = lib_jars.len();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(eyebrow(format!("PLUGINS DEL PROYECTO · {} JARS EN BIBLIOTECA", count), navy()))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(library.to_string_lossy().to_string())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(btn_secondary(
                                "lib-add-plugin",
                                "＋ Añadir a biblioteca",
                                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.pick_file("Añadir plugin", cx, move |this, file, _cx| {
                                        let Some(file_name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
                                            return;
                                        };
                                        if let Some(p) = this.state.board.find_project(pid).cloned() {
                                            let lib = this.project_library_dir(&p);
                                            if let Err(e) = fs::create_dir_all(&lib) {
                                                this.state.toast_err(format!("No se pudo crear la biblioteca: {e}"));
                                            } else {
                                                match fs::copy(&file, lib.join(&file_name)) {
                                                    Ok(_) => {
                                                        if this.state.prefs.remove_jar_after_copy {
                                                            let _ = fs::remove_file(&file);
                                                        }
                                                        this.state.log_event(Some(pid), "info", &format!("Plugin añadido a la biblioteca: {file_name}"));
                                                        this.state.toast_ok(format!("Añadido a la biblioteca: {file_name}"));
                                                    }
                                                    Err(e) => this.state.toast_err(format!("No se pudo copiar: {e}")),
                                                }
                                            }
                                        }
                                    });
                                }),
                            ))
                            .child(btn_primary(
                                "lib-sync",
                                "⇅ Sincronizar copia",
                                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.sync_project_plugins(pid, cx);
                                }),
                            )),
                    ),
            )
            .child(
                card()
                    .w_full()
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(18.))
                                .text_size(fs(10.))
                                .text_color(mute())
                                .child("La biblioteca está vacía. Añade un .jar y sincronízalo con las instancias del proyecto."),
                        )
                    })
                    .children(rows),
            )
            .child(
                card()
                    .w_full()
                    .child(
                        div()
                            .px(px(14.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(label_section("INSTANCIAS DEL PROYECTO")),
                    )
                    .when(inst_rows.is_empty(), |d| {
                        d.child(div().p(px(14.)).text_size(fs(9.5)).text_color(mute()).child("Sin instancias en el proyecto."))
                    })
                    .child(div().flex().flex_col().p(px(4.)).children(inst_rows)),
            )
            .into_any_element()
    }

    pub fn sync_project_plugins(&mut self, pid: i64, cx: &mut Context<Self>) {
        let Some(project) = self.state.board.find_project(pid).cloned() else {
            return;
        };
        let root = self.state.root.clone().unwrap_or_default();
        let library = self.project_library_dir(&project);
        let suffix = self.state.board.settings.disable_suffix_plugin.clone();
        let lib_jars = jars::list_jars(&library, &suffix).unwrap_or_default();
        let instances = self.state.board.instances_of(pid).into_iter().cloned().collect::<Vec<_>>();
        if lib_jars.is_empty() {
            self.state.toast_err("La biblioteca está vacía; no hay nada que sincronizar.");
            cx.notify();
            return;
        }
        let mut copies = 0usize;
        let mut errors = 0usize;
        for inst in &instances {
            let dir = jars::plugins_dir(&ops::resolve_dir(&root, &inst.dir));
            if let Err(e) = fs::create_dir_all(&dir) {
                let _ = e;
                errors += 1;
                continue;
            }
            for jar in &lib_jars {
                let target = dir.join(&jar.file_name);
                let needs = match (fs::metadata(&jar.path), fs::metadata(&target)) {
                    (Ok(a), Ok(b)) => a.len() != b.len(),
                    (Ok(_), Err(_)) => true,
                    _ => false,
                };
                if needs {
                    match fs::copy(&jar.path, &target) {
                        Ok(_) => copies += 1,
                        Err(_) => errors += 1,
                    }
                }
            }
        }
        let name = project.name.clone();
        self.state.log_event(
            Some(pid),
            "info",
            &format!("Plugins sincronizados en {name}: {copies} copias, {errors} errores"),
        );
        self.state.toast_ok(format!("Sincronización terminada: {copies} copias, {errors} errores"));
        cx.notify();
    }

    fn project_backups_view(&mut self, instances: &[model::Instance], cx: &mut Context<Self>) -> AnyElement {
        let root = self.state.root.clone().unwrap_or_default();
        let mut rows: Vec<Div> = Vec::new();
        let mut total = 0usize;
        for inst in instances {
            let dir = ops::instance_backup_dir(&root, &inst.name);
            for b in ops::list_backups(&dir) {
                total += 1;
                let iid = inst.id;
                let inst_name = inst.name.clone();
                let zip = b.path.clone();
                let bname = b.name.clone();
                let size = crate::state::format_bytes(b.size);
                let modified = b.modified.clone();
                let kind = b.kind.clone();
                rows.push(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .w_full()
                        .py(px(7.))
                        .px(px(10.))
                        .border_b_1()
                        .border_color(rule_soft())
                        .child(div().font_family(MONO).text_size(fs(9.)).text_color(navy()).w(px(110.)).child(inst_name))
                        .child(div().font_family(MONO).text_size(fs(9.)).text_color(ink()).flex_1().min_w(px(0.)).child(bname.clone()))
                        .child(chip(kind))
                        .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).w(px(70.)).child(size))
                        .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).w(px(110.)).child(modified))
                        .child(btn_ghost(
                            SharedString::from(format!("proj-restore-{iid}-{bname}")),
                            "Restaurar",
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_modal(
                                    Modal::ConfirmRestore { instance_id: iid, zip: zip.clone(), name: bname.clone() },
                                    window,
                                    cx,
                                );
                            }),
                        ))
                );
            }
        }
        let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(eyebrow(format!("BACKUPS DEL PROYECTO · {total}"), navy()))
                    .child(btn_primary(
                        "proj-backup-all",
                        "+ Backup de todas",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let targets: Vec<i64> = this
                                .state
                                .board
                                .instances
                                .iter()
                                .filter(|i| ids.contains(&i.id))
                                .map(|i| i.id)
                                .collect();
                            if targets.is_empty() {
                                this.state.toast_err("No hay instancias en el proyecto.");
                            } else {
                                for id in targets {
                                    this.state.spawn_backup(id, "manual");
                                }
                                this.state.toast_ok("Creando backups de todas las instancias…");
                            }
                            cx.notify();
                        }),
                    )),
            )
            .child(
                card().w_full()
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(18.)).text_size(fs(10.)).text_color(mute()).child("Todavía no hay backups en este proyecto. Crea uno manual o programa copias automáticas por instancia."))
                    })
                    .children(rows),
            )
            .into_any_element()
    }

    fn project_network_view(&mut self, pid: i64, instances: &[model::Instance], cx: &mut Context<Self>) -> AnyElement {
        let _ = (pid, cx);
        let rows: Vec<Div> = instances
            .iter()
            .map(|inst| {
                let in_use = ops::port_in_use(inst.port);
                let duplicates = self
                    .state
                    .board
                    .instances
                    .iter()
                    .filter(|o| o.id != inst.id && o.port == inst.port)
                    .count();
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .py(px(7.))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).w(px(180.)).child(inst.name.clone()))
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(ink_soft()).w(px(80.)).child(format!(":{}", inst.port)))
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(mute()).w(px(110.)).child("127.0.0.1"))
                    .child(
                        pill(
                            if in_use { "OCUPADO" } else { "LIBRE" },
                            if in_use { err_bg() } else { ok_bg() },
                            if in_use { red() } else { navy() },
                        ),
                    )
                    .when(duplicates > 0, |d| {
                        d.child(pill(format!("COMPARTIDO ×{}", duplicates + 1), warn_bg(), amber()))
                    })
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(eyebrow("RED DEL PROYECTO · PUERTOS Y HOST", navy()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("host por defecto 127.0.0.1")),
            )
            .child(
                card().w_full()
                    .when(rows.is_empty(), |d| d.child(div().p(px(18.)).text_size(fs(10.)).text_color(mute()).child("Sin instancias que escuchen en este proyecto.")))
                    .children(rows),
            )
            .into_any_element()
    }

    fn project_activity_view(&mut self, _pid: i64, instances: &[model::Instance], cx: &mut Context<Self>) -> AnyElement {
        let _ = cx;
        let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
        let rows: Vec<Div> = self
            .state
            .events
            .iter()
            .filter(|e| e.instance_id.map(|id| ids.contains(&id)).unwrap_or(false))
            .take(80)
            .map(|ev| {
                let color = match crate::state::level_for_kind(&ev.kind) {
                    mc::Level::Error => red(),
                    mc::Level::Warn => amber(),
                    _ => navy(),
                };
                let source = ev
                    .instance_id
                    .and_then(|id| self.state.board.find_instance(id))
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| "cubedeck".into());
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .py(px(6.))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).w(px(60.)).child(stamp_for(ev.at)))
                    .child(dot(color))
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(navy()).w(px(120.)).child(source))
                    .child(div().text_size(fs(10.)).text_color(ink_soft()).flex_1().child(ev.message.clone()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(ev.kind.clone()))
            })
            .collect();
        card()
            .w_full()
            .when(rows.is_empty(), |d| d.child(div().p(px(18.)).text_size(fs(10.)).text_color(mute()).child("Sin actividad registrada para las instancias de este proyecto.")))
            .children(rows)
            .into_any_element()
    }

    fn project_settings_view(&mut self, pid: i64, project: &model::Project, instances: &[model::Instance], cx: &mut Context<Self>) -> AnyElement {
        let name_input = self.render_input(Field::ProjectName, "Nombre del proyecto", 0., false, cx);
        let desc_input = self.render_input(Field::ProjectDesc, "Descripción", 0., false, cx);
        let root = self.state.root.clone().unwrap_or_default();
        let dir = ops::project_dir(&root, project).to_string_lossy().to_string();
        let can_delete = instances.is_empty();
        let name_dup = project.name.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_3()
                    .child(label_section("AJUSTES DEL PROYECTO"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label_section("NOMBRE"))
                            .child(name_input),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label_section("DESCRIPCIÓN"))
                            .child(desc_input),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child(format!("Carpeta: {dir} · {} instancias", instances.len())))
                            .child(btn_primary(
                                "proj-save",
                                "Guardar cambios",
                                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    let name = this.text(&Field::ProjectName).trim().to_string();
                                    let desc = this.text(&Field::ProjectDesc).trim().to_string();
                                    if name.is_empty() {
                                        this.state.toast_err("El proyecto necesita un nombre.");
                                        cx.notify();
                                        return;
                                    }
                                    if let Some(p) = this.state.board.projects.iter_mut().find(|p| p.id == pid) {
                                        p.name = name.clone();
                                        p.description = desc;
                                        let pclone = p.clone();
                                        if let Some(store) = &this.state.store {
                                            let _ = store.save_project(&pclone);
                                        }
                                    }
                                    this.state.log_event(Some(pid), "info", &format!("Proyecto {name} actualizado"));
                                    this.state.toast_ok("Proyecto guardado");
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_3()
                    .child(label_section("ZONA DE PELIGRO"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(fs(10.)).text_color(ink_soft()).child("Eliminar proyecto"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(if can_delete { "Solo se borra la fila del store; la carpeta queda en disco." } else { "Quita las instancias del proyecto antes de eliminarlo." })),
                            )
                            .child(btn_danger(
                                "proj-delete",
                                "Eliminar proyecto",
                                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    if !can_delete {
                                        this.state.toast_err("El proyecto todavía tiene instancias.");
                                        cx.notify();
                                        return;
                                    }
                                    if let Some(store) = &this.state.store {
                                        let _ = store.delete_project(pid);
                                    }
                                    this.state.board.projects.retain(|p| p.id != pid);
                                    this.tabs.retain(|t| *t != Tab::Project(pid));
                                    if this.active == Tab::Project(pid) {
                                        this.active = Tab::Home;
                                    }
                                    this.active_project = None;
                                    this.state.log_event(None, "info", &format!("Proyecto {name_dup} eliminado"));
                                    this.state.toast_ok(format!("Proyecto {name_dup} eliminado"));
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .into_any_element()
    }

    pub fn view_project_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let pid = self.active_project.or_else(|| {
            self.state.board.projects.first().map(|p| p.id)
        });
        let Some(pid) = pid else {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "Sin proyectos todavía",
                    "Los plugins del proyecto viven en la biblioteca compartida de cada proyecto. Crea un proyecto en Inicio para empezar.",
                ))
                .into_any_element();
        };
        self.active_project = Some(pid);
        let _ = window;
        let name = self
            .state
            .board
            .find_project(pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Proyecto".into());
        div()
            .id("project-plugins-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .px(px(PAD_X))
            .py(px(16.))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(eyebrow("PLUGINS · BIBLIOTECA COMPARTIDA", navy()))
                            .child(title(format!("Plugins de {name}"), 22.)),
                    )
                    .child(btn_ghost(
                        "pp-open-project",
                        "Abrir proyecto →",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.open_project(pid, ProjectSub::Plugins, cx);
                        }),
                    )),
            )
            .child(self.project_plugins_body(pid, cx))
            .into_any_element()
    }
}

pub fn level_color(level: mc::Level) -> gpui::Rgba {
    match level {
        mc::Level::Error => console_error(),
        mc::Level::Warn => console_warn(),
        mc::Level::Debug | mc::Level::Trace => console_dim(),
        mc::Level::Info => console_ink(),
    }
}
