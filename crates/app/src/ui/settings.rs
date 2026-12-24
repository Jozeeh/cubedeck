//! Ajustes en ocho secciones: General, Java, Instancias, Plugins, Editor,
//! Despliegue, Consola y Actualizaciones.

use gpui::prelude::*;
use gpui::{div, rgb, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window};

use super::widgets::*;
use super::*;
use crate::theme::*;

const SECTION_ICONS: [&str; 9] = ["◐", "▦", "◈", "▤", "⬡", "≡", "⇪", "▶", "↻"];

impl CubeDeck {
    /// Cambia la escala de toda la interfaz y la guarda en `prefs.txt`.
    pub fn set_ui_scale_pref(&mut self, scale: f32, cx: &mut Context<Self>) {
        let next = crate::prefs::clamp_ui_scale(scale);
        self.state.prefs.ui_scale = next;
        set_ui_scale(next);
        self.state.persist_prefs();
        cx.notify();
    }

    /// Cambia el tamaño global del texto (sin tocar el resto de medidas).
    pub fn set_text_scale_pref(&mut self, scale: f32, cx: &mut Context<Self>) {
        let next = crate::prefs::clamp_text_scale(scale);
        self.state.prefs.text_scale = next;
        set_text_scale(next);
        self.state.persist_prefs();
        cx.notify();
    }

    /// Cambia el tema (`papel` o `noche`) y lo aplica al instante.
    pub fn set_theme_pref(&mut self, theme: &str, cx: &mut Context<Self>) {
        let next = crate::prefs::normalize_theme(theme);
        self.state.prefs.theme = next.clone();
        crate::theme::apply_theme(&next);
        self.state.persist_prefs();
        cx.notify();
    }

    pub fn sync_settings_inputs(&mut self) {
        let s = self.state.board.settings.clone();
        self.set_text(Field::SettingsDefaultJava, s.default_java);
        self.set_text(Field::SettingsDefaultVersion, s.default_version);
        self.set_text(Field::SettingsDefaultFlags, s.default_flags);
        self.set_text(Field::SettingsMaxMemory, s.max_memory_mb.to_string());
        self.set_text(Field::SettingsDefaultMemory, s.default_memory_mb.to_string());
        self.set_text(Field::SettingsSuffixPlugin, s.disable_suffix_plugin);
        self.set_text(Field::SettingsSuffixMod, s.disable_suffix_mod);
    }

    pub fn apply_settings_inputs(&mut self, show_toast: bool, cx: &mut Context<Self>) {
        let mut s = self.state.board.settings.clone();
        let mut error: Option<String> = None;
        let max_raw = self.text(&Field::SettingsMaxMemory).trim().to_string();
        match max_raw.parse::<u32>() {
            Ok(v) if (512..=1_048_576).contains(&v) => s.max_memory_mb = v,
            _ => error = Some("El límite de memoria debe ser un número de MB (mínimo 512).".into()),
        }
        let def_raw = self.text(&Field::SettingsDefaultMemory).trim().to_string();
        match def_raw.parse::<u32>() {
            Ok(v) => s.default_memory_mb = v.clamp(256, s.max_memory_mb),
            Err(_) => error = Some("La memoria por defecto debe ser un número de MB.".into()),
        }
        let java = self.text(&Field::SettingsDefaultJava).trim().to_string();
        if !java.is_empty() {
            s.default_java = java;
        }
        let version = self.text(&Field::SettingsDefaultVersion).trim().to_string();
        if !version.is_empty() {
            s.default_version = version;
        }
        s.default_flags = self.text(&Field::SettingsDefaultFlags).trim().to_string();
        let sp = self.text(&Field::SettingsSuffixPlugin).trim().trim_start_matches('.').to_string();
        if !sp.is_empty() && !sp.contains(['/', '\\', ' ']) {
            s.disable_suffix_plugin = sp;
        } else {
            error = Some("El sufijo de plugins no puede estar vacío ni tener espacios o barras.".into());
        }
        let sm = self.text(&Field::SettingsSuffixMod).trim().trim_start_matches('.').to_string();
        if !sm.is_empty() && !sm.contains(['/', '\\', ' ']) {
            s.disable_suffix_mod = sm;
        } else {
            error = Some("El sufijo de mods no puede estar vacío ni tener espacios o barras.".into());
        }
        self.state.board.settings = s;
        self.state.persist_settings();
        self.sync_settings_inputs();
        if let Some(e) = error {
            self.state.toast_err(e);
        } else if show_toast {
            self.state.toast_ok("Ajustes guardados en SQLite y prefs.txt");
        }
        cx.notify();
    }

