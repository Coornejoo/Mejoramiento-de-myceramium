mod audio;
mod balance;
mod genetics;
mod input;
mod network;
mod npcs;
mod render;
mod save;
mod seasons;
mod soil;
mod ui;
mod vfx;
mod world_surface;

use bevy::{
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    post_process::bloom::Bloom,
    prelude::*,
    sprite_render::Material2dPlugin,
    window::WindowResolution,
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};

use crate::audio::{AudioEngine, SfxKind, audio_control_system};
use crate::balance::{Balance, BalanceToast, hot_reload_balance_system};
use crate::genetics::GeneticsState;
use crate::input::{
    InteractionState, camera_controls_system, draw_interaction_gizmos_system, network_input_system,
};
use crate::network::{MycelialNetwork, forest_succession_essence, network_fixed_update_system};
use crate::render::{
    HyphaMaterial, NetworkRenderCache, load_game_sprites_system, sync_network_render_system,
};
use crate::save::{
    DEFAULT_SAVE_PATH, MilestonesState, PrestigeState, SaveGame, apply_save_game, reset_new_game,
};
use crate::seasons::{SeasonState, setup_weather_system, update_weather_system};
use crate::soil::{
    SoilGrid, root_start_pos, setup_soil_system, sync_soil_sprites_system,
    sync_soil_texture_system, update_deposit_sprites_system,
};
use crate::ui::{
    DebugPanelState, PauseMenuState, UiActionQueue, toggle_debug_panel_system,
    ui_hud_and_debug_system,
};
use crate::vfx::{
    FloatingTextQueue, ParticleAssets, ParticleQueue, draw_organ_and_deposit_overlays_system,
    update_burst_particles_system,
};
use crate::world_surface::{setup_surface_world_system, update_surface_world_system};

fn main() {
    let initial_balance = Balance::load_or_default();
    let sim_hz = initial_balance.world.sim_hz.clamp(10.0, 120.0);
    let soil = SoilGrid::generate();
    let starter_net = MycelialNetwork::new_starter(&initial_balance);
    let season_state = SeasonState::from_balance(&initial_balance);

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.015, 0.024, 0.042)))
        .insert_resource(Time::<Fixed>::from_hz(sim_hz))
        .insert_resource(initial_balance)
        .insert_resource(soil)
        .insert_resource(starter_net)
        .insert_resource(season_state)
        .insert_resource(AudioEngine::start())
        .init_resource::<GeneticsState>()
        .init_resource::<MilestonesState>()
        .init_resource::<PrestigeState>()
        .init_resource::<BalanceToast>()
        .init_resource::<NetworkRenderCache>()
        .init_resource::<InteractionState>()
        .init_resource::<ParticleQueue>()
        .init_resource::<ParticleAssets>()
        .init_resource::<FloatingTextQueue>()
        .init_resource::<npcs::NpcWorldState>()
        .insert_resource(DebugPanelState {
            open: false,
            show_milestones: true,
            show_genetics: false,
        })
        .init_resource::<PauseMenuState>()
        .init_resource::<UiActionQueue>()
        .add_plugins((
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: resolve_assets_dir(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Mycelarium 2D".into(),
                        resolution: WindowResolution::new(1440, 900),
                        ..default()
                    }),
                    ..default()
                }),
            EguiPlugin::default(),
            Material2dPlugin::<HyphaMaterial>::default(),
        ))
        .add_systems(
            Startup,
            (
                load_game_sprites_system,
                (
                    setup_camera_system,
                    setup_soil_system,
                    setup_surface_world_system,
                    setup_weather_system,
                    npcs::setup_npcs_system,
                ),
            )
                .chain(),
        )
        .add_systems(FixedUpdate, network_fixed_update_system)
        .add_systems(
            Update,
            (
                hot_reload_balance_system,
                toggle_debug_panel_system,
                handle_ui_actions_system,
                camera_controls_system,
                network_input_system,
                evaluate_milestones_system,
                audio_control_system,
                sync_soil_texture_system,
                sync_soil_sprites_system,
                update_deposit_sprites_system,
                sync_network_render_system,
                update_surface_world_system,
                update_weather_system,
                npcs::update_npcs_system,
                npcs::interact_npcs_system,
                update_burst_particles_system,
                draw_interaction_gizmos_system,
                draw_organ_and_deposit_overlays_system,
            )
                .chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui_hud_and_debug_system)
        .run();
}

