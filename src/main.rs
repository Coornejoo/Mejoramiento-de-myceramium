mod balance;
mod input;
mod network;
mod render;
mod soil;
mod ui;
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

use crate::balance::{Balance, BalanceToast, hot_reload_balance_system};
use crate::input::{
    InteractionState, camera_controls_system, draw_interaction_gizmos_system, network_input_system,
};
use crate::network::{MycelialNetwork, network_fixed_update_system};
use crate::render::{
    HyphaMaterial, NetworkRenderCache, load_game_sprites_system, sync_network_render_system,
};
use crate::soil::{
    SoilGrid, root_start_pos, setup_soil_system, sync_soil_texture_system,
    update_deposit_sprites_system,
};
use crate::ui::{DebugPanelState, toggle_debug_panel_system, ui_hud_and_debug_system};
use crate::world_surface::{setup_surface_world_system, update_surface_world_system};

fn main() {
    let initial_balance = Balance::load_or_default();
    let sim_hz = initial_balance.world.sim_hz.clamp(10.0, 120.0);
    let soil = SoilGrid::generate();
    let starter_net = MycelialNetwork::new_starter(&initial_balance);

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.015, 0.024, 0.042)))
        .insert_resource(Time::<Fixed>::from_hz(sim_hz))
        .insert_resource(initial_balance)
        .insert_resource(soil)
        .insert_resource(starter_net)
        .init_resource::<BalanceToast>()
        .init_resource::<NetworkRenderCache>()
        .init_resource::<InteractionState>()
        .init_resource::<DebugPanelState>()
        .add_plugins((
            DefaultPlugins
        .set(AssetPlugin {
            file_path: resolve_assets_dir(),
            ..default()
        })
        .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Mycelarium 2D — Fase 1: El Juguete Vivo".into(),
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
                camera_controls_system,
                network_input_system,
                sync_soil_texture_system,
                update_deposit_sprites_system,
                sync_network_render_system,
                update_surface_world_system,
                draw_interaction_gizmos_system,
            )
                .chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui_hud_and_debug_system)
        .run();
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
