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

// Paleta organica: pergamino natural, tintas sepia/musgo/herrumbre y nogal tallado con laton
const INK_DARK: egui::Color32 = egui::Color32::from_rgb(42, 29, 19);
const INK_MUTED: egui::Color32 = egui::Color32::from_rgb(96, 74, 52);
const INK_MOSS: egui::Color32 = egui::Color32::from_rgb(42, 98, 52);
const INK_RUST: egui::Color32 = egui::Color32::from_rgb(148, 56, 38);
const INK_OCHRE: egui::Color32 = egui::Color32::from_rgb(154, 102, 30);
const INK_PLUM: egui::Color32 = egui::Color32::from_rgb(104, 54, 112);

const CREAM_TEXT: egui::Color32 = egui::Color32::from_rgb(240, 228, 204);
const MUTED_BARK_TEXT: egui::Color32 = egui::Color32::from_rgb(186, 168, 142);
const BRASS_GOLD: egui::Color32 = egui::Color32::from_rgb(218, 170, 86);
const MOSS_LIGHT: egui::Color32 = egui::Color32::from_rgb(148, 198, 126);
const RUST_LIGHT: egui::Color32 = egui::Color32::from_rgb(220, 120, 92);
const WATER_INK: egui::Color32 = egui::Color32::from_rgb(138, 186, 214);
const NITRO_INK: egui::Color32 = egui::Color32::from_rgb(150, 204, 152);
const MINERAL_INK: egui::Color32 = egui::Color32::from_rgb(196, 146, 206);

#[inline]
fn bark_bg() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(34, 25, 18, 236)
}

#[inline]
fn bark_slot() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(24, 18, 13, 228)
}

#[inline]
fn brass_border() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(142, 110, 68, 190)
}

#[inline]
fn font_display(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("display".into()))
}

#[inline]
fn font_italic(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("italic".into()))
}

