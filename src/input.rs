use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::EguiContexts;

use crate::audio::{AudioEngine, SfxKind};
use crate::balance::{Balance, BalanceToast};
use crate::genetics::GeneticsState;
use crate::network::{MycelialNetwork, NodeKind, Stock};
use crate::soil::{
    PathBlockReason, PathCheck, SoilGrid, WORLD_H, WORLD_W, eval_cubic_bezier,
    organic_bezier_points, root_start_pos,
};
use crate::vfx::{FloatingTextQueue, ParticleQueue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuildTool {
    #[default]
    Union,
    Esclerocio,
    CorazonOsmotico,
    Calcify,
    Valvula,
    Carnivoro,
}

impl BuildTool {
    pub fn extra_cost_n(self, balance: &Balance) -> f32 {
        match self {
            BuildTool::Esclerocio => balance.organs.esclerocio_extra_n,
            BuildTool::CorazonOsmotico => balance.organs.osmotico_extra_n,
            BuildTool::Valvula => balance.organs.valvula_extra_n,
            BuildTool::Carnivoro => balance.organs.carnivoro_extra_n,
            BuildTool::Union | BuildTool::Calcify => 0.0,
        }
    }

    pub fn target_node_kind(self) -> Option<NodeKind> {
        match self {
            BuildTool::Union => Some(NodeKind::Union),
            BuildTool::Esclerocio => Some(NodeKind::Esclerocio),
            BuildTool::CorazonOsmotico => Some(NodeKind::CorazonOsmotico),
            BuildTool::Valvula => Some(NodeKind::Valvula),
            BuildTool::Carnivoro => Some(NodeKind::Carnivoro),
            BuildTool::Calcify => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BuildTool::Union => "Union",
            BuildTool::Esclerocio => "Bulbo Esclerocio",
            BuildTool::CorazonOsmotico => "Corazon Osmotico",
            BuildTool::Calcify => "Calcificar Hifa",
            BuildTool::Valvula => "Valvula Septal",
            BuildTool::Carnivoro => "Hongo Carnivoro",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveDrag {
    pub source_node: usize,
    pub target_world: Vec2,
    pub snap_node: Option<usize>,
    pub snap_deposit: Option<usize>,
    pub preview_pts: [Vec2; 4],
    pub path_check: PathCheck,
    pub cost_n: f32,
    pub can_afford: bool,
    pub already_connected: bool,
}

#[derive(Resource)]
pub struct InteractionState {
    pub drag: Option<ActiveDrag>,
    pub hovered_node: Option<usize>,
    pub hovered_edge: Option<usize>,
    pub pan_world_anchor: Option<Vec2>,
    pub cam_glide_target: Option<Vec2>,
    pub zoom_target: f32,
    pub tool: BuildTool,
    pub speed_multiplier: f32,
    pub paused: bool,
}

impl Default for InteractionState {
    fn default() -> Self {
        Self {
            drag: None,
            hovered_node: None,
            hovered_edge: None,
            pan_world_anchor: None,
            cam_glide_target: None,
            zoom_target: 1.05,
            tool: BuildTool::Union,
            speed_multiplier: 1.0,
            paused: false,
        }
    }
}

pub fn camera_controls_system(
    time: Res<Time<Real>>,
    mut vtime: ResMut<Time<Virtual>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut wheel_events: MessageReader<MouseWheel>,
    mut contexts: EguiContexts,
    window_q: Query<&Window, With<PrimaryWindow>>,
    mut cam_q: Query<(&Camera, &GlobalTransform, &mut Transform, &mut Projection), With<Camera2d>>,
    mut state: ResMut<InteractionState>,
    mut pause_menu: ResMut<crate::ui::PauseMenuState>,
    mut debug_panel: ResMut<crate::ui::DebugPanelState>,
) {
    let ui_wants_pointer = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui())
        .unwrap_or(false);
    let ui_wants_keyboard = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_keyboard_input())
        .unwrap_or(false);

    if keys.just_pressed(KeyCode::Escape) {
        pause_menu.open = !pause_menu.open;
    }

    if !ui_wants_keyboard && !pause_menu.open {
        if keys.just_pressed(KeyCode::Digit1) {
            state.tool = BuildTool::Union;
        } else if keys.just_pressed(KeyCode::Digit2) {
            state.tool = BuildTool::Esclerocio;
        } else if keys.just_pressed(KeyCode::Digit3) {
            state.tool = BuildTool::CorazonOsmotico;
        } else if keys.just_pressed(KeyCode::Digit4) {
            state.tool = BuildTool::Calcify;
        } else if keys.just_pressed(KeyCode::Digit5) {
            state.tool = BuildTool::Valvula;
        } else if keys.just_pressed(KeyCode::Digit6) {
            state.tool = BuildTool::Carnivoro;
        } else if keys.just_pressed(KeyCode::KeyG) {
            debug_panel.show_genetics = !debug_panel.show_genetics;
        }

        if keys.just_pressed(KeyCode::Space) {
            state.paused = !state.paused;
        }
    }

    if state.paused || pause_menu.open {
        vtime.pause();
    } else {
        vtime.unpause();
        vtime.set_relative_speed(state.speed_multiplier);
    }

    let Ok((camera, cam_gtf, mut cam_tf, mut projection)) = cam_q.single_mut() else {
        return;
    };

    if !ui_wants_pointer {
        for ev in wheel_events.read() {
            let delta = match ev.unit {
                MouseScrollUnit::Line => ev.y,
                MouseScrollUnit::Pixel => ev.y / 60.0,
            };
            if delta.abs() > 1e-4 {
                state.zoom_target = (state.zoom_target * (1.0 - delta * 0.12)).clamp(0.40, 2.30);
            }
        }
    } else {
        wheel_events.clear();
    }

    let current_scale = if let Projection::Orthographic(ref mut ortho) = *projection {
        let smooth = (time.delta_secs() * 12.0).clamp(0.0, 1.0);
        ortho.scale += (state.zoom_target - ortho.scale) * smooth;
        ortho.scale
    } else {
        1.0
    };

    if !ui_wants_keyboard {
        let mut dir = Vec2::ZERO;
        if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
            dir.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
            dir.y -= 1.0;
        }
        if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
            dir.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
            dir.x += 1.0;
        }
        if dir != Vec2::ZERO {
            let boost = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
                2.0
            } else {
                1.0
            };
            let speed = 560.0 * current_scale * boost;
            let step = dir.normalize() * speed * time.delta_secs();
            cam_tf.translation.x += step.x;
            cam_tf.translation.y += step.y;
            state.cam_glide_target = None;
        }
        if keys.just_pressed(KeyCode::Home) || keys.just_pressed(KeyCode::KeyC) {
            let r = root_start_pos();
            state.cam_glide_target = Some(Vec2::new(r.x + 40.0, r.y + 65.0));
            state.zoom_target = 1.05;
        }
    }

    let cursor_world = window_q
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .and_then(|pos| camera.viewport_to_world_2d(cam_gtf, pos).ok());

    if mouse_buttons.just_pressed(MouseButton::Middle) && !ui_wants_pointer {
        state.pan_world_anchor = cursor_world;
        state.cam_glide_target = None;
    }
    if mouse_buttons.pressed(MouseButton::Middle) {
        if let (Some(anchor), Some(now)) = (state.pan_world_anchor, cursor_world) {
            let delta = anchor - now;
            cam_tf.translation.x += delta.x;
            cam_tf.translation.y += delta.y;
        }
    } else {
        state.pan_world_anchor = None;
    }

    if let Some(target) = state.cam_glide_target {
        let cur = Vec2::new(cam_tf.translation.x, cam_tf.translation.y);
        let lerp_t = (time.delta_secs() * 8.5).clamp(0.0, 1.0);
        let next = cur.lerp(target, lerp_t);
        cam_tf.translation.x = next.x;
        cam_tf.translation.y = next.y;
        if next.distance(target) < 4.0 {
            cam_tf.translation.x = target.x;
            cam_tf.translation.y = target.y;
            state.cam_glide_target = None;
        }
    }

    cam_tf.translation.x = cam_tf.translation.x.clamp(-WORLD_W * 0.48, WORLD_W * 0.48);
    cam_tf.translation.y = cam_tf.translation.y.clamp(-WORLD_H * 0.46, WORLD_H * 0.44);
}

