use bevy::{
    prelude::*,
    sprite::Anchor,
    window::PrimaryWindow,
};
use bevy_egui::EguiContexts;

use crate::audio::{AudioEngine, SfxKind};
use crate::balance::BalanceToast;
use crate::input::{BuildTool, InteractionState};
use crate::network::MycelialNetwork;
use crate::render::GameSprites;
use crate::seasons::{Season, SeasonState};
use crate::soil::{WORLD_W, hash_u32, surface_y_at};
use crate::vfx::{FloatingTextQueue, ParticleQueue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcKind {
    Botanist,
    Fox,
    Deer,
    Bird,
    MoleMerchant,
    Beetle,
    Worm,
}

impl NpcKind {
    pub fn display_name(self) -> &'static str {
        match self {
            NpcKind::Botanist => "Botanico Viajero",
            NpcKind::Fox => "Zorro del Bosque",
            NpcKind::Deer => "Ciervo del Claro",
            NpcKind::Bird => "Ave Cantora",
            NpcKind::MoleMerchant => "Topo Mercader",
            NpcKind::Beetle => "Escarabajo Minero",
            NpcKind::Worm => "Lombriz del Humus",
        }
    }

    pub fn is_interactive(self) -> bool {
        matches!(self, NpcKind::Botanist | NpcKind::MoleMerchant)
    }

    pub fn bubble_offset_y(self) -> f32 {
        match self {
            NpcKind::Botanist => 72.0,
            NpcKind::MoleMerchant => 34.0,
            _ => 36.0,
        }
    }
}

#[derive(Component)]
pub struct LivingNpc {
    pub id: u32,
    pub kind: NpcKind,
    pub dir: f32,
    pub speed: f32,
    pub base_y: f32,
    pub phase: f32,
    pub pause_timer: f32,
    pub dig_dust_timer: f32,
    pub speech: Option<String>,
    pub speech_timer: f32,
    pub gift_cooldown_season: Option<(u32, Season)>,
}

#[derive(Resource, Default)]
pub struct NpcWorldState {
    pub next_id: u32,
    pub global_speech_cooldown: f32,
    pub active_bubbles: Vec<(Vec2, String, String, f32)>,
    pub botanist_pos: Option<Vec2>,
    pub mole_pos: Option<Vec2>,
    pub total_interactions: u32,
}

pub fn setup_npcs_system(
    mut commands: Commands,
    sprites: Res<GameSprites>,
    mut state: ResMut<NpcWorldState>,
) {
    let mut spawn_npc = |kind: NpcKind,
                         x: f32,
                         y: f32,
                         dir: f32,
                         speed: f32,
                         img: Handle<Image>,
                         size: Vec2,
                         anchor: Anchor,
                         z: f32| {
        state.next_id += 1;
        let id = state.next_id;
        let phase = (hash_u32(id * 977 + 13) as f32 / u32::MAX as f32) * std::f32::consts::TAU;
        commands.spawn((
            LivingNpc {
                id,
                kind,
                dir,
                speed,
                base_y: y,
                phase,
                pause_timer: 0.0,
                dig_dust_timer: 0.25,
                speech: None,
                speech_timer: 0.0,
                gift_cooldown_season: None,
            },
            Sprite {
                image: img,
                color: Color::srgba(0.95, 0.94, 0.91, 0.98),
                flip_x: dir < 0.0,
                custom_size: Some(size),
                ..default()
            },
            anchor,
            Transform::from_xyz(x, y, z),
        ));
    };

    // Superficie: Botánico, Zorro, Ciervo y Aves
    spawn_npc(
        NpcKind::Botanist,
        -420.0,
        surface_y_at(-420.0) - 6.0,
        1.0,
        28.0,
        sprites.npc_botanist.clone(),
        Vec2::new(48.0, 58.0),
        Anchor::BOTTOM_CENTER,
        -1.35,
    );
    spawn_npc(
        NpcKind::Fox,
        180.0,
        surface_y_at(180.0) - 6.0,
        -1.0,
        44.0,
        sprites.npc_fox.clone(),
        Vec2::new(56.0, 32.0),
        Anchor::BOTTOM_CENTER,
        -1.45,
    );
    spawn_npc(
        NpcKind::Deer,
        740.0,
        surface_y_at(740.0) - 6.0,
        -1.0,
        22.0,
        sprites.npc_deer.clone(),
        Vec2::new(66.0, 80.0),
        Anchor::BOTTOM_CENTER,
        -1.50,
    );

    for (i, &(bx, by, spd, dir)) in [
        (-620.0_f32, 740.0, 56.0, 1.0),
        (260.0, 820.0, 64.0, -1.0),
        (-90.0, 695.0, 48.0, 1.0),
    ]
    .iter()
    .enumerate()
    {
        let _ = i;
        spawn_npc(
            NpcKind::Bird,
            bx,
            by,
            dir,
            spd,
            sprites.npc_bird.clone(),
            Vec2::new(28.0, 28.0),
            Anchor::CENTER,
            -0.9,
        );
    }

    // Subsuelo: Topo Mercader, Escarabajos mineros y Lombrices
    spawn_npc(
        NpcKind::MoleMerchant,
        -260.0,
        130.0,
        1.0,
        24.0,
        sprites.npc_mole_merchant.clone(),
        Vec2::new(48.0, 48.0),
        Anchor::CENTER,
        -1.4,
    );
    for (bx, by, dir) in [(-460.0_f32, -80.0, 1.0), (380.0, -340.0, -1.0)] {
        spawn_npc(
            NpcKind::Beetle,
            bx,
            by,
            dir,
            26.0,
            sprites.npc_beetle.clone(),
            Vec2::new(32.0, 20.0),
            Anchor::CENTER,
            -1.55,
        );
    }
    for (wx, wy, dir) in [
        (-140.0_f32, 370.0, 1.0),
        (280.0, 310.0, -1.0),
        (-520.0, 250.0, 1.0),
    ] {
        spawn_npc(
            NpcKind::Worm,
            wx,
            wy,
            dir,
            13.0,
            sprites.npc_worm.clone(),
            Vec2::new(36.0, 15.0),
            Anchor::CENTER,
            -1.65,
        );
    }
}

