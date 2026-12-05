use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};

use crate::audio::AudioEngine;
use crate::balance::{BALANCE_PATH, Balance, BalanceToast};
use crate::genetics::{GeneticsState, Locus1, Locus2, Locus3};
use crate::input::{BuildTool, InteractionState, block_reason_label};
use crate::network::{MycelialNetwork, NodeKind, ResourceKind, forest_succession_essence};
use crate::render::GameSprites;
use crate::save::{DEFAULT_SAVE_PATH, MilestonesState, PrestigeState};
use crate::seasons::{Season, SeasonState};
use crate::soil::{
    DepositKind, SoilGrid, WORLD_H, WORLD_W, mother_tree_pos, root_start_pos, tree_positions,
};
use crate::vfx::FloatingTextQueue;

const BIO_TEAL: egui::Color32 = egui::Color32::from_rgb(72, 224, 186);
const BIO_AMBER: egui::Color32 = egui::Color32::from_rgb(245, 194, 86);

#[inline]
fn obsidian_bg() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(11, 16, 22, 228)
}

#[inline]
fn obsidian_subtle() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(16, 23, 32, 220)
}

#[inline]
fn bronze_border() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(70, 94, 108, 165)
}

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
}

pub struct UiSpriteIcons {
    pub union: egui::TextureId,
    pub esclerocio: egui::TextureId,
    pub osmotico: egui::TextureId,
    pub mineral: egui::TextureId,
    pub valvula: egui::TextureId,
    pub carnivoro: egui::TextureId,
    pub water: egui::TextureId,
    pub nitrogen: egui::TextureId,
    pub root: egui::TextureId,
    pub mother: egui::TextureId,
    pub essence: egui::TextureId,
}

#[derive(SystemParam)]
pub struct UiGameSnapshot<'w, 's> {
    sprites: Res<'w, GameSprites>,
    network: Res<'w, MycelialNetwork>,
    soil: Res<'w, SoilGrid>,
    season: Res<'w, SeasonState>,
    milestones: Res<'w, MilestonesState>,
    prestige: Res<'w, PrestigeState>,
    float_texts: Res<'w, FloatingTextQueue>,
    npcs: Res<'w, crate::npcs::NpcWorldState>,
    cam_q: Query<
        'w,
        's,
        (
            &'static Camera,
            &'static GlobalTransform,
            &'static Transform,
            &'static Projection,
        ),
        With<Camera2d>,
    >,
}

#[derive(SystemParam)]
pub struct UiMutableState<'w> {
    balance: ResMut<'w, Balance>,
    toast: ResMut<'w, BalanceToast>,
    panel: ResMut<'w, DebugPanelState>,
    pause_menu: ResMut<'w, PauseMenuState>,
    actions: ResMut<'w, UiActionQueue>,
    interaction: ResMut<'w, InteractionState>,
    audio: ResMut<'w, AudioEngine>,
    genetics: ResMut<'w, GeneticsState>,
}

pub fn toggle_debug_panel_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut panel: ResMut<DebugPanelState>,
    mut actions: ResMut<UiActionQueue>,
) {
    if keys.just_pressed(KeyCode::F12) {
        panel.open = !panel.open;
    }
    if keys.just_pressed(KeyCode::F5) {
        actions.save_requested = true;
    }
}

