use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    sprite::Anchor,
    sprite_render::{AlphaMode2d, ColorMaterial},
};

use crate::network::MycelialNetwork;
use crate::render::GameSprites;
use crate::seasons::{Season, SeasonState};
use crate::soil::{WORLD_H, WORLD_W, fbm_2d, hash_u32, surface_y_at, tree_positions};

#[derive(Component, Clone, Copy)]
pub enum SeasonalTintLayer {
    Sky,
    Hills,
    Moss,
    LightShafts,
}

#[derive(Default)]
pub struct SeasonalAtmosphere {
    pub sky: Vec3,
    pub hills: Vec3,
    pub moss: Vec3,
    pub canopy: Vec3,
    pub shafts: LinearRgba,
    pub initialized: bool,
}

#[derive(Component)]
pub struct PerchedOwlVisual {
    pub tree_idx: usize,
    pub anchor_offset: Vec2,
}

#[derive(Component)]
pub struct OakTreeVisual {
    pub tree_idx: usize,
}

#[derive(Component)]
pub struct WillowTreeVisual {
    pub tree_idx: usize,
    pub is_bloom: bool,
}

#[derive(Component)]
pub struct AmbientSpore {
    pub base_pos: Vec2,
    pub phase: f32,
    pub speed: f32,
    pub amp: Vec2,
}