pub fn contextual_npc_line(
    kind: NpcKind,
    season: Season,
    willow_health: f32,
    nematodes: usize,
    mother_awakening: f32,
    seed: u32,
) -> &'static str {
    match kind {
        NpcKind::Botanist => {
            if nematodes > 0 {
                "Mis notas detectan nematodos abajo... protege las hifas!"
            } else if willow_health < 0.25 {
                "Ese Sauce Seco aun guarda vida en sus raices. Lleva Agua hasta el!"
            } else if mother_awakening >= 80.0 {
                "Las copas cantan distinto: el Arbol Madre esta casi despierto."
            } else if season == Season::Winter {
                "Heladas en el claro. El micelio que ahorro glucosa resistira bien."
            } else if season == Season::Autumn {
                "Cuanta hojarasca rica en nitrogeno cae hoy sobre el humus!"
            } else if seed % 2 == 0 {
                "Que hermoso brote muestra el Roble! Las micorrizas hacen maravillas."
            } else {
                "Cada lluvia de primavera recarga los frutos de agua en el humus."
            }
        }
        NpcKind::MoleMerchant => {
            if nematodes > 0 {
                "Esos gusanos me estropean las galerias! Pon un Hongo Carnivoro."
            } else if mother_awakening >= 80.0 {
                "Siento vibrar la Caliza entera... la Gran Raiz va a despertar!"
            } else if season == Season::Winter {
                "Aqui abajo no nieva, pero hasta las vetas descansan en invierno."
            } else if seed % 2 == 0 {
                "Traigo esporas, cuarzo y minerales de las grietas profundas!"
            } else {
                "Las geodas de Caliza rinden mucho mineral si aguantas la presion."
            }
        }
        _ => "",
    }
}

pub fn clamp_npc_x_and_turn(x: f32, dir: f32) -> (f32, f32) {
    let limit = WORLD_W * 0.46;
    if x > limit {
        (limit, -dir.abs().max(1.0))
    } else if x < -limit {
        (-limit, dir.abs().max(1.0))
    } else {
        (x, dir)
    }
}