pub fn ui_hud_and_debug_system(
    mut contexts: EguiContexts,
    mut icons_cache: Local<Option<UiSpriteIcons>>,
    mut style_init: Local<bool>,
    snap: UiGameSnapshot,
    mut state: UiMutableState,
) -> Result {
    // Registrar sprites HD de agent-sprite-forge antes de tomar el contexto mutable
    if icons_cache.is_none() {
        *icons_cache = Some(UiSpriteIcons {
            union: contexts.add_image(EguiTextureHandle::Strong(snap.sprites.node_union.clone())),
            esclerocio: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.node_esclerocio.clone())),
            osmotico: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.node_osmotico.clone())),
            mineral: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.deposit_mineral.clone())),
            valvula: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.node_valvula.clone())),
            carnivoro: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.node_carnivoro.clone())),
            water: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.deposit_water.clone())),
            nitrogen: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.deposit_nitrogen.clone())),
            root: contexts.add_image(EguiTextureHandle::Strong(snap.sprites.node_root.clone())),
            mother: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.mother_tree_heart.clone())),
            essence: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.icon_spore_essence.clone())),
        });
    }

    let ctx = contexts.ctx_mut()?;
    if !*style_init {
        install_crisp_font(ctx);
        configure_botanical_style(ctx);
        *style_init = true;
    }

    let icons = icons_cache.as_ref().expect("icons_cache inicializado");
    let network = &snap.network;
    let soil = &snap.soil;
    let season = &snap.season;
    let milestones = &snap.milestones;
    let prestige = &snap.prestige;
    let cam_q = &snap.cam_q;

    let balance = &mut state.balance;
    let toast = &mut state.toast;
    let panel = &mut state.panel;
    let pause_menu = &mut state.pause_menu;
    let actions = &mut state.actions;
    let interaction = &mut state.interaction;
    let audio = &mut state.audio;
    let genetics = &mut state.genetics;

    let tel = &network.telemetry;

    // 0. Popups flotantes en coordenadas de mundo (sin bloquear puntero)
    if let Ok((camera, cam_gtf, _, _)) = cam_q.single()
        && (!snap.float_texts.items.is_empty() || !snap.npcs.active_bubbles.is_empty())
    {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("world_popups"),
        ));
        for item in &snap.float_texts.items {
            if let Ok(vp) = camera.world_to_viewport(cam_gtf, item.world_pos.extend(0.0)) {
                let u = (item.age / item.lifetime.max(0.1)).clamp(0.0, 1.0);
                let alpha = ((1.0 - u * u) * 255.0).clamp(0.0, 255.0) as u8;
                let pos = egui::pos2(vp.x, vp.y);
                let font = egui::FontId::proportional(13.0);
                painter.text(
                    pos + egui::vec2(1.0, 1.0),
                    egui::Align2::CENTER_CENTER,
                    &item.text,
                    font.clone(),
                    egui::Color32::from_rgba_unmultiplied(6, 10, 14, alpha),
                );
                painter.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    &item.text,
                    font,
                    egui::Color32::from_rgba_unmultiplied(
                        item.color[0],
                        item.color[1],
                        item.color[2],
                        alpha,
                    ),
                );
            }
        }

        // Globos de dialogo artesanales de los NPCs viajeros
        for (world_pos, speaker, line, ratio) in &snap.npcs.active_bubbles {
            if let Ok(vp) = camera.world_to_viewport(cam_gtf, world_pos.extend(0.0)) {
                let a = (ratio * 242.0).clamp(0.0, 242.0) as u8;
                let title_galley = painter.layout_no_wrap(
                    speaker.clone(),
                    egui::FontId::proportional(10.5),
                    egui::Color32::from_rgba_unmultiplied(238, 198, 118, a),
                );
                let body_galley = painter.layout(
                    line.clone(),
                    egui::FontId::proportional(11.0),
                    egui::Color32::from_rgba_unmultiplied(234, 232, 222, a),
                    205.0,
                );
                let pad = egui::vec2(10.0, 7.0);
                let w = title_galley.size().x.max(body_galley.size().x) + pad.x * 2.0;
                let h = title_galley.size().y + body_galley.size().y + pad.y * 2.0 + 3.0;
                let tip = egui::pos2(vp.x, vp.y);
                let bubble_rect = egui::Rect::from_min_size(
                    egui::pos2(tip.x - w * 0.5, tip.y - h - 7.0),
                    egui::vec2(w, h),
                );
                painter.rect_filled(
                    bubble_rect,
                    8.0,
                    egui::Color32::from_rgba_unmultiplied(22, 18, 16, a),
                );
                painter.rect_stroke(
                    bubble_rect,
                    8.0,
                    egui::Stroke::new(
                        1.1,
                        egui::Color32::from_rgba_unmultiplied(128, 104, 74, a),
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(tip.x - 5.0, bubble_rect.bottom()),
                        egui::pos2(tip.x + 5.0, bubble_rect.bottom()),
                        tip,
                    ],
                    egui::Color32::from_rgba_unmultiplied(22, 18, 16, a),
                    egui::Stroke::NONE,
                ));
                painter.galley(
                    bubble_rect.min + pad,
                    title_galley,
                    egui::Color32::WHITE,
                );
                painter.galley(
                    egui::pos2(bubble_rect.left() + pad.x, bubble_rect.top() + pad.y + 14.0),
                    body_galley,
                    egui::Color32::WHITE,
                );
            }
        }
    }

    // 1. TOP-LEFT: Capsula flotante de recursos con iconos HD
    egui::Area::new(egui::Id::new("hud_resources_pill"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(14.0, 12.0))
        .show(ctx, |ui| {
            capsule_frame(10.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    resource_pill_item(
                        ui,
                        icons.water,
                        "Agua",
                        tel.total_w,
                        tel.rate_w,
                        egui::Color32::from_rgb(125, 208, 255),
                    );
                    resource_pill_item(
                        ui,
                        icons.nitrogen,
                        "Nitro",
                        tel.total_n,
                        tel.rate_n,
                        egui::Color32::from_rgb(82, 236, 212),
                    );
                    resource_pill_item(
                        ui,
                        icons.root,
                        "Glucosa",
                        tel.total_c,
                        tel.rate_c,
                        BIO_AMBER,
                    );
                    resource_pill_item(
                        ui,
                        icons.mineral,
                        "Mineral",
                        tel.total_m,
                        tel.rate_m,
                        egui::Color32::from_rgb(208, 134, 255),
                    );

                    if prestige.ancestral_essence > 0 {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.image(egui::load::SizedTexture::new(
                                icons.essence,
                                egui::vec2(20.0, 20.0),
                            ));
                            ui.label(
                                egui::RichText::new(format!("{}", prestige.ancestral_essence))
                                    .strong()
                                    .size(14.0)
                                    .color(BIO_AMBER),
                            );
                        });
                    }

                    if !network.nematodes.is_empty() {
                        ui.separator();
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgba_unmultiplied(92, 24, 26, 220))
                            .corner_radius(6.0)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(235, 96, 86)))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("PLAGA x{}", network.nematodes.len()))
                                        .strong()
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(255, 190, 180)),
                                );
                            });
                    }
                });
            });
        });

    // 2. TOP-CENTER: Medallon de Estacion y Velocidad
    egui::Area::new(egui::Id::new("hud_season_pill"))
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
        .show(ctx, |ui| {
            capsule_frame(10.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let s_col = season_color(season.current);

                    // Punto luminoso de estacion
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.5, s_col);

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · Ano {}",
                                    season.current.label(),
                                    season.year
                                ))
                                .strong()
                                .size(12.5)
                                .color(s_col),
                            );
                            ui.label(
                                egui::RichText::new(season.current.short_hint())
                                    .size(10.5)
                                    .color(egui::Color32::from_rgb(154, 172, 182)),
                            );
                        });
                        paint_thin_progress(ui, season.progress(), 132.0, 5.0, s_col);
                    });

                    ui.add_space(4.0);
                    let pause_btn = egui::Button::new(
                        egui::RichText::new(if interaction.paused { ">" } else { "||" })
                            .strong()
                            .size(12.0),
                    )
                    .selected(interaction.paused)
                    .corner_radius(6.0);
                    if ui
                        .add_sized([26.0, 24.0], pause_btn)
                        .on_hover_text("Pausar / Reanudar [Espacio]")
                        .clicked()
                    {
                        interaction.paused = !interaction.paused;
                    }

                    for spd in [1.0_f32, 2.0, 3.0] {
                        let active = !interaction.paused
                            && (interaction.speed_multiplier - spd).abs() < 0.05;
                        let btn = egui::Button::new(
                            egui::RichText::new(format!("{spd:.0}x"))
                                .strong()
                                .size(11.5),
                        )
                        .selected(active)
                        .corner_radius(6.0);
                        if ui.add_sized([28.0, 24.0], btn).clicked() {
                            interaction.paused = false;
                            interaction.speed_multiplier = spd;
                        }
                    }
                });
            });
        });

    // 3. TOP-RIGHT: Capsula de Acciones (sin F12 en barra principal)
    let done_count = milestones.items().iter().filter(|(_, d)| *d).count();
    egui::Area::new(egui::Id::new("hud_actions_pill"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 12.0))
        .show(ctx, |ui| {
            capsule_frame(10.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            egui::Button::new("Genetica [G]")
                                .selected(panel.show_genetics)
                                .corner_radius(6.0),
                        )
                        .clicked()
                    {
                        panel.show_genetics = !panel.show_genetics;
                    }
                    if ui
                        .add(
                            egui::Button::new(format!("Objetivos ({done_count}/5)"))
                                .selected(panel.show_milestones)
                                .corner_radius(6.0),
                        )
                        .clicked()
                    {
                        panel.show_milestones = !panel.show_milestones;
                    }
                    let mute_lbl = if audio.muted { "Mute [M]" } else { "Audio [M]" };
                    if ui
                        .add(
                            egui::Button::new(mute_lbl)
                                .selected(audio.muted)
                                .corner_radius(6.0),
                        )
                        .on_hover_text(format!("Backend: {}", audio.backend_name))
                        .clicked()
                    {
                        audio.muted = !audio.muted;
                        audio.sync_settings();
                    }
                    if ui
                        .add(
                            egui::Button::new("Menu [ESC]")
                                .selected(pause_menu.open)
                                .corner_radius(6.0),
                        )
                        .clicked()
                    {
                        pause_menu.open = !pause_menu.open;
                    }
                });
            });
        });

    // 4. IZQUIERDA: Minimapa Geologico Interactivo
    draw_geological_minimap(ctx, cam_q, soil, network, &snap.npcs, interaction);

    // 5. DERECHA: Tarjeta de Ecosistema y Objetivos
    if panel.show_milestones {
        draw_milestones_card(
            ctx,
            icons,
            panel,
            actions,
            interaction,
            network,
            season,
            milestones,
            balance,
        );
    }

    // Banner celebratorio al despertar el Arbol Madre (100%)
    if network.mother_awakening >= 100.0 {
        egui::Area::new(egui::Id::new("mother_awakened_banner"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 68.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(36, 24, 52, 236))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .stroke(egui::Stroke::new(1.4, BIO_AMBER))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.image(egui::load::SizedTexture::new(
                                icons.mother,
                                egui::vec2(20.0, 20.0),
                            ));
                            ui.label(
                                egui::RichText::new("Arbol Madre Despierto · Sucesion Forestal Lista")
                                    .strong()
                                    .size(12.0)
                                    .color(BIO_AMBER),
                            );
                            if ui.small_button("Ver").clicked() {
                                interaction.cam_glide_target = Some(mother_tree_pos());
                            }
                            if ui.small_button("Sucesion").clicked() {
                                actions.succession_requested = true;
                            }
                        });
                    });
            });
    }

    // 6. ABAJO-CENTRO: Dock Flotante de 6 Herramientas con Sprites HD
    draw_tool_dock(
        ctx,
        icons,
        balance,
        network,
        interaction,
    );

    // 7. Toast centrado encima del dock + pista minima en esquina inferior izquierda
    if toast.timer > 0.0 {
        egui::Area::new(egui::Id::new("hud_toast_pill"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -108.0))
            .interactable(false)
            .show(ctx, |ui| {
                let stroke_col = if toast.is_error {
                    egui::Color32::from_rgb(235, 96, 86)
                } else {
                    BIO_TEAL
                };
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(12, 18, 26, 238))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .stroke(egui::Stroke::new(1.0, stroke_col))
                    .show(ui, |ui| {
                        let text_col = if toast.is_error {
                            egui::Color32::from_rgb(255, 148, 138)
                        } else {
                            egui::Color32::from_rgb(160, 245, 212)
                        };
                        ui.label(egui::RichText::new(&toast.message).strong().size(12.0).color(text_col));
                    });
            });
    }

    egui::Area::new(egui::Id::new("hud_bottom_hint"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0, -14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 15, 22, 185))
                .corner_radius(7.0)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(55, 76, 88, 120)))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Arrastrar: Trazar · Shift: Camara · Podar: Clic der. · F5: Guardar · Hifas: {}",
                            tel.active_edges
                        ))
                        .size(10.5)
                        .color(egui::Color32::from_rgb(154, 172, 182)),
                    );
                });
        });

    // 8. Camara de Anastomosis (Genetica 3-Loci [G]) en tarjetas de 3 columnas
    if panel.show_genetics {
        draw_genetics_window(ctx, panel, genetics);
    }

    // 9. Tooltips de trazado o inspeccion de nodo
    draw_world_tooltips(ctx, interaction, network, soil, balance, genetics);

    // 10. Panel F12 (Telemetria y Balanceo en Vivo)
    if panel.open {
        draw_balance_debug_window(ctx, panel, balance, toast, network);
    }

    // 11. Menu modal de Pausa [ESC] con velo oscuro y sprite Raiz
    if pause_menu.open {
        draw_pause_menu_modal(
            ctx,
            icons,
            pause_menu,
            actions,
            audio,
            panel,
            soil,
            prestige,
        );
    }

    Ok(())
}