#[inline]
fn font_serif(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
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
    pub parchment_page: egui::TextureId,
    pub parchment_bubble: egui::TextureId,
    pub wood_plaque: egui::TextureId,
    pub wood_tray: egui::TextureId,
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
    mut style_init: Local<u8>,
    snap: UiGameSnapshot,
    mut state: UiMutableState,
) -> Result {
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
            parchment_page: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.ui_parchment_page.clone())),
            parchment_bubble: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.ui_parchment_bubble.clone())),
            wood_plaque: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.ui_wood_plaque.clone())),
            wood_tray: contexts
                .add_image(EguiTextureHandle::Strong(snap.sprites.ui_wood_tray.clone())),
        });
    }

    let ctx = contexts.ctx_mut()?;
    if *style_init == 0 {
        install_botanical_fonts(ctx);
        configure_botanical_style(ctx);
        *style_init = 1;
        return Ok(());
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

    // 0. Popups en mundo y globos de notas de campo en pergamino para los NPCs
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
                let font = font_display(13.5);
                painter.text(
                    pos + egui::vec2(1.0, 1.0),
                    egui::Align2::CENTER_CENTER,
                    &item.text,
                    font.clone(),
                    egui::Color32::from_rgba_unmultiplied(20, 14, 9, alpha),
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

        let uv_full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        for (world_pos, speaker, line, ratio) in &snap.npcs.active_bubbles {
            if let Ok(vp) = camera.world_to_viewport(cam_gtf, world_pos.extend(0.0)) {
                let a = (ratio * 248.0).clamp(0.0, 248.0) as u8;
                let title_galley = painter.layout_no_wrap(
                    speaker.clone(),
                    font_display(11.0),
                    egui::Color32::from_rgba_unmultiplied(86, 48, 22, a),
                );
                let body_galley = painter.layout(
                    line.clone(),
                    font_italic(11.5),
                    egui::Color32::from_rgba_unmultiplied(44, 30, 19, a),
                    206.0,
                );
                let pad = egui::vec2(13.0, 10.0);
                let w = title_galley.size().x.max(body_galley.size().x) + pad.x * 2.0;
                let h = title_galley.size().y + body_galley.size().y + pad.y * 2.0 + 4.0;
                let tip = egui::pos2(vp.x, vp.y);
                let bubble_rect = egui::Rect::from_min_size(
                    egui::pos2(tip.x - w * 0.5, tip.y - h - 9.0),
                    egui::vec2(w, h),
                );

                // Sombra sutil de papel + textura pergamino
                painter.rect_filled(
                    bubble_rect.translate(egui::vec2(2.0, 3.0)),
                    10.0,
                    egui::Color32::from_rgba_unmultiplied(12, 8, 5, (a as f32 * 0.42) as u8),
                );
                painter.image(
                    icons.parchment_bubble,
                    bubble_rect,
                    uv_full,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, a),
                );
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(tip.x - 6.0, bubble_rect.bottom() - 3.0),
                        egui::pos2(tip.x + 6.0, bubble_rect.bottom() - 3.0),
                        tip,
                    ],
                    egui::Color32::from_rgba_unmultiplied(214, 196, 162, a),
                    egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(68, 48, 30, a),
                    ),
                ));
                painter.galley(bubble_rect.min + pad, title_galley, egui::Color32::WHITE);
                painter.galley(
                    egui::pos2(bubble_rect.left() + pad.x, bubble_rect.top() + pad.y + 15.0),
                    body_galley,
                    egui::Color32::WHITE,
                );
            }
        }
    }

    // 1. TOP-LEFT: Placa tallada de reservas botanicas
    egui::Area::new(egui::Id::new("hud_resources_pill"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(14.0, 12.0))
        .show(ctx, |ui| {
            show_textured_panel(ui, icons.wood_plaque, egui::Margin::symmetric(14, 9), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 13.0;
                    resource_plaque_item(ui, icons.water, tel.total_w, tel.rate_w, WATER_INK);
                    resource_plaque_item(ui, icons.nitrogen, tel.total_n, tel.rate_n, NITRO_INK);
                    resource_plaque_item(ui, icons.root, tel.total_c, tel.rate_c, BRASS_GOLD);
                    resource_plaque_item(ui, icons.mineral, tel.total_m, tel.rate_m, MINERAL_INK);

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
                                    .font(font_display(14.0))
                                    .color(BRASS_GOLD),
                            );
                        });
                    }

                    if !network.nematodes.is_empty() {
                        ui.separator();
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgba_unmultiplied(92, 32, 24, 225))
                            .corner_radius(5.0)
                            .inner_margin(egui::Margin::symmetric(7, 3))
                            .stroke(egui::Stroke::new(1.0, RUST_LIGHT))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("PLAGA x{}", network.nematodes.len()))
                                        .font(font_display(11.0))
                                        .color(CREAM_TEXT),
                                );
                            });
                    }
                });
            });
        });

    // 2. TOP-CENTER: Reloj circular de estaciones estilo Don't Starve en nogal tallado
    egui::Area::new(egui::Id::new("hud_season_pill"))
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 10.0))
        .show(ctx, |ui| {
            show_textured_panel(ui, icons.wood_plaque, egui::Margin::symmetric(14, 7), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    paint_season_dial(ui, season);

                    let s_col = season_warm_color(season.current);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · Año {}",
                                season.current.label(),
                                season.year
                            ))
                            .font(font_display(13.0))
                            .color(s_col),
                        );
                        ui.label(
                            egui::RichText::new(season.current.short_hint())
                                .font(font_italic(10.5))
                                .color(MUTED_BARK_TEXT),
                        );
                    });

                    ui.add_space(4.0);
                    let pause_btn = egui::Button::new(
                        egui::RichText::new(if interaction.paused { ">" } else { "||" })
                            .font(font_display(11.5))
                            .color(CREAM_TEXT),
                    )
                    .selected(interaction.paused)
                    .corner_radius(5.0);
                    if ui
                        .add_sized([25.0, 24.0], pause_btn)
                        .on_hover_text("Pausar / Reanudar [Espacio]")
                        .clicked()
                    {
                        interaction.paused = !interaction.paused;
                    }

                    for (spd, numeral) in [(1.0_f32, "I"), (2.0, "II"), (3.0, "III")] {
                        let active = !interaction.paused
                            && (interaction.speed_multiplier - spd).abs() < 0.05;
                        let btn = egui::Button::new(
                            egui::RichText::new(numeral)
                                .font(font_display(11.0))
                                .color(if active { BRASS_GOLD } else { CREAM_TEXT }),
                        )
                        .selected(active)
                        .corner_radius(5.0);
                        if ui.add_sized([26.0, 24.0], btn).clicked() {
                            interaction.paused = false;
                            interaction.speed_multiplier = spd;
                        }
                    }
                });
            });
        });

    // 3. TOP-RIGHT: Pestañas de cuaderno en placa de nogal
    let done_count = milestones.items().iter().filter(|(_, d)| *d).count();
    egui::Area::new(egui::Id::new("hud_actions_pill"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 12.0))
        .show(ctx, |ui| {
            show_textured_panel(ui, icons.wood_plaque, egui::Margin::symmetric(12, 9), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Genetica [G]").font(font_serif(12.0)),
                            )
                            .selected(panel.show_genetics)
                            .corner_radius(5.0),
                        )
                        .clicked()
                    {
                        panel.show_genetics = !panel.show_genetics;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(format!("Diario ({done_count}/5)"))
                                    .font(font_serif(12.0)),
                            )
                            .selected(panel.show_milestones)
                            .corner_radius(5.0),
                        )
                        .clicked()
                    {
                        panel.show_milestones = !panel.show_milestones;
                    }
                    let mute_lbl = if audio.muted { "Mudo [M]" } else { "Audio [M]" };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(mute_lbl).font(font_serif(12.0)))
                                .selected(audio.muted)
                                .corner_radius(5.0),
                        )
                        .on_hover_text(format!("Backend: {}", audio.backend_name))
                        .clicked()
                    {
                        audio.muted = !audio.muted;
                        audio.sync_settings();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Pausa [ESC]").font(font_serif(12.0)),
                            )
                            .selected(pause_menu.open)
                            .corner_radius(5.0),
                        )
                        .clicked()
                    {
                        pause_menu.open = !pause_menu.open;
                    }
                });
            });
        });

    // 4. IZQUIERDA: Corte Geologico en madera tallada
    draw_geological_minimap(ctx, cam_q, soil, network, &snap.npcs, interaction);

    // 5. DERECHA: Hoja de Pergamino "Diario del Bosque"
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

    // Banner celebratorio en pergamino al despertar el Arbol Madre (100%)
    if network.mother_awakening >= 100.0 {
        egui::Area::new(egui::Id::new("mother_awakened_banner"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 74.0))
            .show(ctx, |ui| {
                show_textured_panel(
                    ui,
                    icons.parchment_bubble,
                    egui::Margin::symmetric(16, 8),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.image(egui::load::SizedTexture::new(
                                icons.mother,
                                egui::vec2(20.0, 20.0),
                            ));
                            ui.label(
                                egui::RichText::new(
                                    "Arbol Madre Despierto · Sucesion Forestal Lista",
                                )
                                .font(font_display(12.5))
                                .color(INK_PLUM),
                            );
                            if ui.small_button("Ver").clicked() {
                                interaction.cam_glide_target = Some(mother_tree_pos());
                            }
                            if ui.small_button("Sucesion").clicked() {
                                actions.succession_requested = true;
                            }
                        });
                    },
                );
            });
    }

    // 6. ABAJO-CENTRO: Bandeja de herbolario en nogal tallado (6 herramientas)
    draw_tool_dock(ctx, icons, balance, network, interaction);

    // 7. Aviso en pergamino encima de la bandeja + nota discreta abajo-izquierda
    if toast.timer > 0.0 {
        egui::Area::new(egui::Id::new("hud_toast_pill"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -112.0))
            .interactable(false)
            .show(ctx, |ui| {
                show_textured_panel(
                    ui,
                    icons.parchment_bubble,
                    egui::Margin::symmetric(15, 7),
                    |ui| {
                        let col = if toast.is_error { INK_RUST } else { INK_DARK };
                        ui.label(
                            egui::RichText::new(&toast.message)
                                .font(font_display(12.0))
                                .color(col),
                        );
                    },
                );
            });
    }

    egui::Area::new(egui::Id::new("hud_bottom_hint"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0, -14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(28, 21, 15, 195))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(128, 98, 62, 130),
                ))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Arrastrar: Hifa · Clic en Botanico/Topo: Trueque · Podar: Clic der. · F5: Guardar · Hifas: {}",
                            tel.active_edges
                        ))
                        .font(font_italic(10.5))
                        .color(MUTED_BARK_TEXT),
                    );
                });
        });

    if panel.show_genetics {
        draw_genetics_window(ctx, panel, genetics);
    }

    draw_world_tooltips(ctx, icons, interaction, network, soil, balance, genetics);

    if panel.open {
        draw_balance_debug_window(ctx, panel, balance, toast, network);
    }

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