pub fn update_npcs_system(
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    season: Res<SeasonState>,
    network: Res<MycelialNetwork>,
    mut state: ResMut<NpcWorldState>,
    mut particles: ResMut<ParticleQueue>,
    mut query: Query<(&mut LivingNpc, &mut Transform, &mut Sprite)>,
) {
    let dt = time.delta_secs();
    let real_dt = real_time.delta_secs();
    let t = real_time.elapsed_secs();

    state.global_speech_cooldown = (state.global_speech_cooldown - real_dt).max(0.0);
    state.active_bubbles.clear();
    state.botanist_pos = None;
    state.mole_pos = None;

    let willow_health = network.trees.get(1).map(|tr| tr.canopy_health).unwrap_or(0.05);
    let nematode_count = network.nematodes.len();
    let mother_aw = network.mother_awakening;

    for (mut npc, mut tf, mut sprite) in &mut query {
        if npc.speech_timer > 0.0 {
            npc.speech_timer = (npc.speech_timer - real_dt).max(0.0);
            if npc.speech_timer <= 0.0 {
                npc.speech = None;
            }
        }

        if npc.pause_timer > 0.0 {
            npc.pause_timer = (npc.pause_timer - dt).max(0.0);
        } else if dt > 0.0 {
            let next_x = tf.translation.x + npc.dir * npc.speed * dt;
            let (clamped_x, new_dir) = clamp_npc_x_and_turn(next_x, npc.dir);
            if new_dir != npc.dir && npc.kind.is_interactive() {
                npc.pause_timer = 1.6;
            }
            npc.dir = new_dir;
            tf.translation.x = clamped_x;

            match npc.kind {
                NpcKind::Botanist | NpcKind::Fox | NpcKind::Deer => {
                    let bob = (t * 4.2 + npc.phase).sin().abs() * 2.0;
                    tf.translation.y = surface_y_at(clamped_x) - 6.0 + bob;
                    tf.rotation = Quat::from_rotation_z((t * 3.8 + npc.phase).sin() * 0.03);
                    // Pausa ocasional frente a los arboles del bosque
                    if npc.kind == NpcKind::Botanist
                        && ((clamped_x + 250.0).abs() < 1.2 || (clamped_x - 330.0).abs() < 1.2)
                    {
                        npc.pause_timer = 2.4;
                    }
                }
                NpcKind::Bird => {
                    let base = surface_y_at(clamped_x) + (npc.base_y - 520.0).max(130.0);
                    tf.translation.y = base + (t * 1.9 + npc.phase).sin() * 24.0;
                    tf.rotation =
                        Quat::from_rotation_z((t * 1.9 + npc.phase).cos() * 0.12 * npc.dir);
                }
                NpcKind::MoleMerchant => {
                    tf.translation.y = npc.base_y + (t * 1.2 + npc.phase).sin() * 28.0;
                    tf.rotation = Quat::from_rotation_z((t * 3.0 + npc.phase).sin() * 0.04);
                    npc.dig_dust_timer -= dt;
                    if npc.dig_dust_timer <= 0.0 {
                        npc.dig_dust_timer = 0.55;
                        particles.spawn_burst(
                            tf.translation.truncate() - Vec2::new(npc.dir * 16.0, 12.0),
                            LinearRgba::new(0.28, 0.21, 0.16, 0.65),
                            3,
                            22.0,
                        );
                    }
                }
                NpcKind::Beetle | NpcKind::Worm => {
                    tf.translation.y = npc.base_y + (t * 1.4 + npc.phase).sin() * 14.0;
                    tf.rotation = Quat::from_rotation_z((t * 2.6 + npc.phase).sin() * 0.07);
                }
            }
        }

        sprite.flip_x = npc.dir < 0.0;

        // Disparo ambiental sutil de dialogo para el Botanico o Topo dentro del claro visible
        if npc.kind.is_interactive()
            && state.global_speech_cooldown <= 0.0
            && npc.speech.is_none()
            && tf.translation.x.abs() < 620.0
        {
            let h = hash_u32(npc.id.wrapping_mul(1103) ^ (t as u32));
            let line = contextual_npc_line(
                npc.kind,
                season.current,
                willow_health,
                nematode_count,
                mother_aw,
                h,
            );
            npc.speech = Some(line.to_string());
            npc.speech_timer = 5.5;
            state.global_speech_cooldown = 14.0;
        }

        if npc.kind == NpcKind::Botanist {
            state.botanist_pos = Some(tf.translation.truncate());
        } else if npc.kind == NpcKind::MoleMerchant {
            state.mole_pos = Some(tf.translation.truncate());
        }

        if let Some(ref line) = npc.speech {
            let ratio = (npc.speech_timer / 1.0).clamp(0.0, 1.0);
            state.active_bubbles.push((
                tf.translation.truncate() + Vec2::Y * npc.kind.bubble_offset_y(),
                npc.kind.display_name().to_string(),
                line.clone(),
                ratio,
            ));
        }
    }
}

