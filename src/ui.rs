use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::audio::AudioEngine;
use crate::balance::{BALANCE_PATH, Balance, BalanceToast};
use crate::genetics::{GeneticsState, Locus1, Locus2, Locus3};
use crate::input::{BuildTool, InteractionState, block_reason_label};
use crate::network::{MycelialNetwork, NodeKind, forest_succession_essence};
use crate::save::{DEFAULT_SAVE_PATH, MilestonesState, PrestigeState};
use crate::seasons::{Season, SeasonState};
use crate::soil::{BASE_SURFACE_Y, SoilGrid, WORLD_H};

#[derive(Resource, Default)]
pub struct DebugPanelState {
    pub open: bool,
    pub show_milestones: bool,
    pub show_genetics: bool,
}

#[derive(Resource, Default)]
pub struct PauseMenuState {
    pub open: bool,
}

#[derive(Resource, Default)]
pub struct UiActionQueue {
    pub save_requested: bool,
    pub load_requested: bool,
    pub new_game_requested: bool,
    pub succession_requested: bool,
    pub jump_to_y: Option<f32>,
}

pub fn toggle_debug_panel_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut panel: ResMut<DebugPanelState>,
) {
    if keys.just_pressed(KeyCode::F12) {
        panel.open = !panel.open;
    }
}