fn show_textured_panel<R>(
    ui: &mut egui::Ui,
    tex: egui::TextureId,
    margin: egui::Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let shadow_slot = ui.painter().add(egui::Shape::Noop);
    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::NONE.inner_margin(margin).show(ui, add_contents);
    let rect = inner.response.rect.expand(4.0);
    let uv_full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().set(
        shadow_slot,
        egui::Shape::rect_filled(
            rect.translate(egui::vec2(2.0, 3.0)),
            10.0,
            egui::Color32::from_rgba_unmultiplied(10, 7, 4, 110),
        ),
    );
    ui.painter().set(
        bg_slot,
        egui::Shape::image(tex, rect, uv_full, egui::Color32::WHITE),
    );
    inner.inner
}

fn paint_season_dial(ui: &mut egui::Ui, season: &SeasonState) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let r = 17.5;

    let seasons = [
        (Season::Spring, egui::Color32::from_rgb(96, 152, 92)),
        (Season::Summer, egui::Color32::from_rgb(196, 152, 64)),
        (Season::Autumn, egui::Color32::from_rgb(172, 90, 52)),
        (Season::Winter, egui::Color32::from_rgb(108, 142, 168)),
    ];

    for (idx, (s, base_col)) in seasons.into_iter().enumerate() {
        let a0 = -std::f32::consts::FRAC_PI_2 + idx as f32 * std::f32::consts::FRAC_PI_2;
        let a1 = a0 + std::f32::consts::FRAC_PI_2;
        let col = if s == season.current {
            base_col
        } else {
            egui::Color32::from_rgba_unmultiplied(base_col.r() / 2, base_col.g() / 2, base_col.b() / 2, 215)
        };
        let steps = 8usize;
        let mut pts = Vec::with_capacity(steps + 2);
        pts.push(center);
        for k in 0..=steps {
            let a = a0 + (a1 - a0) * (k as f32 / steps as f32);
            pts.push(center + egui::vec2(a.cos() * r, a.sin() * r));
        }
        painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
    }

    // Divisiones en tinta sepia y aro de laton
    for idx in 0..4 {
        let a = -std::f32::consts::FRAC_PI_2 + idx as f32 * std::f32::consts::FRAC_PI_2;
        painter.line_segment(
            [center, center + egui::vec2(a.cos() * r, a.sin() * r)],
            egui::Stroke::new(1.2, INK_DARK),
        );
    }
    painter.circle_stroke(center, r, egui::Stroke::new(1.8, BRASS_GOLD));
    painter.circle_stroke(center, r + 1.2, egui::Stroke::new(1.0, INK_DARK));

    // Aguja viva indicando el momento exacto del año
    let s_idx = match season.current {
        Season::Spring => 0.0,
        Season::Summer => 1.0,
        Season::Autumn => 2.0,
        Season::Winter => 3.0,
    };
    let year_frac = ((s_idx + season.progress()) / 4.0).clamp(0.0, 1.0);
    let needle_a = -std::f32::consts::FRAC_PI_2 + year_frac * std::f32::consts::TAU;
    let tip = center + egui::vec2(needle_a.cos() * (r - 2.5), needle_a.sin() * (r - 2.5));
    painter.line_segment([center, tip], egui::Stroke::new(2.2, INK_DARK));
    painter.line_segment([center, tip], egui::Stroke::new(1.1, CREAM_TEXT));
    painter.circle_filled(center, 3.0, BRASS_GOLD);
    painter.circle_stroke(center, 3.0, egui::Stroke::new(0.8, INK_DARK));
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
            egui::Frame::NONE
                .fill(bark_bg())
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(9, 8))
                .stroke(egui::Stroke::new(1.3, brass_border()))
                .show(ui, |ui| {
                    ui.set_width(74.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Estratos")
                                .font(font_display(11.0))
                                .color(CREAM_TEXT),
                        );
                        ui.add_space(4.0);

                        let map_size = egui::vec2(68.0, 232.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(map_size, egui::Sense::click_and_drag());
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

                        // Bandas geologicas en paleta terrosa natural
                        painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(28, 36, 44));
                        let surf_y = y_to_map(532.0);
                        let clay_y = y_to_map(190.0);
                        let lime_y = y_to_map(-310.0);

                        painter.rect_filled(
                            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), surf_y)),
                            0.0,
                            egui::Color32::from_rgb(36, 52, 60),
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(rect.left(), surf_y),
                                egui::pos2(rect.right(), clay_y),
                            ),
                            0.0,
                            egui::Color32::from_rgb(66, 46, 33),
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(rect.left(), clay_y),
                                egui::pos2(rect.right(), lime_y),
                            ),
                            0.0,
                            egui::Color32::from_rgb(82, 50, 40),
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_max(egui::pos2(rect.left(), lime_y), rect.max),
                            0.0,
                            egui::Color32::from_rgb(46, 54, 68),
                        );

                        painter.line_segment(
                            [egui::pos2(rect.left(), surf_y), egui::pos2(rect.right(), surf_y)],
                            egui::Stroke::new(2.0, egui::Color32::from_rgb(96, 146, 82)),
                        );

                        for e in &network.edges {
                            if let (Some(Some(nu)), Some(Some(nv))) =
                                (network.nodes.get(e.u), network.nodes.get(e.v))
                            {
                                let p0 = egui::pos2(x_to_map(nu.pos.x), y_to_map(nu.pos.y));
                                let p1 = egui::pos2(x_to_map(nv.pos.x), y_to_map(nv.pos.y));
                                let col = if e.hibernated {
                                    egui::Color32::from_rgb(108, 102, 94)
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(228, 212, 174, 170)
                                };
                                painter.line_segment([p0, p1], egui::Stroke::new(1.1, col));
                            }
                        }

                        for dep in &soil.deposits {
                            let p = egui::pos2(x_to_map(dep.pos.x), y_to_map(dep.pos.y));
                            let a = (0.4 + 0.6 * dep.ratio()).clamp(0.4, 1.0);
                            let col = match dep.kind {
                                DepositKind::Water => egui::Color32::from_rgb(
                                    (108.0 * a) as u8,
                                    (164.0 * a) as u8,
                                    (206.0 * a) as u8,
                                ),
                                DepositKind::Nitrogen => egui::Color32::from_rgb(
                                    (128.0 * a) as u8,
                                    (176.0 * a) as u8,
                                    (112.0 * a) as u8,
                                ),
                                DepositKind::Minerals => egui::Color32::from_rgb(
                                    (178.0 * a) as u8,
                                    (122.0 * a) as u8,
                                    (190.0 * a) as u8,
                                ),
                            };
                            painter.circle_filled(p, 2.5, col);
                        }

                        for tree in &network.trees {
                            if let Some(Some(n)) = network.nodes.get(tree.node_idx) {
                                painter.circle_filled(
                                    egui::pos2(x_to_map(n.pos.x), y_to_map(n.pos.y)),
                                    2.8,
                                    MOSS_LIGHT,
                                );
                            }
                        }
                        if let Some(Some(root)) = network.nodes.get(network.root_idx) {
                            painter.circle_filled(
                                egui::pos2(x_to_map(root.pos.x), y_to_map(root.pos.y)),
                                3.3,
                                BRASS_GOLD,
                            );
                        }
                        if let Some(Some(mother)) = network.nodes.get(network.mother_tree_idx) {
                            let mp = egui::pos2(x_to_map(mother.pos.x), y_to_map(mother.pos.y));
                            painter.circle_filled(mp, 3.8, MINERAL_INK);
                            painter.circle_stroke(mp, 5.2, egui::Stroke::new(1.0, BRASS_GOLD));
                        }
                        if let Some(bp) = npcs.botanist_pos {
                            painter.circle_filled(
                                egui::pos2(x_to_map(bp.x), y_to_map(bp.y)),
                                2.5,
                                CREAM_TEXT,
                            );
                        }
                        if let Some(mp) = npcs.mole_pos {
                            painter.circle_filled(
                                egui::pos2(x_to_map(mp.x), y_to_map(mp.y)),
                                2.5,
                                BRASS_GOLD,
                            );
                        }

                        let top_m = y_to_map(cam_y + view_half_h).clamp(rect.top(), rect.bottom());
                        let bot_m = y_to_map(cam_y - view_half_h).clamp(rect.top(), rect.bottom());
                        let cam_rect = egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 1.5, top_m),
                            egui::pos2(rect.right() - 1.5, bot_m.max(top_m + 10.0)),
                        );
                        painter.rect_filled(
                            cam_rect,
                            2.0,
                            egui::Color32::from_rgba_unmultiplied(218, 178, 108, 22),
                        );
                        painter.rect_stroke(
                            cam_rect,
                            2.0,
                            egui::Stroke::new(1.3, BRASS_GOLD),
                            egui::StrokeKind::Inside,
                        );
                        painter.rect_stroke(
                            rect,
                            4.0,
                            egui::Stroke::new(1.1, brass_border()),
                            egui::StrokeKind::Outside,
                        );

                        if (resp.clicked() || resp.dragged())
                            && let Some(pos) = resp.interact_pointer_pos()
                        {
                            let ux = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                            let uy = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                            let target_x =
                                (-WORLD_W * 0.5 + ux * WORLD_W).clamp(-WORLD_W * 0.42, WORLD_W * 0.42);
                            let target_y =
                                (world_top - uy * WORLD_H).clamp(world_bot + 120.0, world_top - 120.0);
                            interaction.cam_glide_target = Some(Vec2::new(target_x, target_y));
                        }

                        ui.add_space(4.0);
                        let stratum_lbl = if cam_y > 460.0 {
                            "Claro"
                        } else if cam_y > 190.0 {
                            "Humus"
                        } else if cam_y > -310.0 {
                            "Arcilla"
                        } else {
                            "Caliza"
                        };
                        ui.label(
                            egui::RichText::new(stratum_lbl)
                                .font(font_italic(11.0))
                                .color(BRASS_GOLD),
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
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 68.0))
        .show(ctx, |ui| {
            show_textured_panel(
                ui,
                icons.parchment_page,
                egui::Margin::symmetric(18, 16),
                |ui| {
                    ui.set_width(226.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Diario del Bosque")
                                .font(font_display(13.5))
                                .color(INK_DARK),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("x")
                                            .font(font_display(11.0))
                                            .color(INK_DARK),
                                    )
                                    .fill(egui::Color32::from_rgba_unmultiplied(186, 162, 126, 150))
                                    .stroke(egui::Stroke::new(0.8, INK_MUTED))
                                    .corner_radius(4.0),
                                )
                                .clicked()
                            {
                                panel.show_milestones = false;
                            }
                        });
                    });

                    // Regla de tinta sepia bajo el encabezado
                    let (rule_r, _) =
                        ui.allocate_exact_size(egui::vec2(226.0, 4.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [rule_r.left_center(), rule_r.right_center()],
                        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(92, 66, 40, 145)),
                    );
                    ui.add_space(4.0);

                    let tree_coords = tree_positions();
                    for (t_idx, tree) in network.trees.iter().enumerate() {
                        let frac = tree.canopy_health.clamp(0.0, 1.0);
                        let col = if frac >= 0.55 {
                            INK_MOSS
                        } else if frac >= 0.20 {
                            INK_OCHRE
                        } else {
                            INK_RUST
                        };
                        let resp = ui
                            .vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&tree.name)
                                            .font(font_serif(11.5))
                                            .color(INK_DARK),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{:.0}% (+{:.1} C/s)",
                                                    frac * 100.0,
                                                    tree.last_c_output
                                                ))
                                                .font(font_italic(10.5))
                                                .color(col),
                                            );
                                        },
                                    );
                                });
                                paint_ink_progress(ui, frac, 224.0, 6.0, col, true);
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Clic para enfocar arbol");
                        if resp.clicked() && let Some(&pos) = tree_coords.get(t_idx) {
                            interaction.cam_glide_target = Some(pos);
                        }
                        ui.add_space(4.0);
                    }

                    let mother_frac = (network.mother_awakening / 100.0).clamp(0.0, 1.0);
                    let mother_resp = ui
                        .vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.image(egui::load::SizedTexture::new(
                                    icons.mother,
                                    egui::vec2(14.0, 14.0),
                                ));
                                ui.label(
                                    egui::RichText::new("Arbol Madre")
                                        .font(font_serif(11.5))
                                        .color(INK_DARK),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{:.0}%",
                                                network.mother_awakening
                                            ))
                                            .font(font_italic(10.5))
                                            .color(INK_PLUM),
                                        );
                                    },
                                );
                            });
                            paint_ink_progress(ui, mother_frac, 224.0, 6.0, INK_PLUM, true);
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Clic para enfocar Arbol Madre en Caliza");
                    if mother_resp.clicked() {
                        interaction.cam_glide_target = Some(mother_tree_pos());
                    }

                    ui.add_space(6.0);
                    let (div_r, _) =
                        ui.allocate_exact_size(egui::vec2(226.0, 5.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [div_r.left_center(), div_r.right_center()],
                        egui::Stroke::new(0.8, egui::Color32::from_rgba_unmultiplied(102, 74, 46, 120)),
                    );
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
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(11.0, 13.0),
                                    egui::Sense::hover(),
                                );
                                if done {
                                    ui.painter().circle_filled(r.center(), 4.2, INK_MOSS);
                                } else {
                                    ui.painter().circle_stroke(
                                        r.center(),
                                        4.0,
                                        egui::Stroke::new(1.2, INK_MUTED),
                                    );
                                }
                                let col = if done { INK_MOSS } else { INK_DARK };
                                ui.label(egui::RichText::new(title).font(font_serif(11.0)).color(col));
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if m_resp.clicked() {
                            interaction.cam_glide_target = Some(milestone_targets[m_idx]);
                        }
                    }

                    if network.mother_awakening >= 100.0 {
                        ui.add_space(7.0);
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
                            .fill(egui::Color32::from_rgba_unmultiplied(186, 160, 118, 120))
                            .corner_radius(6.0)
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .stroke(egui::Stroke::new(1.0, INK_OCHRE))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.image(egui::load::SizedTexture::new(
                                        icons.essence,
                                        egui::vec2(18.0, 18.0),
                                    ));
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Sucesion lista (+{ea} Esencia)"
                                        ))
                                        .font(font_display(11.5))
                                        .color(INK_DARK),
                                    );
                                });
                                if ui
                                    .add_sized(
                                        [208.0, 24.0],
                                        egui::Button::new("Ejecutar Sucesion Forestal")
                                            .corner_radius(5.0),
                                    )
                                    .clicked()
                                {
                                    actions.succession_requested = true;
                                }
                            });
                    }
                },
            );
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
            show_textured_panel(ui, icons.wood_tray, egui::Margin::symmetric(14, 10), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    for (tool, key_num, title, cost, tex, affordable, tip) in slots {
                        let active = interaction.tool == tool;
                        let slot_size = egui::vec2(74.0, 74.0);
                        let (rect, resp) = ui.allocate_exact_size(slot_size, egui::Sense::click());
                        let painter = ui.painter_at(rect);

                        let bg = if active {
                            egui::Color32::from_rgba_unmultiplied(64, 48, 30, 240)
                        } else if resp.hovered() {
                            egui::Color32::from_rgba_unmultiplied(46, 35, 24, 232)
                        } else {
                            bark_slot()
                        };
                        let border = if active {
                            egui::Stroke::new(1.7, BRASS_GOLD)
                        } else if resp.hovered() {
                            egui::Stroke::new(1.2, egui::Color32::from_rgb(172, 136, 86))
                        } else {
                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(92, 70, 46, 180))
                        };

                        painter.rect_filled(rect, 7.0, bg);
                        painter.rect_stroke(rect, 7.0, border, egui::StrokeKind::Inside);

                        let img_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + 24.0),
                            egui::vec2(34.0, 34.0),
                        );
                        let tint = if affordable {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgba_unmultiplied(168, 156, 140, 155)
                        };
                        painter.image(
                            tex,
                            img_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            tint,
                        );

                        painter.text(
                            egui::pos2(rect.left() + 6.0, rect.top() + 5.0),
                            egui::Align2::LEFT_TOP,
                            key_num,
                            font_display(10.0),
                            if active { BRASS_GOLD } else { MUTED_BARK_TEXT },
                        );

                        painter.text(
                            egui::pos2(rect.center().x, rect.bottom() - 21.0),
                            egui::Align2::CENTER_CENTER,
                            title,
                            font_serif(10.8),
                            CREAM_TEXT,
                        );

                        let cost_col = if !affordable {
                            RUST_LIGHT
                        } else if tool == BuildTool::Calcify {
                            MINERAL_INK
                        } else if tool == BuildTool::Union {
                            MUTED_BARK_TEXT
                        } else {
                            MOSS_LIGHT
                        };
                        painter.text(
                            egui::pos2(rect.center().x, rect.bottom() - 8.5),
                            egui::Align2::CENTER_CENTER,
                            cost,
                            font_italic(10.0),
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
                egui::RichText::new(
                    "Combina 3 loci independientes; cada adaptacion conlleva un coste metabolico real.",
                )
                .font(font_italic(11.5))
                .color(MUTED_BARK_TEXT),
            );
            ui.add_space(6.0);

            draw_locus_cards(
                ui,
                "Locus 1 — Enzima de Captacion",
                &mut genetics.locus1,
                [
                    (Locus1::Estandar, "Equilibrada", "Sin penalizaciones"),
                    (
                        Locus1::Litofaga,
                        "Perfora roca dura · +30% M",
                        "-15% extraccion W · 2.2x N en roca",
                    ),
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
                    (
                        Locus2::Rizomorfo,
                        "+45% diam. max · +30% c_q",
                        "+25% mantenimiento Kleiber",
                    ),
                    (
                        Locus2::Austero,
                        "-35% mantenimiento Kleiber",
                        "-20% capacidad maxima c_q",
                    ),
                ],
            );
            ui.add_space(6.0);

            draw_locus_cards(
                ui,
                "Locus 3 — Simbiosis y Defensa",
                &mut genetics.locus3,
                [
                    (
                        Locus3::Mutualista,
                        "+25% C_max · +40% hojarasca",
                        "-20% bombeo extractor",
                    ),
                    (
                        Locus3::Esclerotica,
                        "+65% almacen Esclerocio",
                        "-15% refuerzo Physarum",
                    ),
                    (
                        Locus3::Depredadora,
                        "+50% radio y +50% N Carnivoro",
                        "-15% C_max arboreo",
                    ),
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
    ui.label(
        egui::RichText::new(heading)
            .font(font_display(12.5))
            .color(BRASS_GOLD),
    );
    ui.add_space(3.0);
    ui.columns(3, |cols| {
        for (idx, (val, pro, con)) in options.into_iter().enumerate() {
            let active = *selected == val;
            let frame = egui::Frame::NONE
                .fill(if active {
                    egui::Color32::from_rgba_unmultiplied(64, 48, 30, 236)
                } else {
                    bark_slot()
                })
                .corner_radius(7.0)
                .inner_margin(egui::Margin::symmetric(9, 7))
                .stroke(egui::Stroke::new(
                    if active { 1.5 } else { 1.0 },
                    if active { BRASS_GOLD } else { brass_border() },
                ));

            let resp = frame
                .show(&mut cols[idx], |ui| {
                    ui.set_min_height(62.0);
                    ui.label(
                        egui::RichText::new(val.short_title())
                            .font(font_display(12.0))
                            .color(if active { BRASS_GOLD } else { CREAM_TEXT }),
                    );
                    ui.label(
                        egui::RichText::new(pro)
                            .font(font_serif(10.5))
                            .color(MOSS_LIGHT),
                    );
                    ui.label(
                        egui::RichText::new(con)
                            .font(font_italic(10.0))
                            .color(RUST_LIGHT),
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
    egui::Area::new(egui::Id::new("pause_backdrop"))
        .fixed_pos(egui::Pos2::ZERO)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let screen = ctx.viewport_rect();
            ui.allocate_rect(screen, egui::Sense::click());
            ui.painter().rect_filled(
                screen,
                0.0,
                egui::Color32::from_rgba_unmultiplied(12, 9, 6, 175),
            );
        });

    egui::Window::new("MYCELARIUM")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(305.0)
        .frame(
            egui::Frame::NONE
                .fill(bark_bg())
                .corner_radius(11.0)
                .inner_margin(egui::Margin::symmetric(20, 18))
                .stroke(egui::Stroke::new(1.5, brass_border())),
        )
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.image(egui::load::SizedTexture::new(
                    icons.root,
                    egui::vec2(48.0, 48.0),
                ));
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("MYCELARIUM")
                        .font(font_display(19.0))
                        .color(CREAM_TEXT),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Semilla #{} · Generacion {} · Pausa",
                        soil.seed, prestige.generation
                    ))
                    .font(font_italic(11.5))
                    .color(BRASS_GOLD),
                );
            });
            ui.add_space(10.0);

            ui.vertical_centered_justified(|ui| {
                if ui
                    .add_sized([260.0, 30.0], egui::Button::new("Continuar").corner_radius(6.0))
                    .clicked()
                {
                    pause_menu.open = false;
                }
                ui.add_space(4.0);
                if ui
                    .add_sized(
                        [260.0, 28.0],
                        egui::Button::new(format!("Guardar Partida ({DEFAULT_SAVE_PATH})"))
                            .corner_radius(6.0),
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
                            .corner_radius(6.0),
                    )
                    .clicked()
                {
                    actions.load_requested = true;
                    pause_menu.open = false;
                }
                if ui
                    .add_sized(
                        [260.0, 28.0],
                        egui::Button::new("Nueva Partida").corner_radius(6.0),
                    )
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
                .checkbox(
                    &mut muted,
                    format!("Silenciar Audio [M] ({})", audio.backend_name),
                )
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
                if ui.button("Genetica [G]").clicked() {
                    panel.show_genetics = !panel.show_genetics;
                }
                if ui.button("Balance Avanzado [F12]").clicked() {
                    panel.open = !panel.open;
                    pause_menu.open = false;
                }
            });
        });
}