    fn settings_toggle(
        &self,
        title_text: &str,
        desc: &str,
        checked: bool,
        id: &'static str,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut CubeDeck) + 'static,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .py(px(10.))
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(title_text.to_string()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(desc.to_string())),
            )
            .child(
                div()
                    .id(id)
                    .flex()
                    .flex_none()
                    .items_center()
                    .w(px(38.))
                    .h(px(20.))
                    .rounded(px(10.))
                    .bg(if checked { navy() } else { rule_soft() })
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded(px(7.))
                            .bg(paper3())
                            .ml(if checked { px(21.) } else { px(3.) }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        on_toggle(this);
                        this.state.persist_settings();
                        cx.notify();
                    })),
            )
    }

    fn settings_input_row(&self, label: &str, desc: &str, field: Field, mono: bool, width: f32, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .py(px(8.))
            .border_b_1()
            .border_color(rule_soft())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(label.to_string()))
                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(desc.to_string())),
            )
            .child(self.render_input(field, "", width, mono, cx))
    }

    fn settings_header(&self, title_text: &str, cx: &mut Context<Self>) -> Div {
        let section_title = SETTINGS_SECTIONS
            .iter()
            .find(|(s, _, _)| *s == self.settings_section)
            .map(|(_, _, title)| title.to_uppercase())
            .unwrap_or_default();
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
                    .child(eyebrow(format!("AJUSTES {section_title}"), navy()))
                    .child(title(title_text, 25.)),
            )
            .child(btn_primary(
                "settings-save",
                "Guardar",
                cx.listener(|this, _: &ClickEvent, _window, cx| this.apply_settings_inputs(true, cx)),
            ))
    }

    pub fn view_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        if self.text(&Field::SettingsDefaultVersion).is_empty() && !self.state.board.settings.default_version.is_empty() {
            self.sync_settings_inputs();
        }
        let nav: Vec<AnyElement> = SETTINGS_SECTIONS
            .iter()
            .enumerate()
            .map(|(i, (section, label, _))| {
                let section = *section;
                let active = self.settings_section == section;
                div()
                    .id(SharedString::from(format!("settings-nav-{i}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .when(active, |d| d.bg(paper3()).border_1().border_color(navy()))
                    .when(!active, |d| d.cursor_pointer().hover(|s| s.bg(hover_bg())))
                    .child(glyph(SECTION_ICONS[i], if active { navy() } else { mute() }, 12.))
                    .child(
                        div()
                            .text_size(fs(10.))
                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if active { ink() } else { ink_soft() })
                            .child(*label),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if this.settings_section != section {
                            this.apply_settings_inputs(false, cx);
                        }
                        this.settings_section = section;
                        this.sync_settings_inputs();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let left = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w(px(200.))
            .flex_none()
            .h_full()
            .px(px(12.))
            .py(px(14.))
            .bg(paper2())
            .border_r_1()
            .border_color(rule_soft())
            .child(div().px(px(6.)).pb(px(6.)).child(label_section("AJUSTES")))
            .children(nav)
            .child(div().flex_1())
            .child(
                div()
                    .px(px(6.))
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child(format!("CubeDeck v{}", crate::state::APP_VERSION)),
            );

        let content: AnyElement = match self.settings_section {
            SettingsSection::Apariencia => self.settings_appearance(cx).into_any_element(),
            SettingsSection::General => self.settings_general(cx).into_any_element(),
            SettingsSection::Java => self.settings_java(cx).into_any_element(),
            SettingsSection::Instancias => self.settings_instances(cx).into_any_element(),
            SettingsSection::Plugins => self.settings_plugins(cx).into_any_element(),
            SettingsSection::Editor => self.settings_editor(cx).into_any_element(),
            SettingsSection::Despliegue => self.settings_deploy(cx).into_any_element(),
            SettingsSection::Consola => self.settings_console(cx).into_any_element(),
            SettingsSection::Actualizaciones => self.settings_updates(cx).into_any_element(),
        };
        let title_text = SETTINGS_SECTIONS
            .iter()
            .find(|(s, _, _)| *s == self.settings_section)
            .map(|(_, _, title)| *title)
            .unwrap_or("Ajustes");

        let right = div()
            .id("settings-scroll")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .h_full()
            .overflow_y_scroll()
            .px(px(PAD_X))
            .py(px(16.))
            .child(self.settings_header(title_text, cx))
            .child(content)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .bg(paper2())
                    .font_family(MONO)
                    .text_size(fs(8.))
                    .text_color(mute())
                    .child("ⓘ")
                    .child("Cada cambio se guarda en SQLite (<raíz>/cubedeck.db) y en prefs.txt; los valores por defecto afectan a la siguiente instancia creada."),
            );

        div().flex().flex_row().flex_1().min_h(px(0.)).w_full().child(left).child(right)
    }

    fn settings_appearance(&mut self, cx: &mut Context<Self>) -> Div {
        let current_theme = crate::prefs::normalize_theme(&self.state.prefs.theme);

        let theme_options: Vec<AnyElement> = [
            ("papel", "Papel", "Tema claro original de CubeDeck, con superficies claras y consola oscura.", [0xE9EEF3u32, 0xF8FAFC, 0x1F4A70, 0x1B1B1B]),
            ("noche", "Noche", "Tema oscuro para trabajar de noche: fondos profundos, tinta clara y acento azul.", [0x0F151C, 0x161F29, 0x6FA9D8, 0xE9EFF5]),
        ]
        .into_iter()
        .map(|(id, label, desc, swatches)| {
            let selected = current_theme == id;
            let swatch_row: Vec<Div> = swatches
                .into_iter()
                .map(|c| div().w(px(14.)).h(px(14.)).rounded(px(3.)).bg(rgb(c)).border_1().border_color(rule_soft()))
                .collect();
            card_pad()
                .id(SharedString::from(format!("theme-option-{id}")))
                .flex_1()
                .min_w(px(240.))
                .gap_2()
                .border_color(if selected { navy() } else { rule() })
                .when(selected, |d| d.border_2())
                .cursor_pointer()
                .hover(|d| d.border_color(navy()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(fs(16.)).text_color(ink()).child(label))
                        .when(selected, |d| d.child(pill("ACTIVO", ok_bg(), navy())))
                        .when(!selected, |d| d.child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("ELEGIR"))),
                )
                .child(div().text_size(fs(9.5)).text_color(mute()).child(desc))
                .child(div().flex().items_center().gap_1().children(swatch_row))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.set_theme_pref(id, cx);
                }))
                .into_any_element()
        })
        .collect();

        let scale = self.state.prefs.ui_scale;
        let scale_percent = format!("{:.0} %", scale * 100.0);
        let scale_presets: Vec<AnyElement> = [0.9f32, 1.0, 1.1, 1.15, 1.25, 1.5]
            .into_iter()
            .map(|s| {
                let active = (scale - s).abs() < 0.005;
                div()
                    .id(SharedString::from(format!("ui-scale-preset-{:.0}", s * 100.0)))
                    .px(px(9.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if active { navy() } else { rule_soft() })
                    .bg(if active { ok_bg() } else { paper3() })
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .text_color(if active { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .hover(|d| d.border_color(navy()))
                    .child(format!("{:.0} %", s * 100.0))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_ui_scale_pref(s, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        let text_scale_value = self.state.prefs.text_scale;
        let text_percent = format!("{:.0} %", text_scale_value * 100.0);
        let text_presets: Vec<AnyElement> = [0.9f32, 1.0, 1.1, 1.25, 1.4]
            .into_iter()
            .map(|s| {
                let active = (text_scale_value - s).abs() < 0.005;
                div()
                    .id(SharedString::from(format!("text-scale-preset-{:.0}", s * 100.0)))
                    .px(px(9.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if active { navy() } else { rule_soft() })
                    .bg(if active { ok_bg() } else { paper3() })
                    .font_family(MONO)
                    .text_size(fs(8.5))
                    .text_color(if active { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .hover(|d| d.border_color(navy()))
                    .child(format!("{:.0} %", s * 100.0))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_text_scale_pref(s, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_2()
                    .child(label_section("TEMA"))
                    .child(
                        div()
                            .text_size(fs(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink())
                            .child("Colores de la aplicación"),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.5))
                            .text_color(mute())
                            .child("Cambia toda la interfaz entre Papel (claro) y Noche (oscuro); las consolas mantienen su fondo oscuro. Se guarda en prefs.txt (theme)."),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap_3().items_stretch().children(theme_options)),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_2()
                    .child(label_section("ESCALA DE LA INTERFAZ"))
                    .child(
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
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(fs(11.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ink())
                                            .child("Tamaño de la interfaz"),
                                    )
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(mute())
                                            .child("Agranda o reduce textos, iconos, espaciados y controles (80–160 %). Se guarda en prefs.txt (ui_scale) y se aplica al instante."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "ui-scale-minus",
                                        "−",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let current = this.state.prefs.ui_scale;
                                            this.set_ui_scale_pref(current - 0.05, cx);
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .justify_center()
                                            .w(px(64.))
                                            .font_family(MONO)
                                            .text_size(fs(12.))
                                            .text_color(ink())
                                            .child(scale_percent),
                                    )
                                    .child(btn_secondary(
                                        "ui-scale-plus",
                                        "＋",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let current = this.state.prefs.ui_scale;
                                            this.set_ui_scale_pref(current + 0.05, cx);
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                div()
                                    .mr(px(4.))
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(mute())
                                    .child("PREAJUSTES"),
                            )
                            .children(scale_presets),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_2()
                    .child(label_section("TAMAÑO DEL TEXTO"))
                    .child(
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
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_size(fs(11.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ink())
                                            .child("Tipografía más grande o más pequeña"),
                                    )
                                    .child(
                                        div()
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(mute())
                                            .child("Escala solo los textos (85–150 %) sin agrandar botones ni paneles. Combínalo con la escala de interfaz. Se guarda en prefs.txt (text_scale)."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "text-scale-minus",
                                        "−",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let current = this.state.prefs.text_scale;
                                            this.set_text_scale_pref(current - 0.05, cx);
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .justify_center()
                                            .w(px(64.))
                                            .font_family(MONO)
                                            .text_size(fs(12.))
                                            .text_color(ink())
                                            .child(text_percent),
                                    )
                                    .child(btn_secondary(
                                        "text-scale-plus",
                                        "＋",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let current = this.state.prefs.text_scale;
                                            this.set_text_scale_pref(current + 0.05, cx);
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                div()
                                    .mr(px(4.))
                                    .font_family(MONO)
                                    .text_size(fs(8.))
                                    .text_color(mute())
                                    .child("PREAJUSTES"),
                            )
                            .children(text_presets),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("CÓMO SE COMBINAN"))
                    .child(
                        div()
                            .text_size(fs(9.5))
                            .text_color(ink_soft())
                            .child("La escala de interfaz multiplica todas las medidas (controles, iconos y texto). El tamaño del texto multiplica solo la tipografía, ideal si quieres leer mejor sin que las tarjetas crezcan. El tema cambia la paleta completa y se recuerda entre sesiones."),
                    ),
            )
    }

    fn settings_general(&mut self, cx: &mut Context<Self>) -> Div {
        let root_display = self
            .state
            .root
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let root_card = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .p(px(16.))
            .rounded(px(6.))
            .bg(paper3())
            .border_1()
            .border_color(navy())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(label_section("CARPETA RAÍZ · OBLIGATORIA"))
                    .child(chip("CONFIGURADA")),
            )
            .child(
                div()
                    .text_size(fs(9.5))
                    .text_color(ink_soft())
                    .child("Todo lo que crea CubeDeck vive aquí: instancias, proyectos, jars descargados, backups y logs. Si cambias la ruta no se mueve nada; lo existente se queda donde está."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .h(px(32.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .bg(paper())
                            .border_1()
                            .border_color(rule_soft())
                            .font_family(MONO)
                            .text_size(fs(9.5))
                            .text_color(ink())
                            .child(glyph("▭", mute(), 12.))
                            .child(root_display),
                    )
                    .child(btn_primary(
                        "settings-root-browse",
                        "Examinar…",
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.state.live_count() > 0 {
                                this.state.toast_err("Detén las instancias en marcha antes de cambiar la carpeta raíz.");
                                cx.notify();
                                return;
                            }
                            this.pick_folder("Elegir carpeta raíz", cx, |this, folder, _cx| {
                                match this.state.open_root(folder) {
                                    Ok(()) => {
                                        this.tabs = vec![Tab::Home];
                                        this.active = Tab::Home;
                                        this.active_project = None;
                                        this.active_instance = None;
                                        this.editor = EditorState::default();
                                        this.focus_field = None;
                                        this.sync_settings_inputs();
                                        this.sync_project_inputs();
                                        let root = this.state.root.clone().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                                        this.state.toast_ok(format!("Carpeta raíz cambiada a {root}"));
                                    }
                                    Err(e) => this.state.toast_err(e),
                                }
                            });
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .children(
                        ["instances/", "projects/", "cache/jars/", "backups/", "logs/", "library/"]
                            .iter()
                            .map(|c| chip(*c))
                            .collect::<Vec<_>>(),
                    ),
            );

        let kind = self.state.board.settings.default_kind.clone();
        let kind_chips: Vec<AnyElement> = jars::providers()
            .into_iter()
            .map(|p| {
                let active = kind == p.id;
                let id = p.id.to_string();
                let label = p.label.to_string();
                div()
                    .id(SharedString::from(format!("settings-kind-{}", p.id)))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if active { navy() } else { rule_soft() })
                    .bg(if active { ok_bg() } else { paper3() })
                    .text_size(fs(9.5))
                    .text_color(if active { navy() } else { ink_soft() })
                    .cursor_pointer()
                    .hover(|s| s.border_color(navy()))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.state.board.settings.default_kind = id.clone();
                        this.state.persist_settings();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let prefs = self.state.prefs.clone();
        let behavior_card = card_pad()
            .w_full()
            .gap_1()
            .child(label_section("COMPORTAMIENTO"))
            .child(self.settings_toggle(
                "Avisar antes de borrar una carpeta o archivo",
                "si lo desactivas, borrar en la vista Archivos será inmediato",
                prefs.confirm_delete,
                "toggle-confirm-delete",
                cx,
                |this| this.state.prefs.confirm_delete = !this.state.prefs.confirm_delete,
            ))
            .child(self.settings_toggle(
                "Backup automático antes de desplegar",
                "crea una copia auto en backups/<instancia> antes de copiar a los destinos",
                prefs.backup_before_deploy,
                "toggle-backup-deploy",
                cx,
                |this| this.state.prefs.backup_before_deploy = !this.state.prefs.backup_before_deploy,
            ))
            .child(self.settings_toggle(
                "Borrar el .jar original después de copiarlo",
                "al añadir un plugin a una instancia o a la biblioteca se mueve en vez de copiarse",
                prefs.remove_jar_after_copy,
                "toggle-remove-jar",
                cx,
                |this| this.state.prefs.remove_jar_after_copy = !this.state.prefs.remove_jar_after_copy,
            ));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(root_card)
            .child(behavior_card)
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("VALORES POR DEFECTO PARA NUEVAS INSTANCIAS"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .w_full()
                            .py(px(8.))
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child("Tipo de servidor por defecto"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("el asistente lo preselecciona")),
                            )
                            .child(div().flex().items_center().gap_1().children(kind_chips)),
                    )
                    .child(self.settings_input_row("Versión por defecto", "se propone en el asistente", Field::SettingsDefaultVersion, true, 150., cx))
                    .child(self.settings_input_row("Flags JVM por defecto", "se copian a cada instancia nueva", Field::SettingsDefaultFlags, true, 380., cx)),
            )
    }

    fn settings_java(&mut self, cx: &mut Context<Self>) -> Div {
        let current = self.text(&Field::SettingsDefaultJava);
        let java_rows: Vec<AnyElement> = self
            .state
            .javas
            .iter()
            .take(12)
            .map(|j| {
                let path = j.path.clone();
                let in_use = current.eq_ignore_ascii_case(&j.path);
                let label = j.label();
                let using = self
                    .state
                    .board
                    .instances
                    .iter()
                    .filter(|i| {
                        let jp = if i.java.trim().is_empty() {
                            self.state.board.settings.default_java.as_str()
                        } else {
                            i.java.as_str()
                        };
                        jp.eq_ignore_ascii_case(&j.path)
                            || (jp.eq_ignore_ascii_case("java") && j.source == "PATH")
                    })
                    .count();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(10.))
                    .py(px(7.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(dot(if in_use { navy() } else { rule() }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child(label))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(j.path.clone())),
                    )
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(fs(8.))
                            .text_color(mute())
                            .child(format!("{using} inst.")),
                    )
                    .child(chip(j.source.clone()))
                    .when(in_use, |d| d.child(pill("EN USO", ok_bg(), navy())))
                    .when(!in_use, |d| {
                        d.child(btn_ghost(
                            SharedString::from(format!("java-use-{}", j.path)),
                            "Usar",
                            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.state.board.settings.default_java = path.clone();
                                this.state.persist_settings();
                                this.sync_settings_inputs();
                                this.state.toast_ok("Java por defecto actualizado");
                                cx.notify();
                            }),
                        ))
                    })
                    .into_any_element()
            })
            .collect();
        let detected = self.state.javas.len();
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
                            .child(label_section(format!("JAVA DETECTADO · {detected} INSTALACIONES")))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "java-add-manual",
                                        "＋ Añadir java.exe…",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            this.pick_file("Añadir Java", cx, |this, path, _cx| {
                                                if let Some(install) = crate::java::probe_java(&path, "Manual") {
                                                    if !this.state.javas.iter().any(|j| j.path.eq_ignore_ascii_case(&install.path)) {
                                                        this.state.javas.push(install.clone());
                                                    }
                                                    this.state.javas.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.vendor.cmp(&b.vendor)));
                                                    this.state.board.settings.default_java = install.path.clone();
                                                    this.state.persist_settings();
                                                    this.sync_settings_inputs();
                                                    this.state.toast_ok(format!("Java añadido: {}", install.label()));
                                                } else {
                                                    this.state.toast_err("No se pudo ejecutar java -version en ese archivo.");
                                                }
                                            });
                                        }),
                                    ))
                                    .child(btn_secondary(
                                        "java-refresh",
                                        "↻ Volver a detectar",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            this.state.refresh_javas();
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .when(java_rows.is_empty(), |d| {
                        d.child(div().p(px(16.)).text_size(fs(10.)).text_color(mute()).child("No se detectó ningún Java en PATH, JAVA_HOME ni Program Files (Temurin, GraalVM, Oracle…). Instala un JDK o escribe la ruta completa abajo."))
                    })
                    .children(java_rows),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("JAVA POR DEFECTO"))
                    .child(self.settings_input_row("Ejecutable de Java", "ruta completa o «java» para usar el del PATH", Field::SettingsDefaultJava, true, 380., cx))
                    .child(self.settings_input_row("Límite de memoria por instancia (MB)", "el asistente no permite superar este valor", Field::SettingsMaxMemory, true, 120., cx))
                    .child(div().pt(px(4.)).text_size(fs(9.)).text_color(mute()).child("La detección sondea PATH, JAVA_HOME y fabricantes en Program Files. El valor por defecto se guarda en SQLite y en prefs.txt (clave java).")),
            )
    }

    fn settings_instances(&mut self, cx: &mut Context<Self>) -> Div {
        let s = self.state.board.settings.clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("VALORES DE INSTANCIA"))
                    .child(self.settings_input_row("Memoria por defecto (MB)", "se propone al crear una instancia nueva", Field::SettingsDefaultMemory, true, 120., cx))
                    .child(self.settings_toggle(
                        "Aceptar el EULA de Mojang por defecto",
                        "escribe eula=true en las nuevas instancias",
                        s.accept_eula,
                        "toggle-accept-eula",
                        cx,
                        |this| this.state.board.settings.accept_eula = !this.state.board.settings.accept_eula,
                    ))
                    .child(self.settings_toggle(
                        "Abrir la consola al arrancar",
                        "al iniciar una instancia se abre su pestaña Consola",
                        s.open_console_on_start,
                        "toggle-open-console",
                        cx,
                        |this| this.state.board.settings.open_console_on_start = !this.state.board.settings.open_console_on_start,
                    ))
                    .child(self.settings_toggle(
                        "Detener todas las instancias al cerrar",
                        "si hay procesos vivos se pide confirmación y se envía stop",
                        s.stop_all_on_close,
                        "toggle-stop-all",
                        cx,
                        |this| this.state.board.settings.stop_all_on_close = !this.state.board.settings.stop_all_on_close,
                    )),
            )
            .child(div().pt(px(4.)).font_family(MONO).text_size(fs(8.)).text_color(mute()).child("Estos valores se aplican a la siguiente instancia creada desde el asistente."))
    }

    fn settings_plugins(&mut self, cx: &mut Context<Self>) -> Div {
        let s = self.state.board.settings.clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("SUFIJOS DE DESACTIVADO"))
                    .child(self.settings_input_row("Sufijo para plugins", "un plugin activo termina en .jar; al desactivar pasa a .jar.<sufijo>", Field::SettingsSuffixPlugin, true, 120., cx))
                    .child(self.settings_input_row("Sufijo para mods", "mismo comportamiento para mods de Fabric", Field::SettingsSuffixMod, true, 120., cx))
                    .child(self.settings_toggle(
                        "Compartir jars entre instancias",
                        "los jars descargados se guardan una vez en cache/jars y se copian a cada instancia",
                        s.share_jars,
                        "toggle-share-jars",
                        cx,
                        |this| this.state.board.settings.share_jars = !this.state.board.settings.share_jars,
                    ))
                    .child(div().pt(px(4.)).text_size(fs(9.)).text_color(mute()).child("Los plugins de proyecto se guardan en library/<proyecto>/ y se sincronizan a las instancias con «Sincronizar copia».")),
            )
    }

    fn settings_editor(&mut self, cx: &mut Context<Self>) -> Div {
        let formats = [
            ("yaml · yml", "serde_yaml · cuenta claves y devuelve la línea del error"),
            ("json", "serde_json · línea y columna del error"),
            ("toml", "toml · línea del error a partir del span"),
            ("properties", "clave=valor o clave:valor · comentarios # y !"),
            ("otros", "extensión desconocida · se muestra sin validar"),
        ];
        let font_size = self.state.prefs.editor_font_size;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card()
                    .w_full()
                    .child(div().px(px(14.)).py(px(10.)).border_b_1().border_color(rule_soft()).child(label_section("FORMATOS Y VALIDACIÓN")))
                    .children(formats.into_iter().map(|(name, desc)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .px(px(14.))
                            .py(px(8.))
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(div().font_family(MONO).text_size(fs(9.)).text_color(navy()).w(px(110.)).child(name))
                            .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).flex_1().child(desc))
                    })),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_2()
                    .child(label_section("EDITOR"))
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
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child("Tamaño de letra del editor"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child(format!("actual: {font_size} px · se guarda en prefs.txt"))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "editor-font-minus",
                                        "−",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            this.state.prefs.editor_font_size = this.state.prefs.editor_font_size.saturating_sub(1).clamp(9, 24);
                                            this.state.persist_prefs();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(div().font_family(MONO).text_size(fs(10.)).text_color(ink()).w(px(24.)).child(font_size.to_string()))
                                    .child(btn_secondary(
                                        "editor-font-plus",
                                        "＋",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            this.state.prefs.editor_font_size = (this.state.prefs.editor_font_size + 1).clamp(9, 24);
                                            this.state.persist_prefs();
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .child(div().text_size(fs(9.)).text_color(mute()).child("El editor abre config.yml de la instancia activa y los config.yml de sus plugins. Valida con cfg al guardar: si hay un error muestra la línea y no escribe el archivo.")),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("COMPORTAMIENTO DEL EDITOR"))
                    .child(self.settings_toggle(
                        "Validar mientras se escribe",
                        "muestra errores y avisos en vivo; si se desactiva, se valida al guardar",
                        self.state.prefs.editor_validate_live,
                        "toggle-editor-live",
                        cx,
                        |this| this.state.prefs.editor_validate_live = !this.state.prefs.editor_validate_live,
                    ))
                    .child(self.settings_toggle(
                        "Guardado automático",
                        "guarda el archivo en cada cambio si la validación es correcta",
                        self.state.prefs.editor_autosave,
                        "toggle-editor-autosave",
                        cx,
                        |this| this.state.prefs.editor_autosave = !this.state.prefs.editor_autosave,
                    ))
                    .child({
                        let eol = crate::prefs::normalize_eol(&self.state.prefs.editor_eol);
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .py(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child("Fin de línea al guardar"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("LF (Unix) o CRLF (Windows)")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("eol-lf")
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if eol == "lf" { navy() } else { rule_soft() })
                                            .bg(if eol == "lf" { ok_bg() } else { paper3() })
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(if eol == "lf" { navy() } else { ink_soft() })
                                            .cursor_pointer()
                                            .child("LF")
                                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.state.prefs.editor_eol = "lf".into();
                                                this.state.persist_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("eol-crlf")
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if eol == "crlf" { navy() } else { rule_soft() })
                                            .bg(if eol == "crlf" { ok_bg() } else { paper3() })
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(if eol == "crlf" { navy() } else { ink_soft() })
                                            .cursor_pointer()
                                            .child("CRLF")
                                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.state.prefs.editor_eol = "crlf".into();
                                                this.state.persist_prefs();
                                                cx.notify();
                                            })),
                                    ),
                            )
                    })
            )
    }

    fn settings_deploy(&mut self, cx: &mut Context<Self>) -> Div {
        let targets = self.state.prefs.deploy_targets.clone();
        let rows: Vec<Div> = targets
            .iter()
            .enumerate()
            .map(|(i, target)| {
                let t = target.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px(px(12.))
                    .py(px(7.))
                    .border_b_1()
                    .border_color(rule_soft())
                    .child(glyph("▭", navy(), 12.))
                    .child(div().font_family(MONO).text_size(fs(9.)).text_color(ink()).flex_1().child(target.clone()))
                    .child(btn_ghost(
                        SharedString::from(format!("deploy-del-{i}")),
                        "Quitar",
                        cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let t = t.clone();
                            this.state.prefs.deploy_targets.retain(|x| x != &t);
                            this.state.persist_prefs();
                            this.state.toast_ok("Destino eliminado");
                            cx.notify();
                        }),
                    ))
            })
            .collect();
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
                            .child(label_section(format!("DESTINOS DE DESPLIEGUE · {}", targets.len())))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "deploy-add",
                                        "＋ Añadir destino",
                                        cx.listener(|this, _: &ClickEvent, window, cx| {
                                            this.set_text(Field::ModalInput, "");
                                            let hint = "Ruta de la carpeta destino (se creará <destino>/<instancia>).".to_string();
                                            this.open_modal(
                                                Modal::Prompt {
                                                    title: "Nuevo destino de despliegue".into(),
                                                    hint,
                                                    action: PromptAction::DeployTarget,
                                                },
                                                window,
                                                cx,
                                            );
                                            this.focus_field = Some(Field::ModalInput);
                                            window.focus(&this.focus, cx);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(btn_primary(
                                        "deploy-now",
                                        "⇪ Desplegar una instancia",
                                        cx.listener(|this, _: &ClickEvent, window, cx| {
                                            if this.state.board.instances.is_empty() {
                                                this.state.toast_err("No hay instancias para desplegar.");
                                                cx.notify();
                                            } else {
                                                this.open_modal(Modal::PickInstanceToDeploy, window, cx);
                                            }
                                        }),
                                    )),
                            ),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(div().p(px(16.)).text_size(fs(10.)).text_color(mute()).child("Sin destinos configurados. Añade una carpeta local o de red; al desplegar se copia la instancia completa y se registra el evento."))
                    })
                    .children(rows),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("CÓMO FUNCIONA"))
                    .child(div().text_size(fs(9.5)).text_color(ink_soft()).child("Desplegar copia la carpeta de la instancia en cada destino como <destino>/<nombre-instancia>, sobrescribiendo archivos. Los destinos se guardan en prefs.txt (clave deploy)."))
                    .child(div().text_size(fs(9.5)).text_color(mute()).child("Se recomienda detener la instancia antes de desplegar para que los mundos y la configuración estén consistentes.")),
            )
    }

    fn settings_console(&mut self, cx: &mut Context<Self>) -> Div {
        let autoscroll = self.state.prefs.console_autoscroll;
        let default_split = self.state.prefs.console_default_split;
        let save_session = self.state.prefs.save_session_on_stop;
        let buffer = crate::prefs::clamp_console_buffer(self.state.prefs.console_buffer);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("SALIDA"))
                    .child(self.settings_toggle(
                        "Seguir la salida automáticamente",
                        "al llegar líneas nuevas la consola baja al final",
                        autoscroll,
                        "toggle-console-autoscroll",
                        cx,
                        |this| {
                            this.state.prefs.console_autoscroll = !this.state.prefs.console_autoscroll;
                            this.state.persist_prefs();
                        },
                    ))
                    .child(self.settings_toggle(
                        "Vista dividida por defecto",
                        "al abrir la consola de una instancia se abre con un segundo panel si hay más instancias",
                        default_split,
                        "toggle-console-split",
                        cx,
                        |this| {
                            this.state.prefs.console_default_split = !this.state.prefs.console_default_split;
                            this.state.persist_prefs();
                        },
                    ))
                    .child(self.settings_toggle(
                        "Guardar la sesión al detener",
                        "escribe <raíz>/logs/session-<instancia>-<fecha>.log al detener una instancia",
                        save_session,
                        "toggle-console-session",
                        cx,
                        |this| {
                            this.state.prefs.save_session_on_stop = !this.state.prefs.save_session_on_stop;
                            this.state.persist_prefs();
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .py(px(10.))
                            .border_b_1()
                            .border_color(rule_soft())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child("Líneas guardadas en memoria"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("búfer del log unificado (1 000–50 000 líneas)")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(btn_secondary(
                                        "console-buffer-minus",
                                        "−",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let next = crate::prefs::clamp_console_buffer(this.state.prefs.console_buffer.saturating_sub(1000));
                                            this.state.prefs.console_buffer = next;
                                            this.state.persist_prefs();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .justify_center()
                                            .w(px(60.))
                                            .font_family(MONO)
                                            .text_size(fs(11.))
                                            .text_color(ink())
                                            .child(buffer.to_string()),
                                    )
                                    .child(btn_secondary(
                                        "console-buffer-plus",
                                        "＋",
                                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                                            let next = crate::prefs::clamp_console_buffer(this.state.prefs.console_buffer.saturating_add(1000));
                                            this.state.prefs.console_buffer = next;
                                            this.state.persist_prefs();
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("COMANDOS Y COLORES"))
                    .child(div().text_size(fs(9.5)).text_color(ink_soft()).child("Los comandos se envían con Enter o con el botón «Enviar ↵». El historial de cada instancia se recorre con ↑ y ↓ en el campo de comando."))
                    .child(div().text_size(fs(9.5)).text_color(mute()).child("INFO, WARN y ERROR se colorean en la consola y en el log unificado; los stacktraces y errores se muestran atenuados o en rojo según su nivel.")),
            )
    }

    fn settings_updates(&mut self, cx: &mut Context<Self>) -> Div {
        let (is_error, status) = match &self.state.update_status {
            Some((err, msg)) => (*err, msg.clone()),
            None => (false, "Pulsa «Comprobar versión» para consultar las releases de GitHub.".to_string()),
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                card_pad()
                    .w_full()
                    .gap_2()
                    .child(label_section("VERSIÓN DE CUBEDECK"))
                    .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(fs(26.)).text_color(ink()).child(format!("v{}", crate::state::APP_VERSION)))
                    .child(div().font_family(MONO).text_size(fs(8.5)).text_color(mute()).child("canal: releases de github.com/Jozeeh/cubedeck"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(btn_primary(
                                "update-check",
                                "↻ Comprobar versión",
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.state.spawn_update_check();
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(fs(8.5))
                                    .text_color(if is_error { red() } else { ink_soft() })
                                    .child(status),
                            ),
                    ),
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("CANAL Y COMPROBACIÓN"))
                    .child(self.settings_toggle(
                        "Comprobar al abrir",
                        "consulta GitHub en segundo plano al iniciar CubeDeck",
                        self.state.prefs.check_updates_on_start,
                        "toggle-updates-start",
                        cx,
                        |this| {
                            this.state.prefs.check_updates_on_start = !this.state.prefs.check_updates_on_start;
                            this.state.persist_prefs();
                        },
                    ))
                    .child({
                        let channel = crate::prefs::normalize_channel(&self.state.prefs.update_channel);
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .py(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(fs(10.)).font_weight(FontWeight::SEMIBOLD).text_color(ink()).child("Canal de actualizaciones"))
                                    .child(div().font_family(MONO).text_size(fs(8.)).text_color(mute()).child("preferencia local; se guarda en prefs.txt (update_channel)")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("channel-estable")
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if channel == "estable" { navy() } else { rule_soft() })
                                            .bg(if channel == "estable" { ok_bg() } else { paper3() })
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(if channel == "estable" { navy() } else { ink_soft() })
                                            .cursor_pointer()
                                            .child("Estable")
                                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.state.prefs.update_channel = "estable".into();
                                                this.state.persist_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("channel-beta")
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if channel == "beta" { navy() } else { rule_soft() })
                                            .bg(if channel == "beta" { ok_bg() } else { paper3() })
                                            .font_family(MONO)
                                            .text_size(fs(8.5))
                                            .text_color(if channel == "beta" { navy() } else { ink_soft() })
                                            .cursor_pointer()
                                            .child("Beta")
                                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.state.prefs.update_channel = "beta".into();
                                                this.state.persist_prefs();
                                                cx.notify();
                                            })),
                                    ),
                            )
                    })
            )
            .child(
                card_pad()
                    .w_full()
                    .gap_1()
                    .child(label_section("NOTAS"))
                    .child(div().text_size(fs(9.5)).text_color(ink_soft()).child("La comprobación consulta la última release publicada en GitHub. Si el repositorio todavía no tiene releases, se muestra la versión actual sin error."))
                    .child(div().text_size(fs(9.5)).text_color(mute()).child("La versión compilada se obtiene del paquete (Cargo.toml) y se muestra también en la barra de estado.")),
            )
    }
}