fn draw_geological_minimap(
    ctx: &egui::Context,
    cam_q: &Query<
        (&Camera, &GlobalTransform, &Transform, &Projection),
        With<Camera2d>,
    >,
    soil: &SoilGrid,
    network: &MycelialNetwork,
    npcs: &crate::npcs::NpcWorldState,
    interaction: &mut InteractionState,
) {
    let (cam_y, view_half_h) = cam_q
        .single()
        .map(|(_, _, tf, proj)| {
            let scale = match proj {
                Projection::Orthographic(o) => o.scale,
                _ => 1.0,
            };
            (tf.translation.y, 450.0 * scale)
        })
        .unwrap_or((200.0, 450.0));

    egui::Area::new(egui::Id::new("geo_minimap"))
        .anchor(egui::Align2::LEFT_CENTER, egui::vec2(14.0, 0.0))
        .show(ctx, |ui| {
            capsule_frame(10.0).show(ui, |ui| {
                ui.set_width(74.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("SUBSUELO")
                            .strong()
                            .size(10.0)
                            .color(egui::Color32::from_rgb(165, 186, 196)),
                    );
                    ui.add_space(4.0);

                    let map_size = egui::vec2(68.0, 232.0);
                    let (rect, resp) = ui.allocate_exact_size(map_size, egui::Sense::click_and_drag());
                    let painter = ui.painter_at(rect);

                    let world_top = WORLD_H * 0.5;
                    let world_bot = -WORLD_H * 0.5;
                    let y_to_map = |wy: f32| -> f32 {
                        let u = ((world_top - wy) / WORLD_H).clamp(0.0, 1.0);
                        rect.top() + u * rect.height()
                    };
                    let x_to_map = |wx: f32| -> f32 {
                        let u = ((wx + WORLD_W * 0.5) / WORLD_W).clamp(0.0, 1.0);
                        rect.left() + u * rect.width()
                    };

                    // Fondo general + 4 bandas geologicas
                    painter.rect_filled(rect, 5.0, egui::Color32::from_rgb(18, 26, 38));
                    let surf_y = y_to_map(532.0);
                    let clay_y = y_to_map(190.0);
                    let lime_y = y_to_map(-310.0);

                    painter.rect_filled(
                        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), surf_y)),
                        0.0,
                        egui::Color32::from_rgb(24, 42, 62),
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left(), surf_y),
                            egui::pos2(rect.right(), clay_y),
                        ),
                        0.0,
                        egui::Color32::from_rgb(56, 39, 30),
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left(), clay_y),
                            egui::pos2(rect.right(), lime_y),
                        ),
                        0.0,
                        egui::Color32::from_rgb(72, 42, 36),
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(rect.left(), lime_y), rect.max),
                        0.0,
                        egui::Color32::from_rgb(36, 44, 68),
                    );

                    // Linea de superficie musgo
                    painter.line_segment(
                        [egui::pos2(rect.left(), surf_y), egui::pos2(rect.right(), surf_y)],
                        egui::Stroke::new(2.0, egui::Color32::from_rgb(86, 178, 92)),
                    );

                    // Aristas activas tenues
                    for e in &network.edges {
                        if let (Some(Some(nu)), Some(Some(nv))) =
                            (network.nodes.get(e.u), network.nodes.get(e.v))
                        {
                            let p0 = egui::pos2(x_to_map(nu.pos.x), y_to_map(nu.pos.y));
                            let p1 = egui::pos2(x_to_map(nv.pos.x), y_to_map(nv.pos.y));
                            let col = if e.hibernated {
                                egui::Color32::from_rgb(95, 100, 108)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(150, 235, 215, 160)
                            };
                            painter.line_segment([p0, p1], egui::Stroke::new(1.1, col));
                        }
                    }

                    // Depositos finitos luminosos
                    for dep in &soil.deposits {
                        let p = egui::pos2(x_to_map(dep.pos.x), y_to_map(dep.pos.y));
                        let active = 0.35 + 0.65 * dep.ratio();
                        let col = match dep.kind {
                            DepositKind::Water => egui::Color32::from_rgb(
                                (90.0 * active) as u8,
                                (185.0 * active) as u8,
                                (255.0 * active) as u8,
                            ),
                            DepositKind::Nitrogen => egui::Color32::from_rgb(
                                (60.0 * active) as u8,
                                (235.0 * active) as u8,
                                (200.0 * active) as u8,
                            ),
                            DepositKind::Minerals => egui::Color32::from_rgb(
                                (205.0 * active) as u8,
                                (115.0 * active) as u8,
                                (255.0 * active) as u8,
                            ),
                        };
                        painter.circle_filled(p, 2.7, col);
                    }

                    // Arboles, Raiz y Arbol Madre
                    for tree in &network.trees {
                        if let Some(Some(n)) = network.nodes.get(tree.node_idx) {
                            painter.circle_filled(
                                egui::pos2(x_to_map(n.pos.x), y_to_map(n.pos.y)),
                                2.8,
                                egui::Color32::from_rgb(125, 230, 125),
                            );
                        }
                    }
                    if let Some(Some(root)) = network.nodes.get(network.root_idx) {
                        painter.circle_filled(
                            egui::pos2(x_to_map(root.pos.x), y_to_map(root.pos.y)),
                            3.4,
                            BIO_AMBER,
                        );
                    }
                    if let Some(Some(mother)) = network.nodes.get(network.mother_tree_idx) {
                        let mp = egui::pos2(x_to_map(mother.pos.x), y_to_map(mother.pos.y));
                        painter.circle_filled(mp, 4.0, egui::Color32::from_rgb(218, 130, 255));
                        painter.circle_stroke(mp, 5.5, egui::Stroke::new(1.0, BIO_AMBER));
                    }
                    if let Some(bp) = npcs.botanist_pos {
                        painter.circle_filled(
                            egui::pos2(x_to_map(bp.x), y_to_map(bp.y)),
                            2.5,
                            egui::Color32::from_rgb(162, 226, 148),
                        );
                    }
                    if let Some(mp) = npcs.mole_pos {
                        painter.circle_filled(
                            egui::pos2(x_to_map(mp.x), y_to_map(mp.y)),
                            2.5,
                            egui::Color32::from_rgb(238, 184, 96),
                        );
                    }

                    // Marco de camara actual
                    let top_m = y_to_map(cam_y + view_half_h).clamp(rect.top(), rect.bottom());
                    let bot_m = y_to_map(cam_y - view_half_h).clamp(rect.top(), rect.bottom());
                    let cam_rect = egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 1.5, top_m),
                        egui::pos2(rect.right() - 1.5, bot_m.max(top_m + 10.0)),
                    );
                    painter.rect_filled(
                        cam_rect,
                        2.0,
                        egui::Color32::from_rgba_unmultiplied(120, 225, 200, 24),
                    );
                    painter.rect_stroke(
                        cam_rect,
                        2.0,
                        egui::Stroke::new(1.3, BIO_TEAL),
                        egui::StrokeKind::Inside,
                    );
                    painter.rect_stroke(
                        rect,
                        5.0,
                        egui::Stroke::new(1.0, bronze_border()),
                        egui::StrokeKind::Outside,
                    );

                    if (resp.clicked() || resp.dragged())
                        && let Some(pos) = resp.interact_pointer_pos()
                    {
                        let ux = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                        let uy = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                        let target_x = (-WORLD_W * 0.5 + ux * WORLD_W).clamp(-WORLD_W * 0.42, WORLD_W * 0.42);
                        let target_y = (world_top - uy * WORLD_H).clamp(world_bot + 120.0, world_top - 120.0);
                        interaction.cam_glide_target = Some(Vec2::new(target_x, target_y));
                    }

                    ui.add_space(4.0);
                    let stratum_lbl = if cam_y > 460.0 {
                        "Superficie"
                    } else if cam_y > 190.0 {
                        "Humus"
                    } else if cam_y > -310.0 {
                        "Arcilla"
                    } else {
                        "Caliza"
                    };
                    ui.label(
                        egui::RichText::new(stratum_lbl)
                            .strong()
                            .size(11.0)
                            .color(BIO_TEAL),
                    );
                });
            });
        });
}