pub fn network_input_system(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut contexts: EguiContexts,
    window_q: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform, &Projection), With<Camera2d>>,
    balance: Res<Balance>,
    soil: Res<SoilGrid>,
    genetics: Res<GeneticsState>,
    mut network: ResMut<MycelialNetwork>,
    mut state: ResMut<InteractionState>,
    mut toast: ResMut<BalanceToast>,
    audio: Res<AudioEngine>,
    mut particles: ResMut<ParticleQueue>,
    mut float_texts: ResMut<FloatingTextQueue>,
    pause_menu: Res<crate::ui::PauseMenuState>,
) {
    if pause_menu.open {
        state.drag = None;
        return;
    }

    let ui_wants_pointer = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui())
        .unwrap_or(false);

    let Ok((camera, cam_gtf, projection)) = cam_q.single() else {
        return;
    };
    let zoom = match projection {
        Projection::Orthographic(o) => o.scale,
        _ => 1.0,
    };

    let Some(cursor_world) = window_q
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .and_then(|pos| camera.viewport_to_world_2d(cam_gtf, pos).ok())
    else {
        return;
    };

    let node_pick_r = (26.0 * zoom.clamp(0.75, 1.8)).clamp(20.0, 44.0);
    let edge_pick_r = (16.0 * zoom.clamp(0.75, 1.8)).clamp(12.0, 28.0);

    state.hovered_node = if ui_wants_pointer || state.tool == BuildTool::Calcify {
        None
    } else {
        network.find_nearest_node(cursor_world, node_pick_r)
    };
    state.hovered_edge = if ui_wants_pointer || state.drag.is_some() || state.hovered_node.is_some() {
        None
    } else {
        network.find_nearest_edge(cursor_world, edge_pick_r)
    };

    // Herramienta [4] Calcificar: clic izquierdo sobre cualquier arista para blindarla con M
    if state.tool == BuildTool::Calcify {
        if mouse_buttons.just_pressed(MouseButton::Left) && !ui_wants_pointer {
            if let Some(edge_idx) = state.hovered_edge {
                let mid = network
                    .edges
                    .get(edge_idx)
                    .map(|e| eval_cubic_bezier(e.control_points_bezier, 0.5))
                    .unwrap_or(cursor_world);
                match network.calcify_edge(edge_idx, balance.organs.calcify_cost_m) {
                    Ok(()) => {
                        particles.spawn_burst(mid, LinearRgba::new(2.2, 0.7, 3.0, 1.0), 16, 85.0);
                        float_texts.push(mid, "Calcificada!", [212, 140, 255]);
                        audio.play_sfx(SfxKind::EvolveOrgan);
                        toast.push(
                            format!("Hifa calcificada (-{:.0} M)", balance.organs.calcify_cost_m),
                            false,
                        );
                    }
                    Err(msg) => toast.push(msg, true),
                }
            }
        }
        return;
    }

    // 1. Iniciar trazado con clic izquierdo desde cualquier nodo existente
    if mouse_buttons.just_pressed(MouseButton::Left) && !ui_wants_pointer {
        if let Some(src_idx) = state.hovered_node {
            if let Some(drag) = evaluate_drag(
                src_idx,
                cursor_world,
                state.tool,
                &network,
                &soil,
                &balance,
                &genetics,
            ) {
                state.drag = Some(drag);
            }
        }
    }

    // 2. Actualizar curva de previsualizacion mientras se arrastra
    if mouse_buttons.pressed(MouseButton::Left) {
        if let Some(src_idx) = state.drag.as_ref().map(|d| d.source_node) {
            state.drag = evaluate_drag(
                src_idx,
                cursor_world,
                state.tool,
                &network,
                &soil,
                &balance,
                &genetics,
            );
        }
    }

    // 3. Soltar clic izquierdo: conmutar valvula, evolucionar nodo Union o crear nuevo nodo/arista
    if mouse_buttons.just_released(MouseButton::Left) {
        if let Some(drag) = state.drag.take() {
            let clicked_same_node = network
                .nodes
                .get(drag.source_node)
                .and_then(|s| s.as_ref())
                .map(|n| n.pos.distance(cursor_world) <= 22.0)
                .unwrap_or(false);

            if clicked_same_node {
                let is_valve = network
                    .nodes
                    .get(drag.source_node)
                    .and_then(|s| s.as_ref())
                    .map(|n| n.kind == NodeKind::Valvula)
                    .unwrap_or(false);
                if is_valve {
                    if let Some(closed) = network.toggle_valve(drag.source_node) {
                        audio.play_sfx(SfxKind::BuildHypha);
                        toast.push(
                            if closed {
                                "Valvula cerrada manualmente"
                            } else {
                                "Valvula abierta"
                            },
                            false,
                        );
                    }
                } else if let Some(target_kind) = state.tool.target_node_kind()
                    && target_kind != NodeKind::Union
                {
                    match network.upgrade_union_node(drag.source_node, target_kind, &balance) {
                        Ok(()) => {
                            if let Some(Some(n)) = network.nodes.get(drag.source_node) {
                                particles.spawn_burst(
                                    n.pos,
                                    LinearRgba::new(2.2, 1.8, 0.5, 1.0),
                                    16,
                                    95.0,
                                );
                                float_texts.push(
                                    n.pos + Vec2::Y * 14.0,
                                    format!("+{}", state.tool.label()),
                                    [245, 200, 95],
                                );
                            }
                            audio.play_sfx(SfxKind::EvolveOrgan);
                            toast.push(format!("Nodo evolucionado a {}", state.tool.label()), false);
                        }
                        Err(msg) => toast.push(msg, true),
                    }
                }
            } else if drag.path_check.valid && drag.can_afford && !drag.already_connected {
                if network.spend_nitrogen(drag.source_node, drag.cost_n) {
                    let ppm = balance.world.pixels_per_meter.max(1.0);
                    let length_m = (drag.path_check.length_px / ppm).max(0.2);

                    let target_idx = if let Some(existing) = drag.snap_node {
                        existing
                    } else if let Some(deposit_idx) = drag.snap_deposit {
                        network.add_node(
                            drag.target_world,
                            NodeKind::Extractor { deposit_idx },
                            Stock::default(),
                            12.0,
                            ppm,
                        )
                    } else {
                        let (kind, volume) = match state.tool {
                            BuildTool::Esclerocio => {
                                (NodeKind::Esclerocio, balance.organs.esclerocio_volume)
                            }
                            BuildTool::CorazonOsmotico => (NodeKind::CorazonOsmotico, 18.0),
                            BuildTool::Valvula => (NodeKind::Valvula, 10.0),
                            BuildTool::Carnivoro => (NodeKind::Carnivoro, 14.0),
                            BuildTool::Union | BuildTool::Calcify => (NodeKind::Union, 10.0),
                        };
                        network.add_node(drag.target_world, kind, Stock::default(), volume, ppm)
                    };

                    network.add_edge(
                        drag.source_node,
                        target_idx,
                        drag.preview_pts,
                        length_m,
                        balance.physarum.d_initial,
                        drag.cost_n,
                    );
                    particles.spawn_burst(
                        drag.target_world,
                        LinearRgba::new(0.65, 2.35, 1.95, 1.0),
                        12,
                        75.0,
                    );
                    audio.play_sfx(SfxKind::BuildHypha);
                }
            }
        }
    }

    // 4. Poda con clic derecho sobre cualquier arista (reembolso 80% de N)
    if mouse_buttons.just_pressed(MouseButton::Right) && !ui_wants_pointer {
        if state.drag.is_some() {
            state.drag = None;
        } else if let Some(edge_idx) = network.find_nearest_edge(cursor_world, edge_pick_r) {
            let mid = network
                .edges
                .get(edge_idx)
                .map(|e| eval_cubic_bezier(e.control_points_bezier, 0.5))
                .unwrap_or(cursor_world);
            if let Some(refund) = network.prune_edge(edge_idx, balance.economy.prune_refund_ratio) {
                particles.spawn_burst(mid, LinearRgba::new(2.2, 0.9, 0.4, 1.0), 10, 65.0);
                float_texts.push(mid, format!("+{refund:.1} N"), [105, 238, 205]);
                audio.play_sfx(SfxKind::Prune);
                toast.push(format!("Hifa podada (+{refund:.1} N, 80% reembolso)"), false);
            }
        }
    }
}