fn draw_world_tooltips(
    ctx: &egui::Context,
    icons: &UiSpriteIcons,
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
                    show_textured_panel(
                        ui,
                        icons.parchment_bubble,
                        egui::Margin::symmetric(13, 10),
                        |ui| {
                            let target_label = if let Some(dst) = drag.snap_node {
                                match network
                                    .nodes
                                    .get(dst)
                                    .and_then(|s| s.as_ref())
                                    .map(|n| n.kind)
                                {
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

                            ui.label(
                                egui::RichText::new(target_label)
                                    .font(font_display(12.0))
                                    .color(INK_DARK),
                            );
                            let len_m =
                                drag.path_check.length_px / balance.world.pixels_per_meter.max(1.0);
                            let cost_col = if drag.can_afford { INK_MOSS } else { INK_RUST };
                            ui.label(
                                egui::RichText::new(format!(
                                    "Costo: {:.1} N  ({:.1} m)",
                                    drag.cost_n, len_m
                                ))
                                .font(font_serif(11.0))
                                .color(cost_col),
                            );

                            if drag.already_connected {
                                ui.label(
                                    egui::RichText::new("Ya existe conexion directa")
                                        .font(font_italic(10.5))
                                        .color(INK_OCHRE),
                                );
                            } else if let Some(reason) = drag.path_check.block_reason {
                                ui.label(
                                    egui::RichText::new(block_reason_label(reason))
                                        .font(font_italic(10.5))
                                        .color(INK_RUST),
                                );
                            } else if !drag.can_afford {
                                ui.label(
                                    egui::RichText::new("Nitrogeno insuficiente")
                                        .font(font_italic(10.5))
                                        .color(INK_RUST),
                                );
                            }
                        },
                    );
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
                show_textured_panel(
                    ui,
                    icons.parchment_bubble,
                    egui::Margin::symmetric(14, 11),
                    |ui| {
                        ui.set_max_width(232.0);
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
                        ui.label(
                            egui::RichText::new(title)
                                .font(font_display(12.5))
                                .color(INK_DARK),
                        );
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
                            egui::Color32::from_rgb(56, 108, 142),
                        );
                        micro_stock_bar(
                            ui,
                            "N",
                            node.stock.n,
                            balance.extraction.node_capacity_n * cap_mult,
                            INK_MOSS,
                        );
                        micro_stock_bar(
                            ui,
                            "C",
                            node.stock.c,
                            balance.extraction.node_capacity_c * cap_mult,
                            INK_OCHRE,
                        );
                        if node.stock.m > 0.05 || matches!(node.kind, NodeKind::ArbolMadre) {
                            micro_stock_bar(
                                ui,
                                "M",
                                node.stock.m,
                                balance.extraction.node_capacity_m * cap_mult,
                                INK_PLUM,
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
                                    .font(font_italic(10.5))
                                    .color(INK_MOSS),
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
                                let col = if eff_pct >= 80 { INK_OCHRE } else { INK_RUST };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Energia C: {}% (-{:.2} C/s){suffix}",
                                        eff_pct, c_rate
                                    ))
                                    .font(font_serif(10.5))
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
                                    .font(font_serif(10.5))
                                    .color(egui::Color32::from_rgb(56, 108, 142)),
                                );
                            }
                            NodeKind::Esclerocio => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Almacen {:.1}x · Volumen {:.0}",
                                        cap_mult, node.volume
                                    ))
                                    .font(font_serif(10.5))
                                    .color(INK_OCHRE),
                                );
                            }
                            NodeKind::Valvula => {
                                ui.label(
                                    egui::RichText::new(if node.valve_closed {
                                        "CERRADA (clic izq. para abrir)"
                                    } else {
                                        "ABIERTA (cierre auto ante plaga)"
                                    })
                                    .font(font_serif(10.5))
                                    .color(if node.valve_closed { INK_RUST } else { INK_PLUM }),
                                );
                            }
                            NodeKind::Carnivoro => {
                                let r = balance.organs.carnivoro_radius_px
                                    * genetics.carnivoro_radius_mult();
                                let rew = balance.organs.carnivoro_reward_n
                                    * genetics.carnivoro_yield_mult();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Radio {:.0} px · +{:.0} N por plaga",
                                        r, rew
                                    ))
                                    .font(font_serif(10.5))
                                    .color(INK_MOSS),
                                );
                            }
                            NodeKind::ArbolMadre => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Despertar: {:.1}% (requiere W + N + M)",
                                        network.mother_awakening
                                    ))
                                    .font(font_serif(10.5))
                                    .color(INK_PLUM),
                                );
                            }
                            NodeKind::Arbol { tree_idx } => {
                                if let Some(tr) = network.trees.get(tree_idx) {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Trueque: +{:.1} C/s · Hojarasca: +{:.2} N/s",
                                            tr.last_c_output, tr.last_litter_n_rate
                                        ))
                                        .font(font_serif(10.5))
                                        .color(INK_MOSS),
                                    );
                                }
                            }
                            NodeKind::Union => {
                                if !matches!(interaction.tool, BuildTool::Union | BuildTool::Calcify)
                                {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Clic izq. para evolucionar a {}",
                                            interaction.tool.label()
                                        ))
                                        .font(font_italic(10.5))
                                        .color(INK_MOSS),
                                    );
                                }
                            }
                        }

                        let soil_info = soil
                            .cell_at(node.pos)
                            .map(|c| {
                                format!(
                                    "{} · pH {:.1} · Prof. {:.1} m",
                                    c.stratum.label(),
                                    c.ph,
                                    node.depth
                                )
                            })
                            .unwrap_or_else(|| format!("Profundidad: {:.1} m", node.depth));
                        ui.label(
                            egui::RichText::new(soil_info)
                                .font(font_italic(10.0))
                                .color(INK_MUTED),
                        );
                    },
                );
            });
    } else if let Some(edge_idx) = interaction.hovered_edge
        && let Some(edge) = network.edges.get(edge_idx)
        && let Some(pointer) = ctx.pointer_latest_pos()
    {
        egui::Area::new(egui::Id::new("edge_inspect_tooltip"))
            .fixed_pos(pointer + egui::vec2(18.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                show_textured_panel(
                    ui,
                    icons.parchment_bubble,
                    egui::Margin::symmetric(14, 11),
                    |ui| {
                        ui.set_max_width(235.0);
                        let (title, title_col) = if edge.is_calcified {
                            ("Hifa Calcificada", INK_PLUM)
                        } else if edge.hibernated {
                            ("Hifa Hibernada", INK_MUTED)
                        } else {
                            ("Hifa Activa", INK_MOSS)
                        };
                        ui.label(
                            egui::RichText::new(title)
                                .font(font_display(12.5))
                                .color(title_col),
                        );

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
                            .font(font_serif(11.0))
                            .color(INK_DARK),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Flujo {:.1} ({dom_lbl}) · -{:.2} C/s",
                                edge.flow.abs(),
                                upkeep
                            ))
                            .font(font_serif(11.0))
                            .color(INK_OCHRE),
                        );

                        if !edge.is_calcified && edge.leak_accum > 0.05 {
                            let leak_frac =
                                (edge.leak_accum / balance.pests.leak_threshold.max(0.1))
                                    .clamp(0.0, 1.0);
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Riesgo de fuga: {:.0}%",
                                    leak_frac * 100.0
                                ))
                                .font(font_serif(10.5))
                                .color(INK_RUST),
                            );
                            paint_ink_progress(ui, leak_frac, 180.0, 5.0, INK_RUST, true);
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
                                .font(font_italic(10.0))
                                .color(INK_MUTED),
                        );
                    },
                );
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
                if ui.button("Recargar TOML").clicked() {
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
                .color(BRASS_GOLD),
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

fn resource_plaque_item(
    ui: &mut egui::Ui,
    tex: egui::TextureId,
    amount: f32,
    rate: f32,
    color: egui::Color32,
) {
    let sign = if rate >= 0.0 { "+" } else { "" };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.image(egui::load::SizedTexture::new(tex, egui::vec2(22.0, 22.0)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                egui::RichText::new(format!("{amount:.1}"))
                    .font(font_display(14.5))
                    .color(color),
            );
            let rate_col = if rate >= -0.05 { MOSS_LIGHT } else { RUST_LIGHT };
            ui.label(
                egui::RichText::new(format!("{sign}{rate:.1}/s"))
                    .font(font_italic(10.0))
                    .color(rate_col),
            );
        });
    });
}