fn draw_milestones_card(
    ctx: &egui::Context,
    icons: &UiSpriteIcons,
    panel: &mut DebugPanelState,
    actions: &mut UiActionQueue,
    interaction: &mut InteractionState,
    network: &MycelialNetwork,
    season: &SeasonState,
    milestones: &MilestonesState,
    balance: &Balance,
) {
    egui::Area::new(egui::Id::new("milestones_card"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 62.0))
        .show(ctx, |ui| {
            capsule_frame(10.0).show(ui, |ui| {
                ui.set_width(236.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("ECOSISTEMA Y METAS")
                            .strong()
                            .size(11.5)
                            .color(egui::Color32::from_rgb(220, 234, 226)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").clicked() {
                            panel.show_milestones = false;
                        }
                    });
                });
                ui.add_space(4.0);

                // Barras de vitalidad arborea (clic para enfocar)
                let tree_coords = tree_positions();
                for (t_idx, tree) in network.trees.iter().enumerate() {
                    let frac = tree.canopy_health.clamp(0.0, 1.0);
                    let col = if frac >= 0.55 {
                        egui::Color32::from_rgb(98, 224, 134)
                    } else if frac >= 0.20 {
                        BIO_AMBER
                    } else {
                        egui::Color32::from_rgb(162, 152, 144)
                    };
                    let resp = ui
                        .vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&tree.name).size(11.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.0}% (+{:.1} C/s)",
                                            frac * 100.0,
                                            tree.last_c_output
                                        ))
                                        .size(10.5)
                                        .color(col),
                                    );
                                });
                            });
                            paint_thin_progress(ui, frac, 228.0, 5.0, col);
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Clic para enfocar camara");
                    if resp.clicked() && let Some(&pos) = tree_coords.get(t_idx) {
                        interaction.cam_glide_target = Some(pos);
                    }
                    ui.add_space(3.0);
                }

                // Barra de despertar del Arbol Madre (clic para enfocar)
                let mother_frac = (network.mother_awakening / 100.0).clamp(0.0, 1.0);
                let mother_col = egui::Color32::from_rgb(212, 136, 255);
                let mother_resp = ui
                    .vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.image(egui::load::SizedTexture::new(
                                icons.mother,
                                egui::vec2(14.0, 14.0),
                            ));
                            ui.label(egui::RichText::new("Arbol Madre").size(11.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{:.0}%", network.mother_awakening))
                                        .size(10.5)
                                        .color(mother_col),
                                );
                            });
                        });
                        paint_thin_progress(ui, mother_frac, 228.0, 5.0, mother_col);
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Clic para enfocar Arbol Madre en Caliza");
                if mother_resp.clicked() {
                    interaction.cam_glide_target = Some(mother_tree_pos());
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(2.0);

                let milestone_targets = [
                    root_start_pos(),
                    tree_coords[1],
                    root_start_pos(),
                    Vec2::new(0.0, -450.0),
                    mother_tree_pos(),
                ];
                for (m_idx, (title, done)) in milestones.items().into_iter().enumerate() {
                    let m_resp = ui
                        .horizontal(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
                            if done {
                                ui.painter().circle_filled(
                                    r.center(),
                                    4.0,
                                    egui::Color32::from_rgb(98, 228, 145),
                                );
                            } else {
                                ui.painter().circle_stroke(
                                    r.center(),
                                    4.0,
                                    egui::Stroke::new(1.2, egui::Color32::from_rgb(112, 128, 138)),
                                );
                            }
                            let col = if done {
                                egui::Color32::from_rgb(156, 236, 180)
                            } else {
                                egui::Color32::from_rgb(186, 198, 206)
                            };
                            ui.label(egui::RichText::new(title).size(11.0).color(col));
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if m_resp.clicked() {
                        interaction.cam_glide_target = Some(milestone_targets[m_idx]);
                    }
                }

                if network.mother_awakening >= 100.0 {
                    ui.add_space(6.0);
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

                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgba_unmultiplied(46, 32, 68, 225))
                        .corner_radius(7.0)
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .stroke(egui::Stroke::new(1.0, BIO_AMBER))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.image(egui::load::SizedTexture::new(
                                    icons.essence,
                                    egui::vec2(20.0, 20.0),
                                ));
                                ui.label(
                                    egui::RichText::new(format!("Sucesion lista (+{ea} Esencia)"))
                                        .strong()
                                        .size(11.5)
                                        .color(BIO_AMBER),
                                );
                            });
                            if ui
                                .add_sized(
                                    [214.0, 24.0],
                                    egui::Button::new("Ejecutar Sucesion Forestal").corner_radius(6.0),
                                )
                                .clicked()
                            {
                                actions.succession_requested = true;
                            }
                        });
                }
            });
        });
}