fn evaluate_drag(
    source_node: usize,
    cursor_world: Vec2,
    tool: BuildTool,
    network: &MycelialNetwork,
    soil: &SoilGrid,
    balance: &Balance,
    genetics: &GeneticsState,
) -> Option<ActiveDrag> {
    let src_pos = network.nodes.get(source_node)?.as_ref()?.pos;

    let snap_node = network
        .find_nearest_node(cursor_world, 30.0)
        .filter(|&idx| idx != source_node);

    let already_connected = snap_node
        .map(|dst| network.has_edge_between(source_node, dst))
        .unwrap_or(false);

    let snap_deposit = if snap_node.is_none() {
        soil.deposit_at(cursor_world)
    } else {
        None
    };

    let target_world = if let Some(dst) = snap_node {
        network.nodes[dst].as_ref()?.pos
    } else if let Some(dep_idx) = snap_deposit {
        soil.deposits[dep_idx].pos
    } else {
        cursor_world
    };

    let allow_surface_end = snap_node
        .and_then(|idx| network.nodes[idx].as_ref())
        .map(|n| matches!(n.kind, NodeKind::Arbol { .. }))
        .unwrap_or(false);

    let seed = (source_node as u32).wrapping_mul(997)
        ^ ((target_world.x as i32 as u32).wrapping_mul(31))
        ^ ((target_world.y as i32 as u32).wrapping_mul(131));
    let preview_pts = organic_bezier_points(src_pos, target_world, seed);

    let ppm = balance.world.pixels_per_meter.max(1.0);
    let path_check = soil.validate_bezier_with_rock(
        preview_pts,
        ppm,
        balance.economy.min_segment_px,
        balance.economy.max_segment_px,
        allow_surface_end,
        genetics.can_pierce_rock(),
    );

    let base_cost = (path_check.weighted_hardness_meters * balance.economy.build_cost_n_per_meter)
        .max(balance.economy.min_build_cost_n);
    let extra_cost = if snap_node.is_none() && snap_deposit.is_none() {
        tool.extra_cost_n(balance)
    } else {
        0.0
    };
    let cost_n = base_cost + extra_cost;
    let can_afford = network.total_nitrogen() + 1e-4 >= cost_n;

    Some(ActiveDrag {
        source_node,
        target_world,
        snap_node,
        snap_deposit,
        preview_pts,
        path_check,
        cost_n,
        can_afford,
        already_connected,
    })
}