pub fn ui_hud_and_debug_system(
    mut contexts: EguiContexts,
    mut balance: ResMut<Balance>,
    mut toast: ResMut<BalanceToast>,
    mut panel: ResMut<DebugPanelState>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut actions: ResMut<UiActionQueue>,
    mut interaction: ResMut<InteractionState>,
    mut audio: ResMut<AudioEngine>,
    mut genetics: ResMut<GeneticsState>,
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
    season: Res<SeasonState>,
    milestones: Res<MilestonesState>,
    prestige: Res<PrestigeState>,
    cam_q: Query<&Transform, With<Camera2d>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    configure_botanical_style(ctx);

    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    let tel = &network.telemetry;

    // 1. Barra superior: recursos (W, N, C, M), estacion, velocidad y paneles
    egui::Panel::top("hud_top")
        .frame(
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 15, 22, 226))
                .inner_margin(egui::Margin::symmetric(12, 7))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(36, 54, 68))),
        )
        .show(&mut viewport_ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("MYCELARIUM")
                        .strong()
                        .size(14.5)
                        .color(egui::Color32::from_rgb(218, 232, 224)),
                );
                if prestige.ancestral_essence > 0 {
                    ui.label(
                        egui::RichText::new(format!("✦ {}", prestige.ancestral_essence))
                            .strong()
                            .color(egui::Color32::from_rgb(235, 195, 95)),
                    );
                }
                ui.separator();

                resource_chip(
                    ui,
                    "W",
                    tel.total_w,
                    tel.rate_w,
                    egui::Color32::from_rgb(125, 205, 255),
                );
                ui.add_space(3.0);
                resource_chip(
                    ui,
                    "N",
                    tel.total_n,
                    tel.rate_n,
                    egui::Color32::from_rgb(80, 235, 215),
                );
                ui.add_space(3.0);
                resource_chip(
                    ui,
                    "C",
                    tel.total_c,
                    tel.rate_c,
                    egui::Color32::from_rgb(255, 198, 86),
                );
                ui.add_space(3.0);
                resource_chip(
                    ui,
                    "M",
                    tel.total_m,
                    tel.rate_m,
                    egui::Color32::from_rgb(206, 130, 255),
                );

                ui.separator();

                let s_col = season_color(season.current);
                ui.label(
                    egui::RichText::new(format!(
                        "{} · A{} ({})",
                        season.current.label(),
                        season.year,
                        season.current.short_hint()
                    ))
                    .strong()
                    .color(s_col),
                );
                let prog_bar = egui::ProgressBar::new(season.progress())
                    .desired_width(42.0)
                    .fill(s_col);
                ui.add(prog_bar);

                ui.separator();

                if ui
                    .selectable_label(interaction.paused, "||")
                    .on_hover_text("Pausar / Reanudar [Espacio]")
                    .clicked()
                {
                    interaction.paused = !interaction.paused;
                }
                for spd in [1.0_f32, 2.0, 3.0] {
                    let active = !interaction.paused && (interaction.speed_multiplier - spd).abs() < 0.05;
                    if ui.selectable_label(active, format!("{spd:.0}x")).clicked() {
                        interaction.paused = false;
                        interaction.speed_multiplier = spd;
                    }
                }

                if !network.nematodes.is_empty() {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!("Plagas: {}", network.nematodes.len()))
                            .strong()
                            .color(egui::Color32::from_rgb(255, 120, 105)),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.selectable_label(pause_menu.open, "Menu [ESC]").clicked() {
                        pause_menu.open = !pause_menu.open;
                    }
                    if ui.selectable_label(panel.open, "F12").clicked() {
                        panel.open = !panel.open;
                    }
                    if ui.selectable_label(panel.show_genetics, "Genetica [G]").clicked() {
                        panel.show_genetics = !panel.show_genetics;
                    }
                    if ui.selectable_label(panel.show_milestones, "Objetivos").clicked() {
                        panel.show_milestones = !panel.show_milestones;
                    }
                    let mute_lbl = if audio.muted { "Mute [M]" } else { "Audio [M]" };
                    if ui
                        .selectable_label(audio.muted, mute_lbl)
                        .on_hover_text(format!("Silenciar [M] ({})", audio.backend_name))
                        .clicked()
                    {
                        audio.muted = !audio.muted;
                        audio.sync_settings();
                    }
                });
            });
        });

    // 2. Barra inferior: 6 herramientas de construccion/defensa + atajos
    egui::Panel::bottom("hud_bottom")
        .frame(
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 14, 20, 218))
                .inner_margin(egui::Margin::symmetric(12, 6))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 44, 56))),
        )
        .show(&mut viewport_ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(interaction.tool == BuildTool::Union, "[1] Union")
                    .clicked()
                {
                    interaction.tool = BuildTool::Union;
                }
                if ui
                    .selectable_label(
                        interaction.tool == BuildTool::Esclerocio,
                        format!("[2] Esclerocio (+{:.0} N)", balance.organs.esclerocio_extra_n),
                    )
                    .on_hover_text("Almacen de invierno (clic sobre Union para evolucionar)")
                    .clicked()
                {
                    interaction.tool = BuildTool::Esclerocio;
                }
                if ui
                    .selectable_label(
                        interaction.tool == BuildTool::CorazonOsmotico,
                        format!("[3] Osmotico (+{:.0} N)", balance.organs.osmotico_extra_n),
                    )
                    .on_hover_text("Bomba activa contra gravedad (consume C/s)")
                    .clicked()
                {
                    interaction.tool = BuildTool::CorazonOsmotico;
                }
                if ui
                    .selectable_label(
                        interaction.tool == BuildTool::Calcify,
                        format!("[4] Calcificar ({:.0} M)", balance.organs.calcify_cost_m),
                    )
                    .on_hover_text("Clic sobre una hifa para blindarla: evita atrofia y fugas de nematodos")
                    .clicked()
                {
                    interaction.tool = BuildTool::Calcify;
                }
                if ui
                    .selectable_label(
                        interaction.tool == BuildTool::Valvula,
                        format!("[5] Valvula (+{:.0} N)", balance.organs.valvula_extra_n),
                    )
                    .on_hover_text("Aisla automaticamente ramas con plagas (clic sobre valvula para conmutar)")
                    .clicked()
                {
                    interaction.tool = BuildTool::Valvula;
                }
                if ui
                    .selectable_label(
                        interaction.tool == BuildTool::Carnivoro,
                        format!("[6] Carnivoro (+{:.0} N)", balance.organs.carnivoro_extra_n),
                    )
                    .on_hover_text("Atrapa nematodos cercanos y los digiere en +18 N")
                    .clicked()
                {
                    interaction.tool = BuildTool::Carnivoro;
                }

                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Hifas: {} (hib: {}) | Podar: Clic der. | Alt: Reservas | C: Centrar",
                        tel.active_edges, tel.hibernated_edges
                    ))
                    .size(11.0)
                    .color(egui::Color32::from_rgb(148, 166, 176)),
                );

                if toast.timer > 0.0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let c = if toast.is_error {
                            egui::Color32::from_rgb(255, 115, 105)
                        } else {
                            egui::Color32::from_rgb(125, 235, 185)
                        };
                        ui.label(egui::RichText::new(&toast.message).strong().size(12.0).color(c));
                    });
                }
            });
        });

    // 3. Regla lateral izquierda de estratos
    let cam_y = cam_q.single().map(|t| t.translation.y).unwrap_or(200.0);
    egui::Area::new(egui::Id::new("strata_ruler"))
        .fixed_pos(egui::pos2(10.0, 62.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(12, 18, 26, 200))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 8))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 56, 68)))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("ESTRATOS")
                            .strong()
                            .size(10.5)
                            .color(egui::Color32::from_rgb(160, 180, 190)),
                    );
                    ui.add_space(4.0);
                    let bands = [
                        ("Superficie", BASE_SURFACE_Y + 60.0, egui::Color32::from_rgb(110, 205, 125)),
                        ("Humus", BASE_SURFACE_Y - 170.0, egui::Color32::from_rgb(168, 132, 92)),
                        ("Arcilla", BASE_SURFACE_Y - 560.0, egui::Color32::from_rgb(185, 112, 95)),
                        ("Caliza (Madre)", BASE_SURFACE_Y - 1160.0, egui::Color32::from_rgb(165, 135, 235)),
                    ];
                    for (name, target_y, col) in bands {
                        let near = (cam_y - target_y).abs() < 220.0;
                        let prefix = if near { "▶ " } else { "  " };
                        let text = egui::RichText::new(format!("{prefix}{name}"))
                            .size(11.5)
                            .color(if near {
                                col
                            } else {
                                egui::Color32::from_rgb(140, 154, 164)
                            });
                        if ui.selectable_label(near, text).clicked() {
                            actions.jump_to_y = Some(target_y.clamp(-WORLD_H * 0.44, WORLD_H * 0.42));
                        }
                    }
                });
        });

    // 4. Panel derecho de Objetivos + Arboles + Sucesion Forestal
    if panel.show_milestones {
        egui::Area::new(egui::Id::new("milestones_card"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 56.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(12, 18, 26, 224))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(44, 68, 78)))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("OBJETIVOS DEL BOSQUE")
                                .strong()
                                .size(12.0)
                                .color(egui::Color32::from_rgb(220, 232, 224)),
                        );
                        ui.add_space(4.0);
                        for tree in &network.trees {
                            let pct = (tree.canopy_health * 100.0).round() as i32;
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}: {}% (+{:.1} C/s)",
                                    tree.name, pct, tree.last_c_output
                                ))
                                .size(11.0)
                                .color(egui::Color32::from_rgb(145, 225, 160)),
                            );
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "Arbol Madre: {:.0}%",
                                network.mother_awakening
                            ))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(210, 155, 250)),
                        );
                        ui.separator();

                        for (title, done) in milestones.items() {
                            let mark = if done { "[✓]" } else { "[ ]" };
                            let col = if done {
                                egui::Color32::from_rgb(115, 225, 145)
                            } else {
                                egui::Color32::from_rgb(180, 192, 200)
                            };
                            ui.label(
                                egui::RichText::new(format!("{mark} {title}"))
                                    .size(11.0)
                                    .color(col),
                            );
                        }

                        if network.mother_awakening >= 100.0 {
                            ui.separator();
                            let healthy_trees = network
                                .trees
                                .iter()
                                .filter(|t| t.canopy_health >= 0.55)
                                .count();
                            let q_inv = season.last_winter_avg_flow.max(
                                network
                                    .edges
                                    .iter()
                                    .filter(|e| !e.hibernated)
                                    .map(|e| e.flow.abs())
                                    .sum::<f32>()
                                    * 0.5,
                            );
                            let ea = forest_succession_essence(
                                q_inv,
                                balance.prestige.q_base,
                                healthy_trees,
                                1.5,
                            )
                            .max(1);
                            ui.label(
                                egui::RichText::new(format!("Sucesion Forestal lista: +{ea} ✦"))
                                    .strong()
                                    .size(11.5)
                                    .color(egui::Color32::from_rgb(245, 205, 95)),
                            );
                            if ui.button(format!("Ejecutar Sucesion (+{ea} ✦)")).clicked() {
                                actions.succession_requested = true;
                            }
                        }
                    });
            });
    }

    // 5. Camara de Anastomosis (Genetica 3-Loci [G])
    if panel.show_genetics {
        let mut open = panel.show_genetics;
        egui::Window::new("Camara de Anastomosis · Genetica 3-Loci [G]")
            .open(&mut open)
            .default_width(380.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Cada eleccion introduce ventajas y trade-offs metabolicos reales:")
                        .size(11.5)
                        .color(egui::Color32::from_rgb(170, 185, 195)),
                );
                ui.separator();

                ui.label(egui::RichText::new("Locus 1 — Enzima de Captacion").strong());
                for opt in [Locus1::Estandar, Locus1::Litofaga, Locus1::Hidrofila] {
                    ui.radio_value(&mut genetics.locus1, opt, opt.label());
                    ui.label(
                        egui::RichText::new(format!("   {}", opt.summary()))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(150, 165, 175)),
                    );
                }

                ui.separator();
                ui.label(egui::RichText::new("Locus 2 — Tejido Vascular").strong());
                for opt in [Locus2::Elastico, Locus2::Rizomorfo, Locus2::Austero] {
                    ui.radio_value(&mut genetics.locus2, opt, opt.label());
                    ui.label(
                        egui::RichText::new(format!("   {}", opt.summary()))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(150, 165, 175)),
                    );
                }

                ui.separator();
                ui.label(egui::RichText::new("Locus 3 — Simbiosis y Defensa").strong());
                for opt in [Locus3::Mutualista, Locus3::Esclerotica, Locus3::Depredadora] {
                    ui.radio_value(&mut genetics.locus3, opt, opt.label());
                    ui.label(
                        egui::RichText::new(format!("   {}", opt.summary()))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(150, 165, 175)),
                    );
                }
            });
        panel.show_genetics = open;
    }

    // 6. Tooltips de trazado o inspeccion de nodos/aristas
    if let Some(drag) = &interaction.drag {
        if let Some(pointer) = ctx.pointer_latest_pos() {
            egui::Area::new(egui::Id::new("drag_tooltip"))
                .fixed_pos(pointer + egui::vec2(18.0, -14.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(12, 18, 26, 235))
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(56, 86, 98)))
                        .show(ui, |ui| {
                            let target_label = if let Some(dst) = drag.snap_node {
                                match network.nodes.get(dst).and_then(|s| s.as_ref()).map(|n| n.kind) {
                                    Some(NodeKind::Arbol { tree_idx }) => {
                                        let name = network
                                            .trees
                                            .get(tree_idx)
                                            .map(|t| t.name.as_str())
                                            .unwrap_or("Arbol");
                                        format!("Conectar a {name}")
                                    }
                                    Some(kind) => format!("Conectar a {}", kind.label()),
                                    None => "Conectar nodo".to_string(),
                                }
                            } else if let Some(dep_idx) = drag.snap_deposit {
                                let name = soil
                                    .deposits
                                    .get(dep_idx)
                                    .map(|d| d.kind.name())
                                    .unwrap_or("Deposito");
                                format!("+ Extractor: {name}")
                            } else {
                                format!("+ {}", interaction.tool.label())
                            };

                            ui.label(egui::RichText::new(target_label).strong());
                            let len_m = drag.path_check.length_px / balance.world.pixels_per_meter.max(1.0);
                            let cost_col = if drag.can_afford {
                                egui::Color32::from_rgb(95, 235, 215)
                            } else {
                                egui::Color32::from_rgb(255, 110, 95)
                            };
                            ui.label(
                                egui::RichText::new(format!("Costo: {:.1} N  ({:.1} m)", drag.cost_n, len_m))
                                    .color(cost_col),
                            );

                            if drag.already_connected {
                                ui.label(
                                    egui::RichText::new("Ya existe conexion directa")
                                        .color(egui::Color32::from_rgb(255, 170, 85)),
                                );
                            } else if let Some(reason) = drag.path_check.block_reason {
                                ui.label(
                                    egui::RichText::new(block_reason_label(reason))
                                        .color(egui::Color32::from_rgb(255, 110, 95)),
                                );
                            } else if !drag.can_afford {
                                ui.label(
                                    egui::RichText::new("Nitrogeno insuficiente")
                                        .color(egui::Color32::from_rgb(255, 110, 95)),
                                );
                            }
                        });
                });
        }
    } else if let Some(node_idx) = interaction.hovered_node
        && let Some(Some(node)) = network.nodes.get(node_idx)
        && let Some(pointer) = ctx.pointer_latest_pos()
    {
        egui::Area::new(egui::Id::new("node_inspect_tooltip"))
            .fixed_pos(pointer + egui::vec2(18.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(egui::Color32::from_rgba_unmultiplied(12, 18, 26, 225))
                    .show(ui, |ui| {
                        let title = match node.kind {
                            NodeKind::Arbol { tree_idx } => network
                                .trees
                                .get(tree_idx)
                                .map(|t| format!("Arbol · {}", t.name))
                                .unwrap_or_else(|| "Arbol".into()),
                            NodeKind::Extractor { deposit_idx } => soil
                                .deposits
                                .get(deposit_idx)
                                .map(|d| {
                                    format!(
                                        "Extractor {} ({:.0}/{:.0})",
                                        d.kind.symbol(),
                                        d.remaining,
                                        d.initial
                                    )
                                })
                                .unwrap_or_else(|| "Extractor".into()),
                            other => other.label().to_string(),
                        };
                        ui.label(egui::RichText::new(title).strong());
                        ui.label(format!(
                            "W: {:.1} | N: {:.1} | C: {:.1} | M: {:.1}",
                            node.stock.w, node.stock.n, node.stock.c, node.stock.m
                        ));
                        match node.kind {
                            NodeKind::Raiz => {
                                let res = node.stock.n.min(balance.economy.root_protected_n_reserve);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Colchon protegido: {:.1}/{:.0} N",
                                        res, balance.economy.root_protected_n_reserve
                                    ))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(95, 235, 215)),
                                );
                            }
                            NodeKind::Extractor { deposit_idx } => {
                                let eff_pct = (node.power_efficiency * 100.0).round() as i32;
                                let c_rate = balance.extraction.c_cost_base
                                    + balance.extraction.c_cost_per_meter * node.depth;
                                let depleted = soil
                                    .deposits
                                    .get(deposit_idx)
                                    .map(|d| d.remaining <= 0.5)
                                    .unwrap_or(false);
                                let suffix = if depleted {
                                    format!(
                                        " · Goteo {:.0}%",
                                        balance.extraction.deposit_min_trickle_ratio * 100.0
                                    )
                                } else {
                                    String::new()
                                };
                                let col = if eff_pct >= 80 {
                                    egui::Color32::from_rgb(255, 205, 95)
                                } else {
                                    egui::Color32::from_rgb(245, 130, 105)
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Energia C: {}% (-{:.2} C/s){suffix}",
                                        eff_pct, c_rate
                                    ))
                                    .size(11.0)
                                    .color(col),
                                );
                            }
                            NodeKind::CorazonOsmotico => {
                                let eff_pct = (node.power_efficiency * 100.0).round() as i32;
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Bombeo activo: {}% (-{:.2} C/s)",
                                        eff_pct, balance.organs.osmotico_c_cost
                                    ))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(125, 205, 255)),
                                );
                            }
                            NodeKind::Esclerocio => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Almacen {:.1}x · Volumen {:.0}",
                                        balance.organs.esclerocio_cap_mult * genetics.esclerocio_cap_mult(),
                                        node.volume
                                    ))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(255, 200, 95)),
                                );
                            }
                            NodeKind::Valvula => {
                                ui.label(
                                    egui::RichText::new(if node.valve_closed {
                                        "Estado: CERRADA (clic izq. para abrir)"
                                    } else {
                                        "Estado: ABIERTA (cierre auto ante plaga)"
                                    })
                                    .size(11.0)
                                    .color(if node.valve_closed {
                                        egui::Color32::from_rgb(255, 125, 115)
                                    } else {
                                        egui::Color32::from_rgb(185, 155, 245)
                                    }),
                                );
                            }
                            NodeKind::Carnivoro => {
                                let r = balance.organs.carnivoro_radius_px * genetics.carnivoro_radius_mult();
                                let rew = balance.organs.carnivoro_reward_n * genetics.carnivoro_yield_mult();
                                ui.label(
                                    egui::RichText::new(format!("Radio {:.0} px · +{:.0} N por plaga", r, rew))
                                        .size(11.0)
                                        .color(egui::Color32::from_rgb(115, 235, 175)),
                                );
                            }
                            NodeKind::ArbolMadre => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Despertar: {:.1}% (requiere W + N + M)",
                                        network.mother_awakening
                                    ))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(220, 155, 255)),
                                );
                            }
                            NodeKind::Arbol { tree_idx } => {
                                if let Some(tr) = network.trees.get(tree_idx) {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Trueque: +{:.1} C/s · Hojarasca: +{:.2} N/s",
                                            tr.last_c_output, tr.last_litter_n_rate
                                        ))
                                        .size(11.0)
                                        .color(egui::Color32::from_rgb(130, 225, 145)),
                                    );
                                }
                            }
                            NodeKind::Union => {
                                if !matches!(interaction.tool, BuildTool::Union | BuildTool::Calcify) {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Clic izq. para evolucionar a {}",
                                            interaction.tool.label()
                                        ))
                                        .size(11.0)
                                        .color(egui::Color32::from_rgb(125, 235, 185)),
                                    );
                                }
                            }
                        }
                        let soil_info = soil
                            .cell_at(node.pos)
                            .map(|c| format!("{} · pH {:.1} · Prof. {:.1} m", c.stratum.label(), c.ph, node.depth))
                            .unwrap_or_else(|| format!("Profundidad: {:.1} m", node.depth));
                        ui.label(
                            egui::RichText::new(soil_info)
                                .size(11.0)
                                .color(egui::Color32::from_rgb(155, 170, 180)),
                        );
                    });
            });
    }

    // 7. Panel F12: Sliders de Balance en tiempo real + Grafica en vivo de Glucosa (C)
    if panel.open {
        let mut open = panel.open;
        egui::Window::new("Telemetria y Balanceo en Vivo [F12]")
            .open(&mut open)
            .default_width(370.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Recargar TOML (F5)").clicked() {
                        match Balance::load_from_path(BALANCE_PATH) {
                            Ok(loaded) => {
                                *balance = loaded;
                                toast.push("balance.toml recargado", false);
                            }
                            Err(err) => toast.push(err, true),
                        }
                    }
                    if ui.button("Guardar TOML").clicked() {
                        match balance.save_to_path(BALANCE_PATH) {
                            Ok(()) => toast.push("balance.toml guardado", false),
                            Err(err) => toast.push(err, true),
                        }
                    }
                    if ui.button("Defaults").clicked() {
                        *balance = Balance::default();
                        toast.push("Valores por defecto restaurados", false);
                    }
                });

                ui.separator();

                ui.label(
                    egui::RichText::new(format!(
                        "Glucosa (C): {:.1}   |   Prod: +{:.2}/s   Upkeep: -{:.2}/s   |   Ø medio: {:.2}",
                        tel.total_c, tel.c_prod_rate, tel.c_upkeep_rate, tel.avg_diameter
                    ))
                    .size(12.0)
                    .color(egui::Color32::from_rgb(255, 210, 110)),
                );
                draw_glucose_chart(ui, &network);

                ui.separator();

                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    egui::CollapsingHeader::new("Flujo y Presion (Poiseuille)")
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.flow.k_f, 2.0..=60.0).text("k_f conductancia"));
                            ui.add(egui::Slider::new(&mut balance.flow.c_q, 2.0..=40.0).text("c_q limite D^2"));
                            ui.add(egui::Slider::new(&mut balance.flow.rho_g, 0.0..=1.2).text("rho_g gravedad"));
                            ui.add(egui::Slider::new(&mut balance.flow.w_turgor_boost, 0.0..=2.0).text("turgencia W -> N"));
                            ui.add(egui::Slider::new(&mut balance.flow.root_pump, 0.0..=10.0).text("bomba Raiz"));
                            ui.add(egui::Slider::new(&mut balance.flow.extractor_pump, 0.0..=12.0).text("bomba Extractor"));
                        });

                    egui::CollapsingHeader::new("Auto-refuerzo (Physarum)")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.physarum.alpha, 0.02..=1.2).text("alpha refuerzo"));
                            ui.add(egui::Slider::new(&mut balance.physarum.k_half, 0.5..=20.0).text("K saturacion"));
                            ui.add(egui::Slider::new(&mut balance.physarum.mu, 0.0..=0.25).text("mu atrofia"));
                            ui.add(egui::Slider::new(&mut balance.physarum.d_min, 0.25..=1.2).text("D_min"));
                            ui.add(egui::Slider::new(&mut balance.physarum.d_max, 1.5..=5.0).text("D_max"));
                        });

                    egui::CollapsingHeader::new("Metabolismo (Kleiber) e Hibernacion")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.metabolism.kleiber_k_m, 0.0..=0.5).text("k_m upkeep D^0.75"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.root_basal_c_subsidy, 0.2..=5.0).text("subsidio Raiz C/s"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.hibernation_grace_secs, 0.5..=8.0).text("gracia hibernacion (s)"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.wake_c_threshold, 0.5..=10.0).text("umbral despertar C"));
                        });

                    egui::CollapsingHeader::new("Estaciones, Organos y Plagas")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.seasons.duration_secs, 12.0..=90.0).text("duracion estacion (s)"));
                            ui.add(egui::Slider::new(&mut balance.seasons.spring_w_recharge_per_sec, 0.0..=3.0).text("lluvia primavera W/s"));
                            ui.add(egui::Slider::new(&mut balance.seasons.winter_c_max_mult, 0.0..=0.35).text("C_max invierno mult"));
                            ui.add(egui::Slider::new(&mut balance.organs.esclerocio_extra_n, 4.0..=40.0).text("costo Esclerocio N"));
                            ui.add(egui::Slider::new(&mut balance.organs.osmotico_extra_n, 4.0..=45.0).text("costo Osmotico N"));
                            ui.add(egui::Slider::new(&mut balance.organs.osmotico_pump, 1.0..=15.0).text("bomba Osmotica"));
                            ui.add(egui::Slider::new(&mut balance.organs.calcify_cost_m, 2.0..=35.0).text("costo Calcificar M"));
                            ui.add(egui::Slider::new(&mut balance.pests.overpressure_flow_ratio, 0.4..=1.0).text("umbral sobrepresion"));
                        });

                    egui::CollapsingHeader::new("Arboles (Michaelis-Menten + Hojarasca)")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.trees.c_max_base, 2.0..=30.0).text("C_max base"));
                            ui.add(egui::Slider::new(&mut balance.trees.k_m, 0.5..=20.0).text("K_m saturacion"));
                            ui.add(egui::Slider::new(&mut balance.trees.uptake_rate, 0.02..=1.0).text("tasa consumo W/N"));
                            ui.add(egui::Slider::new(&mut balance.trees.canopy_growth_rate, 0.01..=0.25).text("crecimiento copa"));
                            ui.add(egui::Slider::new(&mut balance.trees.litter_n_to_soil_per_sec, 0.0..=2.5).text("hojarasca -> suelo N/s"));
                            ui.add(egui::Slider::new(&mut balance.trees.litter_n_to_collar_per_sec, 0.0..=1.5).text("hojarasca -> raiz N/s"));
                        });

                    egui::CollapsingHeader::new("Extraccion, Energia C y Economia")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(egui::Slider::new(&mut balance.extraction.rate_w, 1.0..=30.0).text("extraccion W/s"));
                            ui.add(egui::Slider::new(&mut balance.extraction.rate_n, 1.0..=30.0).text("extraccion N/s"));
                            ui.add(egui::Slider::new(&mut balance.extraction.rate_m, 0.5..=15.0).text("extraccion M/s"));
                            ui.add(egui::Slider::new(&mut balance.extraction.deposit_min_trickle_ratio, 0.0..=0.40).text("goteo minimo deposito"));
                            ui.add(egui::Slider::new(&mut balance.extraction.c_cost_base, 0.0..=2.5).text("extractor C/s base"));
                            ui.add(egui::Slider::new(&mut balance.extraction.c_cost_per_meter, 0.0..=0.35).text("bombeo C/s por metro"));
                            ui.add(egui::Slider::new(&mut balance.extraction.min_unpowered_efficiency, 0.05..=0.60).text("eficiencia sin C"));
                            ui.add(egui::Slider::new(&mut balance.economy.root_protected_n_reserve, 0.0..=60.0).text("colchon protegido N"));
                            ui.add(egui::Slider::new(&mut balance.economy.build_cost_n_per_meter, 0.5..=12.0).text("costo N / metro"));
                            ui.add(egui::Slider::new(&mut balance.economy.prune_refund_ratio, 0.5..=1.0).text("reembolso poda"));
                        });
                });
            });
        panel.open = open;
    }

    // 8. Menu modal de pausa [ESC]
    if pause_menu.open {
        egui::Window::new("MYCELARIUM — Pausa [ESC]")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.vertical_centered_justified(|ui| {
                    if ui.button("Continuar").clicked() {
                        pause_menu.open = false;
                    }
                    ui.add_space(4.0);
                    if ui.button(format!("Guardar Partida ({DEFAULT_SAVE_PATH})")).clicked() {
                        actions.save_requested = true;
                        pause_menu.open = false;
                    }
                    if ui.button("Cargar Partida").clicked() {
                        actions.load_requested = true;
                        pause_menu.open = false;
                    }
                    if ui.button("Nueva Partida").clicked() {
                        actions.new_game_requested = true;
                        pause_menu.open = false;
                    }
                    ui.separator();
                    let mut muted = audio.muted;
                    if ui.checkbox(&mut muted, format!("Silenciar Audio [M] ({})", audio.backend_name)).changed() {
                        audio.muted = muted;
                        audio.sync_settings();
                    }
                    if ui
                        .add(egui::Slider::new(&mut audio.volume, 0.0..=1.0).text("Volumen"))
                        .changed()
                    {
                        audio.sync_settings();
                    }
                    ui.separator();
                    if ui.button("Camara de Anastomosis [G]").clicked() {
                        panel.show_genetics = !panel.show_genetics;
                    }
                    if ui.button("Panel de Balance [F12]").clicked() {
                        panel.open = !panel.open;
                    }
                });
            });
    }

    Ok(())
}