fn draw_tool_dock(
    ctx: &egui::Context,
    icons: &UiSpriteIcons,
    balance: &Balance,
    network: &MycelialNetwork,
    interaction: &mut InteractionState,
) {
    let total_n = network.total_nitrogen();
    let total_m = network.total_minerals();

    let slots = [
        (
            BuildTool::Union,
            "1",
            "Union",
            "Base N".to_string(),
            icons.union,
            true,
            "Nodo basico de bifurcacion para expandir la red.",
        ),
        (
            BuildTool::Esclerocio,
            "2",
            "Esclerocio",
            format!("+{:.0} N", balance.organs.esclerocio_extra_n),
            icons.esclerocio,
            total_n >= balance.organs.esclerocio_extra_n,
            "Almacen 3.2x para guardar reservas en Verano y sobrevivir el Invierno.",
        ),
        (
            BuildTool::CorazonOsmotico,
            "3",
            "Osmotico",
            format!("+{:.0} N", balance.organs.osmotico_extra_n),
            icons.osmotico,
            total_n >= balance.organs.osmotico_extra_n,
            "Bomba activa contra gravedad desde Arcilla/Caliza (consume C/s).",
        ),
        (
            BuildTool::Calcify,
            "4",
            "Calcificar",
            format!("{:.0} M", balance.organs.calcify_cost_m),
            icons.mineral,
            total_m >= balance.organs.calcify_cost_m,
            "Clic sobre una hifa para blindarla: evita atrofia y fugas de nematodos.",
        ),
        (
            BuildTool::Valvula,
            "5",
            "Valvula",
            format!("+{:.0} N", balance.organs.valvula_extra_n),
            icons.valvula,
            total_n >= balance.organs.valvula_extra_n,
            "Se cierra automaticamente si detecta plagas cercanas (clic para conmutar).",
        ),
        (
            BuildTool::Carnivoro,
            "6",
            "Carnivoro",
            format!("+{:.0} N", balance.organs.carnivoro_extra_n),
            icons.carnivoro,
            total_n >= balance.organs.carnivoro_extra_n,
            "Captura nematodos cercanos y los digiere en Nitrogeno (+18 N).",
        ),
    ];

    egui::Area::new(egui::Id::new("hud_tool_dock"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -14.0))
        .show(ctx, |ui| {
            capsule_frame(12.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    for (tool, key_num, title, cost, tex, affordable, tip) in slots {
                        let active = interaction.tool == tool;
                        let slot_size = egui::vec2(74.0, 74.0);
                        let (rect, resp) = ui.allocate_exact_size(slot_size, egui::Sense::click());
                        let painter = ui.painter_at(rect);

                        let bg = if active {
                            egui::Color32::from_rgba_unmultiplied(24, 56, 54, 240)
                        } else if resp.hovered() {
                            egui::Color32::from_rgba_unmultiplied(24, 34, 46, 235)
                        } else {
                            obsidian_subtle()
                        };
                        let border = if active {
                            egui::Stroke::new(1.6, BIO_TEAL)
                        } else if resp.hovered() {
                            egui::Stroke::new(1.2, egui::Color32::from_rgb(104, 146, 162))
                        } else {
                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(54, 74, 86, 150))
                        };

                        painter.rect_filled(rect, 8.0, bg);
                        painter.rect_stroke(rect, 8.0, border, egui::StrokeKind::Inside);

                        // Sprite centrado arriba
                        let img_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + 24.0),
                            egui::vec2(34.0, 34.0),
                        );
                        let tint = if affordable {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgba_unmultiplied(180, 180, 185, 160)
                        };
                        painter.image(
                            tex,
                            img_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            tint,
                        );

                        // Insignia numerica [1..6]
                        painter.text(
                            egui::pos2(rect.left() + 6.0, rect.top() + 5.0),
                            egui::Align2::LEFT_TOP,
                            key_num,
                            egui::FontId::proportional(10.0),
                            if active {
                                BIO_TEAL
                            } else {
                                egui::Color32::from_rgb(142, 162, 174)
                            },
                        );

                        // Nombre y costo
                        painter.text(
                            egui::pos2(rect.center().x, rect.bottom() - 21.0),
                            egui::Align2::CENTER_CENTER,
                            title,
                            egui::FontId::proportional(10.8),
                            egui::Color32::from_rgb(228, 238, 234),
                        );

                        let cost_col = if !affordable {
                            egui::Color32::from_rgb(235, 112, 102)
                        } else if tool == BuildTool::Calcify {
                            egui::Color32::from_rgb(208, 134, 255)
                        } else if tool == BuildTool::Union {
                            egui::Color32::from_rgb(142, 168, 178)
                        } else {
                            egui::Color32::from_rgb(94, 234, 208)
                        };
                        painter.text(
                            egui::pos2(rect.center().x, rect.bottom() - 8.5),
                            egui::Align2::CENTER_CENTER,
                            cost,
                            egui::FontId::proportional(10.0),
                            cost_col,
                        );

                        if resp.clicked() {
                            interaction.tool = tool;
                        }
                        resp.on_hover_text(tip);
                    }
                });
            });
        });
}

