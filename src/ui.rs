use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::balance::{BALANCE_PATH, Balance, BalanceToast};
use crate::input::{InteractionState, block_reason_label};
use crate::network::{MycelialNetwork, NodeKind};
use crate::soil::SoilGrid;

#[derive(Resource, Default)]
pub struct DebugPanelState {
    pub open: bool,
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
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
    interaction: Res<InteractionState>,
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

    // 1. Barra superior minimalista con W, N, C, tasas y estado de arboles
    egui::Panel::top("hud_top")
        .frame(
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 15, 22, 224))
                .inner_margin(egui::Margin::symmetric(14, 8))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(36, 54, 68))),
        )
        .show(&mut viewport_ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("MYCELARIUM")
                        .strong()
                        .size(15.0)
                        .color(egui::Color32::from_rgb(218, 232, 224)),
                );
                ui.separator();

                resource_chip(
                    ui,
                    "Agua (W)",
                    tel.total_w,
                    tel.rate_w,
                    egui::Color32::from_rgb(125, 205, 255),
                );
                ui.add_space(6.0);
                resource_chip(
                    ui,
                    "Nitrogeno (N)",
                    tel.total_n,
                    tel.rate_n,
                    egui::Color32::from_rgb(80, 235, 215),
                );
                ui.add_space(6.0);
                resource_chip(
                    ui,
                    "Glucosa (C)",
                    tel.total_c,
                    tel.rate_c,
                    egui::Color32::from_rgb(255, 198, 86),
                );

                ui.separator();

                // Estado de la red (activas / hibernadas)
                ui.label(
                    egui::RichText::new(format!("Hifas: {}", tel.active_edges))
                        .color(egui::Color32::from_rgb(185, 205, 210)),
                );
                if tel.hibernated_edges > 0 {
                    ui.label(
                        egui::RichText::new(format!("({} hibernadas)", tel.hibernated_edges))
                            .color(egui::Color32::from_rgb(160, 165, 175)),
                    );
                }

                ui.separator();

                // Estado de los 2 arboles en superficie
                for tree in &network.trees {
                    let pct = (tree.canopy_health * 100.0).round() as i32;
                    let col = if tree.canopy_health >= 0.45 {
                        egui::Color32::from_rgb(115, 225, 130)
                    } else if tree.canopy_health >= 0.18 {
                        egui::Color32::from_rgb(215, 200, 105)
                    } else {
                        egui::Color32::from_rgb(165, 155, 145)
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}% (+{:.1} C/s)",
                            tree.name, pct, tree.last_c_output
                        ))
                        .color(col),
                    );
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .selectable_label(panel.open, "Balance [F12]")
                        .clicked()
                    {
                        panel.open = !panel.open;
                    }
                    if ui.button("Recargar [F5]").clicked() {
                        match Balance::load_from_path(BALANCE_PATH) {
                            Ok(loaded) => {
                                *balance = loaded;
                                toast.push("balance.toml recargado", false);
                            }
                            Err(err) => toast.push(err, true),
                        }
                    }
                });
            });
        });

    // 2. Barra inferior discreta con controles y mensaje toast
    egui::Panel::bottom("hud_bottom")
        .frame(
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 14, 20, 200))
                .inner_margin(egui::Margin::symmetric(14, 5)),
        )
        .show(&mut viewport_ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(
                        "Clic izq. + arrastrar desde nodo: Trazar hifa  |  Clic der. sobre hifa: Podar (+80% N)  |  Rueda: Zoom  |  WASD / Clic central: Camara  |  Espacio: Centrar",
                    )
                    .size(11.5)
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

    // 3. Tooltip flotante durante el trazado de hifa (costo N, tipo de destino o bloqueo)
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
                                            .map(|t| t.name)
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
                                "+ Nodo Union".to_string()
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
        // Inspeccion rapida al pasar el raton sobre cualquier nodo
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
                            "W: {:.1}  |  N: {:.1}  |  C: {:.1}",
                            node.stock.w, node.stock.n, node.stock.c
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
                            NodeKind::Union => {}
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

    // 4. Panel F12: Sliders de Balance en tiempo real + Grafica en vivo de Glucosa (C)
    if panel.open {
        let mut open = panel.open;
        egui::Window::new("Telemetria y Balanceo en Vivo [F12]")
            .open(&mut open)
            .default_width(370.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Recargar balance.toml (F5)").clicked() {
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

                // Grafica en vivo de Glucosa (C) y tasas de produccion vs mantenimiento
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
                            ui.add(egui::Slider::new(&mut balance.metabolism.kleiber_k_m, 0.0..=0.4).text("k_m upkeep D^0.75"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.root_basal_c_subsidy, 0.2..=5.0).text("subsidio Raiz C/s"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.hibernation_grace_secs, 0.5..=8.0).text("gracia hibernacion (s)"));
                            ui.add(egui::Slider::new(&mut balance.metabolism.wake_c_threshold, 0.5..=10.0).text("umbral despertar C"));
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

    Ok(())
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
            .size(11.5)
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

    // Lineas guia horizontales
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