pub fn interact_npcs_system(
    mouse: Res<ButtonInput<MouseButton>>,
    mut contexts: EguiContexts,
    window_q: Query<&Window, With<PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    interaction: Res<InteractionState>,
    season: Res<SeasonState>,
    mut network: ResMut<MycelialNetwork>,
    mut npc_state: ResMut<NpcWorldState>,
    mut float_texts: ResMut<FloatingTextQueue>,
    mut particles: ResMut<ParticleQueue>,
    mut toast: ResMut<BalanceToast>,
    audio: Res<AudioEngine>,
    pause_menu: Res<crate::ui::PauseMenuState>,
    mut npcs_q: Query<(&mut LivingNpc, &Transform)>,
) {
    if !mouse.just_pressed(MouseButton::Left)
        || pause_menu.open
        || interaction.drag.is_some()
        || interaction.hovered_node.is_some()
        || interaction.hovered_edge.is_some()
        || interaction.tool == BuildTool::Calcify
    {
        return;
    }

    let ui_wants_pointer = contexts
        .ctx_mut()
        .map(|ctx| ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui())
        .unwrap_or(false);
    if ui_wants_pointer {
        return;
    }

    let Ok((camera, cam_gtf)) = cam_q.single() else {
        return;
    };
    let Some(cursor_world) = window_q
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .and_then(|pos| camera.viewport_to_world_2d(cam_gtf, pos).ok())
    else {
        return;
    };

    let willow_health = network.trees.get(1).map(|tr| tr.canopy_health).unwrap_or(0.05);
    let nematode_count = network.nematodes.len();
    let mother_aw = network.mother_awakening;

    for (mut npc, tf) in &mut npcs_q {
        if !npc.kind.is_interactive() {
            continue;
        }
        let center = if npc.kind == NpcKind::Botanist {
            tf.translation.truncate() + Vec2::Y * 26.0
        } else {
            tf.translation.truncate()
        };
        if cursor_world.distance(center) > 42.0 {
            continue;
        }

        npc.pause_timer = 3.5;
        let line = contextual_npc_line(
            npc.kind,
            season.current,
            willow_health,
            nematode_count,
            mother_aw,
            npc_state.total_interactions.wrapping_add(1),
        );
        npc.speech = Some(line.to_string());
        npc.speech_timer = 6.0;
        npc_state.global_speech_cooldown = 10.0;
        npc_state.total_interactions += 1;

        let current_tag = (season.year, season.current);
        if npc.gift_cooldown_season != Some(current_tag) {
            npc.gift_cooldown_season = Some(current_tag);
            let root_idx = network.root_idx;
            if let Some(Some(root)) = network.nodes.get_mut(root_idx) {
                match npc.kind {
                    NpcKind::Botanist => {
                        root.stock.n += 8.0;
                        root.stock.c += 6.0;
                        float_texts.push(center + Vec2::Y * 18.0, "+8 N · +6 C!", [135, 232, 168]);
                        toast.push("Botanico compartio abono (+8 N, +6 C en Raiz)", false);
                    }
                    NpcKind::MoleMerchant => {
                        root.stock.m += 5.0;
                        root.stock.n += 6.0;
                        float_texts.push(center + Vec2::Y * 18.0, "+5 M · +6 N!", [224, 158, 255]);
                        toast.push("Topo Mercader trueco mineral (+5 M, +6 N en Raiz)", false);
                    }
                    _ => {}
                }
            }
            particles.spawn_burst(center, LinearRgba::new(2.2, 1.9, 0.85, 1.0), 14, 75.0);
            audio.play_sfx(SfxKind::EvolveOrgan);
        } else {
            audio.play_sfx(SfxKind::BuildHypha);
        }
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contextual_npc_lines_react_to_ecosystem() {
        let dry = contextual_npc_line(NpcKind::Botanist, Season::Spring, 0.08, 0, 0.0, 1);
        let revived = contextual_npc_line(NpcKind::Botanist, Season::Winter, 0.85, 0, 10.0, 1);
        let pest = contextual_npc_line(NpcKind::MoleMerchant, Season::Summer, 0.5, 2, 10.0, 1);

        assert_ne!(dry, revived);
        assert!(dry.contains("Sauce"));
        assert!(pest.contains("Carnivoro"));
    }

    #[test]
    fn test_npc_surface_ground_snap_and_bounds() {
        let (x_hi, dir_hi) = clamp_npc_x_and_turn(WORLD_W * 0.60, 1.0);
        let (x_lo, dir_lo) = clamp_npc_x_and_turn(-WORLD_W * 0.60, -1.0);
        assert!(x_hi <= WORLD_W * 0.46 + 1e-3);
        assert!(dir_hi < 0.0);
        assert!(x_lo >= -WORLD_W * 0.46 - 1e-3);
        assert!(dir_lo > 0.0);
    }
}