fn draw_genetics_window(
    ctx: &egui::Context,
    panel: &mut DebugPanelState,
    genetics: &mut GeneticsState,
) {
    let mut open = panel.show_genetics;
    egui::Window::new("Camara de Anastomosis · Genetica 3-Loci [G]")
        .open(&mut open)
        .default_width(590.0)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("Combina 3 loci independientes; cada adaptacion conlleva un coste metabolico real.")
                    .size(11.5)
                    .color(egui::Color32::from_rgb(165, 184, 194)),
            );
            ui.add_space(6.0);

            draw_locus_cards(
                ui,
                "Locus 1 — Enzima de Captacion",
                &mut genetics.locus1,
                [
                    (Locus1::Estandar, "Equilibrada", "Sin penalizaciones"),
                    (Locus1::Litofaga, "Perfora roca dura · +30% M", "-15% extraccion W · 2.2x N en roca"),
                    (Locus1::Hidrofila, "+40% extraccion W", "-20% extraccion N"),
                ],
            );
            ui.add_space(6.0);

            draw_locus_cards(
                ui,
                "Locus 2 — Tejido Vascular",
                &mut genetics.locus2,
                [
                    (Locus2::Elastico, "Flujo y upkeep base", "Sin penalizaciones"),
                    (Locus2::Rizomorfo, "+45% diam. max · +30% c_q", "+25% mantenimiento Kleiber"),
                    (Locus2::Austero, "-35% mantenimiento Kleiber", "-20% capacidad maxima c_q"),
                ],
            );
            ui.add_space(6.0);

            draw_locus_cards(
                ui,
                "Locus 3 — Simbiosis y Defensa",
                &mut genetics.locus3,
                [
                    (Locus3::Mutualista, "+25% C_max · +40% hojarasca", "-20% bombeo extractor"),
                    (Locus3::Esclerotica, "+65% almacen Esclerocio", "-15% refuerzo Physarum"),
                    (Locus3::Depredadora, "+50% radio y +50% N Carnivoro", "-15% C_max arboreo"),
                ],
            );
        });
    panel.show_genetics = open;
}

fn draw_locus_cards<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    heading: &str,
    selected: &mut T,
    options: [(T, &str, &str); 3],
) where
    T: LocusLabel,
{
    ui.label(egui::RichText::new(heading).strong().size(12.5).color(BIO_TEAL));
    ui.add_space(3.0);
    ui.columns(3, |cols| {
        for (idx, (val, pro, con)) in options.into_iter().enumerate() {
            let active = *selected == val;
            let frame = egui::Frame::NONE
                .fill(if active {
                    egui::Color32::from_rgba_unmultiplied(24, 54, 52, 235)
                } else {
                    obsidian_subtle()
                })
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(9, 7))
                .stroke(egui::Stroke::new(
                    if active { 1.5 } else { 1.0 },
                    if active { BIO_TEAL } else { bronze_border() },
                ));

            let resp = frame
                .show(&mut cols[idx], |ui| {
                    ui.set_min_height(62.0);
                    ui.label(
                        egui::RichText::new(val.short_title())
                            .strong()
                            .size(12.0)
                            .color(if active {
                                egui::Color32::WHITE
                            } else {
                                egui::Color32::from_rgb(205, 218, 224)
                            }),
                    );
                    ui.label(
                        egui::RichText::new(pro)
                            .size(10.5)
                            .color(egui::Color32::from_rgb(122, 226, 162)),
                    );
                    ui.label(
                        egui::RichText::new(con)
                            .size(10.0)
                            .color(egui::Color32::from_rgb(235, 146, 134)),
                    );
                })
                .response
                .interact(egui::Sense::click());

            if resp.clicked() {
                *selected = val;
            }
        }
    });
}

trait LocusLabel {
    fn short_title(self) -> &'static str;
}

impl LocusLabel for Locus1 {
    fn short_title(self) -> &'static str {
        self.label()
    }
}

impl LocusLabel for Locus2 {
    fn short_title(self) -> &'static str {
        self.label()
    }
}

impl LocusLabel for Locus3 {
    fn short_title(self) -> &'static str {
        self.label()
    }
}