pub fn setup_surface_world_system(
    mut commands: Commands,
    sprites: Res<GameSprites>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // 1. Cielo degradado nocturno-boscoso
    let sky_top = WORLD_H * 0.5 + 220.0;
    let sky_bot = 420.0;
    let half_w = WORLD_W * 0.5 + 200.0;

    let mut sky_mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let mid_y = (sky_top + sky_bot) * 0.52;
    sky_mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-half_w, sky_top, 0.0],
            [half_w, sky_top, 0.0],
            [-half_w, mid_y, 0.0],
            [half_w, mid_y, 0.0],
            [-half_w, sky_bot, 0.0],
            [half_w, sky_bot, 0.0],
        ],
    );
    sky_mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![
            [0.022, 0.036, 0.056, 1.0],
            [0.022, 0.036, 0.056, 1.0],
            [0.044, 0.078, 0.092, 1.0],
            [0.044, 0.078, 0.092, 1.0],
            [0.088, 0.128, 0.118, 1.0],
            [0.088, 0.128, 0.118, 1.0],
        ],
    );
    sky_mesh.insert_indices(Indices::U32(vec![0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5]));

    let sky_mat = materials.add(ColorMaterial::from_color(Color::WHITE));
    let hills_mat = materials.add(ColorMaterial::from_color(Color::WHITE));
    let moss_mat = materials.add(ColorMaterial::from_color(Color::WHITE));
    let shafts_mat = materials.add(ColorMaterial {
        color: Color::srgba(1.0, 1.0, 1.0, 0.06),
        alpha_mode: AlphaMode2d::Blend,
        ..default()
    });

    commands.spawn((
        SeasonalTintLayer::Sky,
        Mesh2d(meshes.add(sky_mesh)),
        MeshMaterial2d(sky_mat),
        Transform::from_xyz(0.0, 0.0, -10.0),
    ));

    // 2. Silueta lejana de bosque de pinos y frondosas + colinas detras del horizonte
    commands.spawn((
        SeasonalTintLayer::Hills,
        Mesh2d(meshes.add(build_distant_forest_mesh())),
        MeshMaterial2d(hills_mat.clone()),
        Transform::from_xyz(0.0, 0.0, -9.1),
    ));

    commands.spawn((
        SeasonalTintLayer::Hills,
        Mesh2d(meshes.add(build_hills_mesh())),
        MeshMaterial2d(hills_mat),
        Transform::from_xyz(0.0, 0.0, -8.5),
    ));

    // Niebla suave rasante sobre el valle del horizonte
    commands.spawn((
        SeasonalTintLayer::LightShafts,
        Mesh2d(meshes.add(build_horizon_mist_mesh())),
        MeshMaterial2d(shafts_mat),
        Transform::from_xyz(0.0, 0.0, -6.2),
    ));

    // 3. Franja de musgo/cesped + raicillas colgantes bajo la tierra
    commands.spawn((
        SeasonalTintLayer::Moss,
        Mesh2d(meshes.add(build_surface_moss_mesh())),
        MeshMaterial2d(moss_mat),
        Transform::from_xyz(0.0, 0.0, -3.5),
    ));
    commands.spawn((
        Mesh2d(meshes.add(build_hanging_rootlets_mesh())),
        MeshMaterial2d(materials.add(ColorMaterial::from_color(Color::WHITE))),
        Transform::from_xyz(0.0, 0.0, -3.4),
    ));

    // 4. Dos arboles botánicos HD procesados por agent-sprite-forge:
    //    - Arbol 0 (Roble Joven activo): tree_oak.png
    //    - Arbol 1 (Sauce Seco -> Reverdeciente): cross-fade limpio dry <-> bloom
    let positions = tree_positions();

    let oak_x = positions[0].x;
    let oak_y = surface_y_at(oak_x) - 10.0;
    commands.spawn((
        OakTreeVisual { tree_idx: 0 },
        Sprite {
            image: sprites.tree_oak.clone(),
            custom_size: Some(Vec2::new(222.0, 310.0)),
            ..default()
        },
        Anchor::BOTTOM_CENTER,
        Transform::from_xyz(oak_x, oak_y, -1.8),
    ));

    // Buho silencioso posado sobre una rama del Roble
    commands.spawn((
        PerchedOwlVisual {
            tree_idx: 0,
            anchor_offset: Vec2::new(-42.0, 148.0),
        },
        Sprite {
            image: sprites.npc_owl.clone(),
            color: Color::srgba(0.92, 0.90, 0.86, 0.96),
            custom_size: Some(Vec2::new(28.0, 40.0)),
            ..default()
        },
        Anchor::BOTTOM_CENTER,
        Transform::from_xyz(oak_x - 42.0, oak_y + 148.0, -1.65),
    ));

    let wil_x = positions[1].x;
    let wil_y = surface_y_at(wil_x) - 10.0;
    commands.spawn((
        WillowTreeVisual {
            tree_idx: 1,
            is_bloom: false,
        },
        Sprite {
            image: sprites.tree_willow_dry.clone(),
            custom_size: Some(Vec2::new(193.0, 304.0)),
            ..default()
        },
        Anchor::BOTTOM_CENTER,
        Transform::from_xyz(wil_x, wil_y, -1.85),
    ));
    commands.spawn((
        WillowTreeVisual {
            tree_idx: 1,
            is_bloom: true,
        },
        Sprite {
            image: sprites.tree_willow_bloom.clone(),
            color: Color::srgba(1.0, 1.0, 1.0, 0.0),
            custom_size: Some(Vec2::new(204.0, 304.0)),
            ..default()
        },
        Anchor::BOTTOM_CENTER,
        Transform::from_xyz(wil_x, wil_y, -1.75),
    ));

    // 5. Flora superficial (helechos, setas luminiscentes y piedras con musgo)
    let flora_xs: &[f32] = &[
        -1040.0, -910.0, -760.0, -610.0, -455.0, -145.0, -35.0, 95.0, 215.0, 520.0, 675.0, 825.0,
        980.0, 1110.0,
    ];
    let flora_pattern: &[u32] = &[0, 2, 1, 0, 1, 0, 2, 1, 0, 2, 0, 1, 2, 0];
    for (i, &fx) in flora_xs.iter().enumerate() {
        let h = hash_u32((i as u32 + 17).wrapping_mul(0x9E37_79B9));
        let kind = flora_pattern[i % flora_pattern.len()];
        let flip_x = (h >> 4) & 1 == 1;
        let scale_var = 0.80 + ((h >> 8) & 255) as f32 / 255.0 * 0.35;
        let fy = surface_y_at(fx) - 6.0;

        let (img, base_size, tint, z) = match kind {
            0 => (
                sprites.flora_fern.clone(),
                Vec2::new(56.0, 47.0),
                Color::srgb(0.86, 0.94, 0.90),
                -2.6,
            ),
            1 => (
                sprites.flora_mushrooms.clone(),
                Vec2::new(31.0, 40.0),
                Color::LinearRgba(LinearRgba::new(1.25, 1.12, 0.92, 1.0)),
                -2.4,
            ),
            _ => (
                sprites.flora_moss_rock.clone(),
                Vec2::new(48.0, 42.0),
                Color::srgb(0.82, 0.88, 0.86),
                -2.7,
            ),
        };

        commands.spawn((
            Sprite {
                image: img,
                color: tint,
                flip_x,
                custom_size: Some(base_size * scale_var),
                ..default()
            },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(fx, fy, z),
        ));
    }

    // 6. Esporas/luciernagas flotantes en el bosque superior (toque HDR vivo)
    let spore_mesh = meshes.add(Circle::new(2.1));
    let spore_mat = materials.add(ColorMaterial::from_color(Color::LinearRgba(
        LinearRgba::new(1.15, 1.95, 1.35, 0.72),
    )));
    for i in 0..24u32 {
        let rx = (hash_u32(i * 197 + 11) as f32 / u32::MAX as f32) * (WORLD_W * 0.85) - WORLD_W * 0.425;
        let ry = surface_y_at(rx) + 45.0 + (hash_u32(i * 313 + 7) as f32 / u32::MAX as f32) * 260.0;
        let phase = (hash_u32(i * 521) as f32 / u32::MAX as f32) * std::f32::consts::TAU;
        let speed = 0.45 + (hash_u32(i * 733) as f32 / u32::MAX as f32) * 0.65;
        commands.spawn((
            AmbientSpore {
                base_pos: Vec2::new(rx, ry),
                phase,
                speed,
                amp: Vec2::new(18.0 + (i % 4) as f32 * 5.0, 9.0 + (i % 3) as f32 * 4.0),
            },
            Mesh2d(spore_mesh.clone()),
            MeshMaterial2d(spore_mat.clone()),
            Transform::from_xyz(rx, ry, -1.0),
        ));
    }
}