fn season_color(s: Season) -> egui::Color32 {
    match s {
        Season::Spring => egui::Color32::from_rgb(120, 225, 175),
        Season::Summer => egui::Color32::from_rgb(255, 208, 92),
        Season::Autumn => egui::Color32::from_rgb(238, 145, 72),
        Season::Winter => egui::Color32::from_rgb(165, 212, 255),
    }
}

fn resource_chip(
    ui: &mut egui::Ui,
    label: &str,
    amount: f32,
    rate: f32,
    color: egui::Color32,
) {
    let sign = if rate >= 0.0 { "+" } else { "" };
    ui.label(egui::RichText::new(format!("{label}:")).color(egui::Color32::from_rgb(165, 180, 190)));
    ui.label(egui::RichText::new(format!("{amount:.1}")).strong().color(color));
    let rate_col = if rate >= -0.05 {
        egui::Color32::from_rgb(130, 220, 165)
    } else {
        egui::Color32::from_rgb(245, 130, 115)
    };
    ui.label(
        egui::RichText::new(format!("({sign}{rate:.1}/s)"))
            .size(11.0)
            .color(rate_col),
    );
}

fn draw_glucose_chart(ui: &mut egui::Ui, network: &MycelialNetwork) {
    let desired = egui::vec2(ui.available_width().max(260.0), 110.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(12, 17, 24));
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 54, 66)),
        egui::StrokeKind::Inside,
    );

    let history = &network.telemetry.history;
    if history.len() < 2 {
        return;
    }

    let max_c = history
        .iter()
        .map(|s| s.total_c)
        .fold(20.0_f32, f32::max)
        * 1.12;
    let max_rate = history
        .iter()
        .map(|s| s.c_prod_rate.max(s.c_upkeep_rate))
        .fold(4.0_f32, f32::max)
        * 1.20;

    let pad = 8.0;
    let inner = rect.shrink(pad);

    for step in 1..4 {
        let y = inner.bottom() - inner.height() * (step as f32 / 4.0);
        painter.line_segment(
            [egui::pos2(inner.left(), y), egui::pos2(inner.right(), y)],
            egui::Stroke::new(0.5, egui::Color32::from_rgb(28, 40, 50)),
        );
    }

    let n = history.len();
    let x_for = |i: usize| inner.left() + inner.width() * (i as f32 / (n - 1) as f32);

    let c_pts: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let y = inner.bottom() - inner.height() * (s.total_c / max_c).clamp(0.0, 1.0);
            egui::pos2(x_for(i), y)
        })
        .collect();

    let prod_pts: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let y = inner.bottom() - inner.height() * (s.c_prod_rate / max_rate).clamp(0.0, 1.0);
            egui::pos2(x_for(i), y)
        })
        .collect();

    let upkeep_pts: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let y = inner.bottom() - inner.height() * (s.c_upkeep_rate / max_rate).clamp(0.0, 1.0);
            egui::pos2(x_for(i), y)
        })
        .collect();

    painter.add(egui::Shape::line(
        prod_pts,
        egui::Stroke::new(1.2, egui::Color32::from_rgba_unmultiplied(110, 225, 145, 165)),
    ));
    painter.add(egui::Shape::line(
        upkeep_pts,
        egui::Stroke::new(1.2, egui::Color32::from_rgba_unmultiplied(245, 115, 100, 165)),
    ));
    painter.add(egui::Shape::line(
        c_pts,
        egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 200, 82)),
    ));

    painter.text(
        egui::pos2(inner.left() + 2.0, inner.top()),
        egui::Align2::LEFT_TOP,
        format!("C max {:.0} (dorado) · Prod/Upkeep max {:.1}/s", max_c, max_rate),
        egui::FontId::proportional(10.5),
        egui::Color32::from_rgb(150, 168, 178),
    );
}

fn configure_botanical_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgba_unmultiplied(13, 19, 27, 240);
    visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(11, 16, 23, 232);
    visuals.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(44, 68, 78));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(24, 34, 46);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(35, 52, 66);
    visuals.selection.bg_fill = egui::Color32::from_rgb(42, 118, 108);
    ctx.set_visuals(visuals);
}