fn draw_pause_menu_modal(
    ctx: &egui::Context,
    icons: &UiSpriteIcons,
    pause_menu: &mut PauseMenuState,
    actions: &mut UiActionQueue,
    audio: &mut AudioEngine,
    panel: &mut DebugPanelState,
    soil: &SoilGrid,
    prestige: &PrestigeState,
) {
    // Velo oscuro sobre el mundo
    egui::Area::new(egui::Id::new("pause_backdrop"))
        .fixed_pos(egui::Pos2::ZERO)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let screen = ctx.viewport_rect();
            ui.allocate_rect(screen, egui::Sense::click());
            ui.painter().rect_filled(
                screen,
                0.0,
                egui::Color32::from_rgba_unmultiplied(5, 8, 13, 165),
            );
        });

    egui::Window::new("MYCELARIUM")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(300.0)
        .frame(capsule_frame(12.0).inner_margin(egui::Margin::symmetric(20, 18)))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.image(egui::load::SizedTexture::new(
                    icons.root,
                    egui::vec2(48.0, 48.0),
                ));
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("MYCELARIUM")
                        .strong()
                        .size(18.0)
                        .color(egui::Color32::from_rgb(225, 240, 232)),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Semilla #{} · Generacion {} · Pausa",
                        soil.seed, prestige.generation
                    ))
                    .size(11.5)
                    .color(BIO_TEAL),
                );
            });
            ui.add_space(10.0);

            ui.vertical_centered_justified(|ui| {
                if ui
                    .add_sized([260.0, 30.0], egui::Button::new("Continuar").corner_radius(7.0))
                    .clicked()
                {
                    pause_menu.open = false;
                }
                ui.add_space(4.0);
                if ui
                    .add_sized(
                        [260.0, 28.0],
                        egui::Button::new(format!("Guardar Partida ({DEFAULT_SAVE_PATH})"))
                            .corner_radius(7.0),
                    )
                    .clicked()
                {
                    actions.save_requested = true;
                    pause_menu.open = false;
                }
                let has_save = std::path::Path::new(DEFAULT_SAVE_PATH).exists();
                if ui
                    .add_enabled(
                        has_save,
                        egui::Button::new("Cargar Partida")
                            .min_size(egui::vec2(260.0, 28.0))
                            .corner_radius(7.0),
                    )
                    .clicked()
                {
                    actions.load_requested = true;
                    pause_menu.open = false;
                }
                if ui
                    .add_sized([260.0, 28.0], egui::Button::new("Nueva Partida").corner_radius(7.0))
                    .clicked()
                {
                    actions.new_game_requested = true;
                    pause_menu.open = false;
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);

            let mut muted = audio.muted;
            if ui
                .checkbox(&mut muted, format!("Silenciar Audio [M] ({})", audio.backend_name))
                .changed()
            {
                audio.muted = muted;
                audio.sync_settings();
            }
            if ui
                .add(egui::Slider::new(&mut audio.volume, 0.0..=1.0).text("Volumen"))
                .changed()
            {
                audio.sync_settings();
            }

            ui.add_space(6.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button("Genetica [G]")
                    .clicked()
                {
                    panel.show_genetics = !panel.show_genetics;
                }
                if ui
                    .button("Balance Avanzado [F12]")
                    .clicked()
                {
                    panel.open = !panel.open;
                    pause_menu.open = false;
                }
            });
        });
}

fn draw_world_tooltips(
    ctx: &egui::Context,
    interaction: &InteractionState,
    network: &MycelialNetwork,
    soil: &SoilGrid,
    balance: &Balance,
    genetics: &GeneticsState,
) {
    if let Some(drag) = &interaction.drag {
        if let Some(pointer) = ctx.pointer_latest_pos() {
            egui::Area::new(egui::Id::new("drag_tooltip"))
                .fixed_pos(pointer + egui::vec2(18.0, -14.0))
                .interactable(false)
                .show(ctx, |ui| {
                    capsule_frame(8.0).show(ui, |ui| {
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
                capsule_frame(8.0).show(ui, |ui| {
                    ui.set_max_width(235.0);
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
                    ui.label(egui::RichText::new(title).strong().size(12.5));
                    ui.add_space(2.0);

                    let cap_mult = if node.kind == NodeKind::Esclerocio {
                        balance.organs.esclerocio_cap_mult * genetics.esclerocio_cap_mult()
                    } else {
                        1.0
                    };
                    micro_stock_bar(
                        ui,
                        "W",
                        node.stock.w,
                        balance.extraction.node_capacity_w * cap_mult,
                        egui::Color32::from_rgb(125, 208, 255),
                    );
                    micro_stock_bar(
                        ui,
                        "N",
                        node.stock.n,
                        balance.extraction.node_capacity_n * cap_mult,
                        egui::Color32::from_rgb(82, 236, 212),
                    );
                    micro_stock_bar(
                        ui,
                        "C",
                        node.stock.c,
                        balance.extraction.node_capacity_c * cap_mult,
                        BIO_AMBER,
                    );
                    if node.stock.m > 0.05 || matches!(node.kind, NodeKind::ArbolMadre) {
                        micro_stock_bar(
                            ui,
                            "M",
                            node.stock.m,
                            balance.extraction.node_capacity_m * cap_mult,
                            egui::Color32::from_rgb(208, 134, 255),
                        );
                    }

                    ui.add_space(2.0);
                    match node.kind {
                        NodeKind::Raiz => {
                            let res = node.stock.n.min(balance.economy.root_protected_n_reserve);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Colchon protegido: {:.1}/{:.0} N",
                                    res, balance.economy.root_protected_n_reserve
                                ))
                                .size(11.0)
                                .color(BIO_TEAL),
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
                                BIO_AMBER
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
                                    cap_mult, node.volume
                                ))
                                .size(11.0)
                                .color(BIO_AMBER),
                            );
                        }
                        NodeKind::Valvula => {
                            ui.label(
                                egui::RichText::new(if node.valve_closed {
                                    "CERRADA (clic izq. para abrir)"
                                } else {
                                    "ABIERTA (cierre auto ante plaga)"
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
                                    .color(BIO_TEAL),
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
                                    .color(BIO_TEAL),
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
                            .size(10.5)
                            .color(egui::Color32::from_rgb(148, 166, 178)),
                    );
                });
            });
    } else if let Some(edge_idx) = interaction.hovered_edge
        && let Some(edge) = network.edges.get(edge_idx)
        && let Some(pointer) = ctx.pointer_latest_pos()
    {
        egui::Area::new(egui::Id::new("edge_inspect_tooltip"))
            .fixed_pos(pointer + egui::vec2(18.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                capsule_frame(8.0).show(ui, |ui| {
                    ui.set_max_width(240.0);
                    let (title, title_col) = if edge.is_calcified {
                        ("Hifa Calcificada", egui::Color32::from_rgb(208, 134, 255))
                    } else if edge.hibernated {
                        ("Hifa Hibernada", egui::Color32::from_rgb(160, 168, 178))
                    } else {
                        ("Hifa Activa", BIO_TEAL)
                    };
                    ui.label(egui::RichText::new(title).strong().size(12.5).color(title_col));

                    let dom_lbl = match edge.dominant {
                        ResourceKind::Water => "Agua (W)",
                        ResourceKind::Nitrogen => "Nitrogeno (N)",
                        ResourceKind::Glucose => "Glucosa (C)",
                        ResourceKind::Minerals => "Minerales (M)",
                    };
                    let upkeep = balance.metabolism.kleiber_k_m
                        * edge.length
                        * edge.diameter.powf(0.75)
                        * genetics.kleiber_mult();

                    ui.label(
                        egui::RichText::new(format!(
                            "Diametro {:.2} · Longitud {:.1} m",
                            edge.diameter, edge.length
                        ))
                        .size(11.0),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "Flujo {:.1} ({dom_lbl}) · -{:.2} C/s",
                            edge.flow.abs(),
                            upkeep
                        ))
                        .size(11.0)
                        .color(BIO_AMBER),
                    );

                    if !edge.is_calcified && edge.leak_accum > 0.05 {
                        let leak_frac =
                            (edge.leak_accum / balance.pests.leak_threshold.max(0.1)).clamp(0.0, 1.0);
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Riesgo de fuga: {:.0}%",
                                leak_frac * 100.0
                            ))
                            .size(10.5)
                            .color(egui::Color32::from_rgb(255, 132, 112)),
                        );
                        paint_thin_progress(
                            ui,
                            leak_frac,
                            180.0,
                            4.5,
                            egui::Color32::from_rgb(255, 118, 92),
                        );
                    }

                    ui.add_space(2.0);
                    let action_hint = if interaction.tool == BuildTool::Calcify {
                        format!("Clic izq.: Calcificar ({:.0} M)", balance.organs.calcify_cost_m)
                    } else {
                        let refund = edge.build_cost_n * balance.economy.prune_refund_ratio;
                        format!("Clic der.: Podar (+{refund:.1} N)")
                    };
                    ui.label(
                        egui::RichText::new(action_hint)
                            .size(10.5)
                            .color(egui::Color32::from_rgb(154, 174, 184)),
                    );
                });
            });
    }
}