pub fn update_surface_world_system(
    time: Res<Time>,
    season: Res<SeasonState>,
    network: Res<MycelialNetwork>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut atm: Local<SeasonalAtmosphere>,
    layer_q: Query<(&SeasonalTintLayer, &MeshMaterial2d<ColorMaterial>)>,
    spore_mat_q: Query<&MeshMaterial2d<ColorMaterial>, (With<AmbientSpore>, Without<SeasonalTintLayer>)>,
    mut oak_q: Query<
        (&OakTreeVisual, &mut Transform, &mut Sprite),
        (
            Without<WillowTreeVisual>,
            Without<PerchedOwlVisual>,
            Without<AmbientSpore>,
        ),
    >,
    mut willow_q: Query<
        (&WillowTreeVisual, &mut Transform, &mut Sprite),
        (
            Without<OakTreeVisual>,
            Without<PerchedOwlVisual>,
            Without<AmbientSpore>,
        ),
    >,
    mut owl_q: Query<
        (&PerchedOwlVisual, &mut Transform),
        (
            Without<OakTreeVisual>,
            Without<WillowTreeVisual>,
            Without<AmbientSpore>,
        ),
    >,
    mut spore_q: Query<
        (&AmbientSpore, &mut Transform),
        (
            Without<OakTreeVisual>,
            Without<WillowTreeVisual>,
            Without<PerchedOwlVisual>,
        ),
    >,
) {
    let t = time.elapsed_secs();

    let (tgt_sky, tgt_hills, tgt_moss, tgt_canopy, tgt_shafts) = match season.current {
        Season::Spring => (
            Vec3::new(1.00, 1.06, 1.10),
            Vec3::new(0.95, 1.10, 1.05),
            Vec3::new(0.96, 1.20, 0.96),
            Vec3::new(0.98, 1.05, 0.98),
            LinearRgba::new(0.68, 0.85, 0.82, 0.14),
        ),
        Season::Summer => (
            Vec3::new(1.42, 1.18, 0.92),
            Vec3::new(1.24, 1.14, 0.86),
            Vec3::new(1.24, 1.30, 0.80),
            Vec3::new(1.12, 1.10, 0.86),
            LinearRgba::new(1.05, 0.88, 0.56, 0.12),
        ),
        Season::Autumn => (
            Vec3::new(1.68, 0.96, 0.76),
            Vec3::new(1.45, 0.86, 0.70),
            Vec3::new(1.88, 0.86, 0.46),
            Vec3::new(1.36, 0.82, 0.54),
            LinearRgba::new(0.98, 0.72, 0.48, 0.14),
        ),
        Season::Winter => (
            Vec3::new(1.18, 1.36, 1.62),
            Vec3::new(1.08, 1.24, 1.48),
            Vec3::new(1.75, 1.88, 2.12),
            Vec3::new(0.86, 0.95, 1.18),
            LinearRgba::new(0.74, 0.86, 1.02, 0.18),
        ),
    };

    if !atm.initialized {
        atm.sky = tgt_sky;
        atm.hills = tgt_hills;
        atm.moss = tgt_moss;
        atm.canopy = tgt_canopy;
        atm.shafts = tgt_shafts;
        atm.initialized = true;
    } else {
        let s = (time.delta_secs() * 1.4).clamp(0.0, 1.0);
        atm.sky = atm.sky.lerp(tgt_sky, s);
        atm.hills = atm.hills.lerp(tgt_hills, s);
        atm.moss = atm.moss.lerp(tgt_moss, s);
        atm.canopy = atm.canopy.lerp(tgt_canopy, s);
        atm.shafts = LinearRgba::new(
            atm.shafts.red + (tgt_shafts.red - atm.shafts.red) * s,
            atm.shafts.green + (tgt_shafts.green - atm.shafts.green) * s,
            atm.shafts.blue + (tgt_shafts.blue - atm.shafts.blue) * s,
            atm.shafts.alpha + (tgt_shafts.alpha - atm.shafts.alpha) * s,
        );
    }

    for (layer, mat_handle) in &layer_q {
        let col = match layer {
            SeasonalTintLayer::Sky => LinearRgba::new(atm.sky.x, atm.sky.y, atm.sky.z, 1.0),
            SeasonalTintLayer::Hills => LinearRgba::new(atm.hills.x, atm.hills.y, atm.hills.z, 1.0),
            SeasonalTintLayer::Moss => LinearRgba::new(atm.moss.x, atm.moss.y, atm.moss.z, 1.0),
            SeasonalTintLayer::LightShafts => atm.shafts,
        };
        if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
            mat.color = Color::LinearRgba(col);
        }
    }

    if let Some(mat_handle) = spore_mat_q.iter().next()
        && let Some(mut mat) = materials.get_mut(&mat_handle.0)
    {
        let c = match season.current {
            Season::Spring => LinearRgba::new(1.15, 1.95, 1.35, 0.72),
            Season::Summer => LinearRgba::new(1.65, 1.75, 0.75, 0.78),
            Season::Autumn => LinearRgba::new(1.85, 1.05, 0.55, 0.72),
            Season::Winter => LinearRgba::new(1.20, 1.75, 2.25, 0.65),
        };
        mat.color = Color::LinearRgba(c);
    }

    for (oak, mut tf, mut sprite) in &mut oak_q {
        let health = network
            .trees
            .get(oak.tree_idx)
            .map(|tr| tr.canopy_health)
            .unwrap_or(0.6);

        let sway = (t * 0.72).sin() * (0.008 + 0.012 * health);
        tf.rotation = Quat::from_rotation_z(sway);
        let growth_scale = 0.82 + 0.26 * health;
        tf.scale = Vec3::splat(growth_scale);

        let lum = 0.78 + 0.34 * health;
        sprite.color = Color::LinearRgba(LinearRgba::new(
            lum * atm.canopy.x,
            lum * 1.05 * atm.canopy.y,
            lum * 0.96 * atm.canopy.z,
            1.0,
        ));
    }

    for (wil, mut tf, mut sprite) in &mut willow_q {
        let health = network
            .trees
            .get(wil.tree_idx)
            .map(|tr| tr.canopy_health)
            .unwrap_or(0.06);

        let sway = (t * 0.72 + 2.1).sin() * (0.006 + 0.014 * health);
        tf.rotation = Quat::from_rotation_z(sway);
        let growth_scale = 0.92 + 0.16 * health;
        tf.scale = Vec3::splat(growth_scale);

        let bloom_t = ((health - 0.10) / 0.72).clamp(0.0, 1.0);
        if wil.is_bloom {
            let glow = 0.90 + 0.22 * bloom_t;
            sprite.color = Color::LinearRgba(LinearRgba::new(
                glow * atm.canopy.x,
                glow * 1.06 * atm.canopy.y,
                glow * 0.98 * atm.canopy.z,
                bloom_t,
            ));
        } else {
            sprite.color = Color::srgba(0.90, 0.90, 0.92, (1.0 - bloom_t * 0.92).clamp(0.0, 1.0));
        }
    }

    for (owl, mut tf) in &mut owl_q {
        let pos = tree_positions()[owl.tree_idx.min(1)];
        let health = network
            .trees
            .get(owl.tree_idx)
            .map(|tr| tr.canopy_health)
            .unwrap_or(0.6);
        let growth_scale = 0.82 + 0.26 * health;
        let tilt = (t * 0.72).sin() * 0.025 + (t * 0.35).cos() * 0.02;
        tf.translation.x = pos.x + owl.anchor_offset.x * growth_scale;
        tf.translation.y = (surface_y_at(pos.x) - 10.0) + owl.anchor_offset.y * growth_scale;
        tf.rotation = Quat::from_rotation_z(tilt);
    }

    for (spore, mut tf) in &mut spore_q {
        let p = spore.base_pos
            + Vec2::new(
                (t * spore.speed + spore.phase).sin() * spore.amp.x,
                (t * spore.speed * 1.3 + spore.phase * 0.7).cos() * spore.amp.y,
            );
        tf.translation.x = p.x;
        tf.translation.y = p.y;
    }
}