fn paint_ink_progress(
    ui: &mut egui::Ui,
    frac: f32,
    width: f32,
    height: f32,
    fill: egui::Color32,
    on_parchment: bool,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let trough = if on_parchment {
        egui::Color32::from_rgba_unmultiplied(186, 166, 134, 175)
    } else {
        egui::Color32::from_rgb(26, 19, 14)
    };
    let border = if on_parchment { INK_MUTED } else { brass_border() };

    painter.rect_filled(rect, 2.5, trough);
    let w = (rect.width() * frac.clamp(0.0, 1.0)).max(if frac > 0.02 { 3.0 } else { 0.0 });
    if w > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        painter.rect_filled(fill_rect, 2.5, fill);
    }
    for tick in [0.25_f32, 0.5, 0.75] {
        let tx = rect.left() + rect.width() * tick;
        painter.line_segment(
            [egui::pos2(tx, rect.top() + 0.5), egui::pos2(tx, rect.bottom() - 0.5)],
            egui::Stroke::new(0.8, egui::Color32::from_rgba_unmultiplied(50, 35, 22, 110)),
        );
    }
    painter.rect_stroke(rect, 2.5, egui::Stroke::new(0.9, border), egui::StrokeKind::Inside);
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
                .font(font_display(10.5))
                .color(color),
        );
        paint_ink_progress(ui, frac, 108.0, 5.0, color, true);
        ui.label(
            egui::RichText::new(format!("{amount:.1}"))
                .font(font_serif(10.5))
                .color(INK_DARK),
        );
    });
}