fn handle_ui_actions_system(
    mut commands: Commands,
    mut actions: ResMut<UiActionQueue>,
    balance: Res<Balance>,
    mut render_cache: ResMut<NetworkRenderCache>,
    mut network: ResMut<MycelialNetwork>,
    mut soil: ResMut<SoilGrid>,
    mut season: ResMut<SeasonState>,
    mut milestones: ResMut<MilestonesState>,
    mut prestige: ResMut<PrestigeState>,
    mut genetics: ResMut<GeneticsState>,
    mut interaction: ResMut<InteractionState>,
    mut toast: ResMut<BalanceToast>,
    audio: Res<AudioEngine>,
    mut particles: ResMut<ParticleQueue>,
) {
    if actions.save_requested {
        actions.save_requested = false;
        let save = SaveGame::capture(
            &network,
            &soil,
            &season,
            &milestones,
            &prestige,
            &genetics,
        );
        match save.save_to_path(DEFAULT_SAVE_PATH) {
            Ok(()) => toast.push(format!("Partida guardada en {DEFAULT_SAVE_PATH}"), false),
            Err(err) => toast.push(err, true),
        }
    }

    if actions.load_requested {
        actions.load_requested = false;
        match SaveGame::load_from_path(DEFAULT_SAVE_PATH) {
            Ok(save) => {
                apply_save_game(
                    save,
                    &mut commands,
                    &mut render_cache,
                    &mut network,
                    &mut soil,
                    &mut season,
                    &mut milestones,
                    &mut prestige,
                    &mut genetics,
                    &mut interaction,
                );
                toast.push("Partida cargada", false);
            }
            Err(err) => toast.push(err, true),
        }
    }

    if actions.succession_requested {
        actions.succession_requested = false;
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
        let ea = forest_succession_essence(q_inv, balance.prestige.q_base, healthy_trees, 1.5).max(1);
        prestige.ancestral_essence += ea;
        prestige.generation += 1;
        let next_seed = soil.seed.wrapping_add(1).max(2);
        reset_new_game(
            &mut commands,
            next_seed,
            &balance,
            &mut render_cache,
            &mut network,
            &mut soil,
            &mut season,
            &mut milestones,
            &prestige,
            &mut interaction,
        );
        let root_p = root_start_pos();
        interaction.cam_glide_target = Some(Vec2::new(root_p.x + 40.0, root_p.y + 65.0));
        audio.play_sfx(SfxKind::Milestone);
        particles.spawn_burst(
            root_p,
            LinearRgba::new(2.8, 1.9, 3.1, 1.0),
            28,
            160.0,
        );
        toast.push(
            format!(
                "Sucesion Forestal: +{ea} ✦ Esencia (Gen {} · Semilla #{next_seed})",
                prestige.generation
            ),
            false,
        );
    }

    if actions.new_game_requested {
        actions.new_game_requested = false;
        let next_seed = soil.seed.wrapping_add(1).max(1);
        reset_new_game(
            &mut commands,
            next_seed,
            &balance,
            &mut render_cache,
            &mut network,
            &mut soil,
            &mut season,
            &mut milestones,
            &prestige,
            &mut interaction,
        );
        let root_p = root_start_pos();
        interaction.cam_glide_target = Some(Vec2::new(root_p.x + 40.0, root_p.y + 65.0));
        toast.push(format!("Nueva partida iniciada (Semilla #{next_seed})"), false);
    }
}

fn evaluate_milestones_system(
    mut network: ResMut<MycelialNetwork>,
    soil: Res<SoilGrid>,
    mut season: ResMut<SeasonState>,
    mut milestones: ResMut<MilestonesState>,
    mut toast: ResMut<BalanceToast>,
    audio: Res<AudioEngine>,
    mut particles: ResMut<ParticleQueue>,
    mut float_texts: ResMut<FloatingTextQueue>,
) {
    if let Some(new_season) = season.just_changed.take() {
        audio.play_sfx(SfxKind::SeasonChange);
        toast.push(
            format!("Comienza {} (Ano {})", new_season.label(), season.year),
            false,
        );
    }

    if let Some(pest_pos) = network.recent_pest_spawned.take() {
        audio.play_sfx(SfxKind::PestAlert);
        particles.spawn_burst(pest_pos, LinearRgba::new(2.4, 0.5, 0.3, 1.0), 14, 80.0);
        float_texts.push(pest_pos + Vec2::Y * 14.0, "Fuga!", [255, 118, 96]);
        toast.push("Fuga por sobrepresion: nematodo detectado", true);
    }

    for pos in network.recent_digested_positions.drain(..) {
        audio.play_sfx(SfxKind::BuildHypha);
        particles.spawn_burst(pos, LinearRgba::new(0.4, 2.6, 1.6, 1.0), 16, 90.0);
        float_texts.push(pos + Vec2::Y * 14.0, "+18 N!", [96, 240, 188]);
    }

    let completed = milestones.evaluate(&network, &soil, &season);
    if let Some(last) = completed.last() {
        let root_p = root_start_pos();
        audio.play_sfx(SfxKind::Milestone);
        particles.spawn_burst(
            root_p,
            LinearRgba::new(2.8, 2.2, 0.55, 1.0),
            22,
            135.0,
        );
        float_texts.push(root_p + Vec2::Y * 26.0, "Hito!", [245, 205, 92]);
        toast.push(format!("Hito completado: {last}"), false);
    }
}

fn resolve_assets_dir() -> String {
    if std::path::Path::new("assets/shaders/hypha.wgsl").exists() {
        std::env::current_dir()
            .map(|d| d.join("assets").to_string_lossy().into_owned())
            .unwrap_or_else(|_| "assets".to_string())
    } else {
        "assets".to_string()
    }
}

fn setup_camera_system(mut commands: Commands) {
    let start = root_start_pos();
    commands.spawn((
        Camera2d,
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.24,
            low_frequency_boost: 0.55,
            high_pass_frequency: 0.85,
            ..Bloom::NATURAL
        },
        Transform::from_xyz(start.x + 40.0, start.y + 65.0, 0.0),
    ));
}