fn draw_balance_debug_window(
    ctx: &egui::Context,
    panel: &mut DebugPanelState,
    balance: &mut Balance,
    toast: &mut BalanceToast,
    network: &MycelialNetwork,
) {
    let tel = &network.telemetry;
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
                .color(BIO_AMBER),
            );
            draw_glucose_chart(ui, network);

            ui.separator();

            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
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

fn capsule_frame(radius: f32) -> egui::Frame {
    egui::Frame::NONE
        .fill(obsidian_bg())
        .corner_radius(radius)
        .inner_margin(egui::Margin::symmetric(11, 7))
        .stroke(egui::Stroke::new(1.0, bronze_border()))
}

fn resource_pill_item(
    ui: &mut egui::Ui,
    tex: egui::TextureId,
    _name: &str,
    amount: f32,
    rate: f32,
    color: egui::Color32,
) {
    let sign = if rate >= 0.0 { "+" } else { "" };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.image(egui::load::SizedTexture::new(tex, egui::vec2(22.0, 22.0)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                egui::RichText::new(format!("{amount:.1}"))
                    .strong()
                    .size(14.5)
                    .color(color),
            );
            let rate_col = if rate >= -0.05 {
                egui::Color32::from_rgb(130, 225, 168)
            } else {
                egui::Color32::from_rgb(245, 134, 120)
            };
            ui.label(
                egui::RichText::new(format!("{sign}{rate:.1}/s"))
                    .size(10.0)
                    .color(rate_col),
            );
        });
    });
}

fn paint_thin_progress(
    ui: &mut egui::Ui,
    frac: f32,
    width: f32,
    height: f32,
    fill: egui::Color32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, height * 0.5, egui::Color32::from_rgb(22, 30, 40));
    let w = (rect.width() * frac.clamp(0.0, 1.0)).max(if frac > 0.02 { 3.0 } else { 0.0 });
    if w > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        painter.rect_filled(fill_rect, height * 0.5, fill);
    }
}

fn micro_stock_bar(
    ui: &mut egui::Ui,
    symbol: &str,
    amount: f32,
    cap: f32,
    color: egui::Color32,
) {
    let frac = (amount / cap.max(1.0)).clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{symbol}:"))
                .strong()
                .size(10.5)
                .color(color),
        );
        paint_thin_progress(ui, frac, 112.0, 5.0, color);
        ui.label(
            egui::RichText::new(format!("{amount:.1}"))
                .size(10.5)
                .color(egui::Color32::from_rgb(212, 224, 230)),
        );
    });
}

fn season_color(s: Season) -> egui::Color32 {
    match s {
        Season::Spring => egui::Color32::from_rgb(112, 226, 172),
        Season::Summer => egui::Color32::from_rgb(255, 206, 90),
        Season::Autumn => egui::Color32::from_rgb(240, 146, 72),
        Season::Winter => egui::Color32::from_rgb(162, 214, 255),
    }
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
        egui::Stroke::new(2.0, BIO_AMBER),
    ));

    painter.text(
        egui::pos2(inner.left() + 2.0, inner.top()),
        egui::Align2::LEFT_TOP,
        format!("C max {:.0} (dorado) · Prod/Upkeep max {:.1}/s", max_c, max_rate),
        egui::FontId::proportional(10.5),
        egui::Color32::from_rgb(150, 168, 178),
    );
}

fn install_crisp_font(ctx: &egui::Context) {
    let font_path = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";
    if let Ok(bytes) = std::fs::read(font_path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("liberation".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.insert(0, "liberation".to_owned());
        }
        ctx.set_fonts(fonts);
    }
}

fn configure_botanical_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgba_unmultiplied(12, 18, 25, 244);
    visuals.panel_fill = obsidian_bg();
    visuals.window_stroke = egui::Stroke::new(1.0, bronze_border());
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(22, 32, 43);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(44, 62, 74));
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(32, 48, 62);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, BIO_TEAL);
    visuals.selection.bg_fill = egui::Color32::from_rgb(32, 92, 84);
    visuals.selection.stroke = egui::Stroke::new(1.2, BIO_TEAL);
    ctx.set_visuals(visuals);
}