fn season_warm_color(s: Season) -> egui::Color32 {
    match s {
        Season::Spring => MOSS_LIGHT,
        Season::Summer => BRASS_GOLD,
        Season::Autumn => egui::Color32::from_rgb(226, 146, 86),
        Season::Winter => WATER_INK,
    }
}

fn draw_glucose_chart(ui: &mut egui::Ui, network: &MycelialNetwork) {
    let desired = egui::vec2(ui.available_width().max(260.0), 110.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 4.0, bark_slot());
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, brass_border()),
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
            egui::Stroke::new(0.5, egui::Color32::from_rgb(56, 42, 30)),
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
        egui::Stroke::new(1.2, MOSS_LIGHT),
    ));
    painter.add(egui::Shape::line(
        upkeep_pts,
        egui::Stroke::new(1.2, RUST_LIGHT),
    ));
    painter.add(egui::Shape::line(c_pts, egui::Stroke::new(2.0, BRASS_GOLD)));

    painter.text(
        egui::pos2(inner.left() + 2.0, inner.top()),
        egui::Align2::LEFT_TOP,
        format!("C max {:.0} (laton) · Prod/Upkeep max {:.1}/s", max_c, max_rate),
        font_italic(10.5),
        MUTED_BARK_TEXT,
    );
}