fn build_hills_mesh() -> Mesh {
    let steps = 96usize;
    let half_w = WORLD_W * 0.5 + 100.0;
    let mut positions = Vec::with_capacity((steps + 1) * 2);
    let mut colors = Vec::with_capacity((steps + 1) * 2);
    let mut indices = Vec::with_capacity(steps * 6);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = -half_w + u * half_w * 2.0;
        let ridge_y = surface_y_at(x)
            + 52.0
            + (x * 0.0028 + 0.8).sin() * 44.0
            + (x * 0.0072 - 1.4).cos() * 22.0;
        let bot_y = surface_y_at(x) - 30.0;

        positions.push([x, ridge_y, 0.0]);
        positions.push([x, bot_y, 0.0]);
        colors.push([0.022, 0.052, 0.062, 1.0]);
        colors.push([0.014, 0.032, 0.038, 1.0]);

        if i < steps {
            let base = (i * 2) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn build_surface_moss_mesh() -> Mesh {
    let steps = 160usize;
    let half_w = WORLD_W * 0.5;
    let mut positions = Vec::with_capacity((steps + 1) * 2);
    let mut colors = Vec::with_capacity((steps + 1) * 2);
    let mut indices = Vec::with_capacity(steps * 6);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = -half_w + u * WORLD_W;
        let sy = surface_y_at(x);
        let tuft = ((x * 0.09).sin().abs()) * 4.0 + 3.0;

        positions.push([x, sy + tuft, 0.0]);
        positions.push([x, sy - 10.0, 0.0]);
        colors.push([0.095, 0.245, 0.115, 1.0]);
        colors.push([0.045, 0.075, 0.038, 1.0]);

        if i < steps {
            let base = (i * 2) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}


fn build_distant_forest_mesh() -> Mesh {
    let steps = 192usize;
    let half_w = WORLD_W * 0.5 + 140.0;
    let mut positions = Vec::with_capacity((steps + 1) * 2);
    let mut colors = Vec::with_capacity((steps + 1) * 2);
    let mut indices = Vec::with_capacity(steps * 6);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = -half_w + u * half_w * 2.0;
        // Cresta organica multicapa con ruido FBM y copas amplias irregulares (sin dientes de sierra)
        let ridge = fbm_2d(x * 0.0024, 1.9, 911) * 86.0 + fbm_2d(x * 0.0095, 4.3, 977) * 44.0;
        let canopy_lobe =
            ((fbm_2d(x * 0.017, 7.1, 631) - 0.38).max(0.0)) * 92.0;
        let top_y = surface_y_at(x) + 34.0 + ridge + canopy_lobe;
        let bot_y = surface_y_at(x) - 12.0;

        positions.push([x, top_y, 0.0]);
        positions.push([x, bot_y, 0.0]);
        colors.push([0.024, 0.052, 0.062, 1.0]);
        colors.push([0.016, 0.032, 0.038, 1.0]);

        if i < steps {
            let base = (i * 2) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn build_horizon_mist_mesh() -> Mesh {
    let steps = 96usize;
    let half_w = WORLD_W * 0.5 + 140.0;
    let mut positions = Vec::with_capacity((steps + 1) * 2);
    let mut colors = Vec::with_capacity((steps + 1) * 2);
    let mut indices = Vec::with_capacity(steps * 6);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = -half_w + u * half_w * 2.0;
        let sy = surface_y_at(x);
        let mist_h = 120.0 + fbm_2d(x * 0.004, 2.5, 409) * 65.0;

        positions.push([x, sy + mist_h, 0.0]);
        positions.push([x, sy - 6.0, 0.0]);
        colors.push([1.0, 1.0, 1.0, 0.0]);
        colors.push([1.0, 1.0, 1.0, 0.82]);

        if i < steps {
            let base = (i * 2) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn build_hanging_rootlets_mesh() -> Mesh {
    let count = 72usize;
    let mut positions = Vec::with_capacity(count * 3);
    let mut colors = Vec::with_capacity(count * 3);
    let mut indices = Vec::with_capacity(count * 3);
    let half_w = WORLD_W * 0.48;

    for i in 0..count {
        let h = hash_u32((i as u32 + 37).wrapping_mul(747_796_405));
        let u = i as f32 / count as f32;
        let x = -half_w + u * (half_w * 2.0) + ((h & 15) as f32 - 7.5) * 1.4;
        let sy = surface_y_at(x) - 4.0;
        let w = 2.0 + ((h >> 4) & 7) as f32 * 0.5;
        let len = 12.0 + ((h >> 8) & 31) as f32 * 1.1;
        let sway = (((h >> 16) & 15) as f32 - 7.5) * 0.9;

        let base = (i * 3) as u32;
        positions.extend_from_slice(&[
            [x - w, sy, 0.0],
            [x + w, sy, 0.0],
            [x + sway, sy - len, 0.0],
        ]);
        colors.extend_from_slice(&[
            [0.14, 0.095, 0.060, 0.92],
            [0.14, 0.095, 0.060, 0.92],
            [0.09, 0.060, 0.038, 0.15],
        ]);
        indices.extend_from_slice(&[base, base + 2, base + 1]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