pub fn draw_interaction_gizmos_system(
    mut gizmos: Gizmos,
    time: Res<Time<Real>>,
    state: Res<InteractionState>,
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
) {
    let pulse = (time.elapsed_secs() * 3.4).sin() * 1.5;

    // Arcos sutiles de pergamino en Arbol no conectado
    for tree in &network.trees {
        if network.degree(tree.node_idx) == 0
            && let Some(Some(node)) = network.nodes.get(tree.node_idx)
        {
            for k in 0..4 {
                let ang = time.elapsed_secs() * 0.4 + k as f32 * std::f32::consts::FRAC_PI_2;
                gizmos.arc_2d(
                    Isometry2d::new(node.pos, Rot2::radians(ang)),
                    0.70,
                    23.0 + pulse,
                    Color::srgba(0.76, 0.84, 0.58, 0.56),
                );
            }
        }
    }

    if let Some(node_idx) = state.hovered_node
        && let Some(Some(node)) = network.nodes.get(node_idx)
    {
        gizmos.circle_2d(
            Isometry2d::from_translation(node.pos),
            22.0 + pulse * 0.6,
            Color::srgba(0.92, 0.82, 0.56, 0.88),
        );
    }

    if let Some(edge_idx) = state.hovered_edge
        && let Some(edge) = network.edges.get(edge_idx)
    {
        let col = if state.tool == BuildTool::Calcify {
            Color::LinearRgba(LinearRgba::new(2.2, 0.85, 3.0, 0.95))
        } else {
            Color::LinearRgba(LinearRgba::new(2.4, 0.55, 0.35, 0.95))
        };
        draw_bezier_gizmo(&mut gizmos, edge.control_points_bezier, col);
    }

    if let Some(drag) = &state.drag {
        let valid = drag.path_check.valid && drag.can_afford && !drag.already_connected;
        let col = if valid {
            if drag.snap_deposit.is_some() || drag.snap_node.is_some() {
                Color::LinearRgba(LinearRgba::new(0.45, 2.8, 2.2, 0.95))
            } else {
                Color::LinearRgba(LinearRgba::new(1.3, 2.4, 1.6, 0.90))
            }
        } else {
            Color::LinearRgba(LinearRgba::new(2.6, 0.45, 0.35, 0.95))
        };

        draw_bezier_gizmo(&mut gizmos, drag.preview_pts, col);

        let ring_r = if let Some(dep_idx) = drag.snap_deposit {
            soil.deposits
                .get(dep_idx)
                .map(|d| d.radius + 4.0)
                .unwrap_or(20.0)
        } else {
            16.0
        };
        gizmos.circle_2d(Isometry2d::from_translation(drag.target_world), ring_r, col);
    }
}

fn draw_bezier_gizmo(gizmos: &mut Gizmos, pts: [Vec2; 4], color: Color) {
    const STEPS: usize = 24;
    let mut prev = pts[0];
    for i in 1..=STEPS {
        let p = eval_cubic_bezier(pts, i as f32 / STEPS as f32);
        gizmos.line_2d(prev, p, color);
        prev = p;
    }
}

pub fn block_reason_label(reason: PathBlockReason) -> &'static str {
    match reason {
        PathBlockReason::HardRock => "Bloqueado: roca dura (usa Cepa Litofaga [G])",
        PathBlockReason::AboveSurface => "Bloqueado: sobre la superficie",
        PathBlockReason::TooShort => "Segmento muy corto",
        PathBlockReason::TooLong => "Demasiado largo (crea un nodo Union intermedio)",
        PathBlockReason::OutOfBounds => "Fuera de los limites del mapa",
    }
}