fn install_botanical_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded_serif = false;

    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf") {
        fonts
            .font_data
            .insert("serif".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.insert(0, "serif".to_owned());
        }
        loaded_serif = true;
    } else if let Ok(bytes) =
        std::fs::read("/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf")
    {
        fonts
            .font_data
            .insert("serif".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.insert(0, "serif".to_owned());
        }
        loaded_serif = true;
    }

    if let Ok(bytes) =
        std::fs::read("/usr/share/fonts/truetype/noto/NotoSerifDisplay-Bold.ttf")
    {
        fonts.font_data.insert(
            "serif_display".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts.families.insert(
            egui::FontFamily::Name("display".into()),
            vec!["serif_display".to_owned(), "serif".to_owned()],
        );
    } else if loaded_serif {
        fonts.families.insert(
            egui::FontFamily::Name("display".into()),
            vec!["serif".to_owned()],
        );
    }

    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/noto/NotoSerif-Italic.ttf") {
        fonts.font_data.insert(
            "serif_italic".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts.families.insert(
            egui::FontFamily::Name("italic".into()),
            vec!["serif_italic".to_owned(), "serif".to_owned()],
        );
    } else if loaded_serif {
        fonts.families.insert(
            egui::FontFamily::Name("italic".into()),
            vec!["serif".to_owned()],
        );
    }

    ctx.set_fonts(fonts);
}

fn configure_botanical_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = bark_bg();
    visuals.panel_fill = bark_bg();
    visuals.window_stroke = egui::Stroke::new(1.2, brass_border());
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(48, 36, 26);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(106, 82, 54));
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, CREAM_TEXT);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(66, 50, 36);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.1, BRASS_GOLD);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, CREAM_TEXT);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(82, 62, 42);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.2, BRASS_GOLD);
    visuals.selection.bg_fill = egui::Color32::from_rgb(74, 56, 32);
    visuals.selection.stroke = egui::Stroke::new(1.2, BRASS_GOLD);
    ctx.set_visuals(visuals);
}
