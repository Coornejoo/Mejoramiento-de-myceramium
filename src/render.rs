use std::collections::{HashMap, HashSet};

use bevy::{
    asset::RenderAssetUsages,
    mesh::PrimitiveTopology,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, ColorMaterial, Material2d},
};

use crate::network::{MycelialNetwork, NodeKind, ResourceKind};
use crate::soil::{DepositKind, SoilGrid, eval_cubic_bezier, eval_cubic_bezier_tangent};

/// Sprites HD procesados por `agent-sprite-forge` (`assets/sprites/*.png`).
#[derive(Resource, Clone)]
#[allow(dead_code)]
pub struct GameSprites {
    pub tree_oak: Handle<Image>,
    pub tree_willow_dry: Handle<Image>,
    pub tree_willow_bloom: Handle<Image>,
    pub node_root: Handle<Image>,
    pub node_union: Handle<Image>,
    pub node_extractor_w: Handle<Image>,
    pub node_extractor_n: Handle<Image>,
    pub node_esclerocio: Handle<Image>,
    pub node_osmotico: Handle<Image>,
    pub node_valvula: Handle<Image>,
    pub node_carnivoro: Handle<Image>,
    pub collar_root: Handle<Image>,
    pub deposit_water: Handle<Image>,
    pub deposit_water_alt: Handle<Image>,
    pub deposit_nitrogen: Handle<Image>,
    pub deposit_mineral: Handle<Image>,
    pub rock_boulder_a: Handle<Image>,
    pub rock_boulder_b: Handle<Image>,
    pub rock_boulder_c: Handle<Image>,
    pub rock_fossil_root: Handle<Image>,
    pub flora_fern: Handle<Image>,
    pub flora_mushrooms: Handle<Image>,
    pub flora_moss_rock: Handle<Image>,
    pub pest_nematode: Handle<Image>,
    pub mother_tree_heart: Handle<Image>,
    pub icon_spore_essence: Handle<Image>,
    pub npc_botanist: Handle<Image>,
    pub npc_fox: Handle<Image>,
    pub npc_deer: Handle<Image>,
    pub npc_bird: Handle<Image>,
    pub npc_mole_merchant: Handle<Image>,
    pub npc_beetle: Handle<Image>,
    pub npc_worm: Handle<Image>,
    pub npc_owl: Handle<Image>,
    pub ui_parchment_page: Handle<Image>,
    pub ui_parchment_bubble: Handle<Image>,
    pub ui_wood_plaque: Handle<Image>,
    pub ui_wood_tray: Handle<Image>,
}

pub fn load_game_sprites_system(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(GameSprites {
        tree_oak: asset_server.load("sprites/tree_oak.png"),
        tree_willow_dry: asset_server.load("sprites/tree_willow_dry.png"),
        tree_willow_bloom: asset_server.load("sprites/tree_willow_bloom.png"),
        node_root: asset_server.load("sprites/node_root.png"),
        node_union: asset_server.load("sprites/node_union.png"),
        node_extractor_w: asset_server.load("sprites/node_extractor_w.png"),
        node_extractor_n: asset_server.load("sprites/node_extractor_n.png"),
        node_esclerocio: asset_server.load("sprites/node_esclerocio.png"),
        node_osmotico: asset_server.load("sprites/node_osmotico.png"),
        node_valvula: asset_server.load("sprites/node_valvula.png"),
        node_carnivoro: asset_server.load("sprites/node_carnivoro.png"),
        collar_root: asset_server.load("sprites/collar_root.png"),
        deposit_water: asset_server.load("sprites/deposit_water.png"),
        deposit_water_alt: asset_server.load("sprites/deposit_water_alt.png"),
        deposit_nitrogen: asset_server.load("sprites/deposit_nitrogen.png"),
        deposit_mineral: asset_server.load("sprites/deposit_mineral.png"),
        rock_boulder_a: asset_server.load("sprites/rock_boulder_a.png"),
        rock_boulder_b: asset_server.load("sprites/rock_boulder_b.png"),
        rock_boulder_c: asset_server.load("sprites/rock_boulder_c.png"),
        rock_fossil_root: asset_server.load("sprites/rock_fossil_root.png"),
        flora_fern: asset_server.load("sprites/flora_fern.png"),
        flora_mushrooms: asset_server.load("sprites/flora_mushrooms.png"),
        flora_moss_rock: asset_server.load("sprites/flora_moss_rock.png"),
        pest_nematode: asset_server.load("sprites/pest_nematode.png"),
        mother_tree_heart: asset_server.load("sprites/mother_tree_heart.png"),
        icon_spore_essence: asset_server.load("sprites/icon_spore_essence.png"),
        npc_botanist: asset_server.load("sprites/npc_botanist.png"),
        npc_fox: asset_server.load("sprites/npc_fox.png"),
        npc_deer: asset_server.load("sprites/npc_deer.png"),
        npc_bird: asset_server.load("sprites/npc_bird.png"),
        npc_mole_merchant: asset_server.load("sprites/npc_mole_merchant.png"),
        npc_beetle: asset_server.load("sprites/npc_beetle.png"),
        npc_worm: asset_server.load("sprites/npc_worm.png"),
        npc_owl: asset_server.load("sprites/npc_owl.png"),
        ui_parchment_page: asset_server.load("ui/parchment_page.png"),
        ui_parchment_bubble: asset_server.load("ui/parchment_bubble.png"),
        ui_wood_plaque: asset_server.load("ui/wood_plaque.png"),
        ui_wood_tray: asset_server.load("ui/wood_tray.png"),
    });
}

#[derive(Component)]
pub struct NodeSpriteMarker;

#[derive(Component)]
pub struct NodeHaloMarker;

#[derive(Component)]
pub struct NematodeSpriteMarker;

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct HyphaUniform {
    pub color: LinearRgba,
    /// x = flow, y = time, z = hibernated (0.0 o 1.0), w = pulse_density
    pub params: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct HyphaMaterial {
    #[uniform(0)]
    pub data: HyphaUniform,
}

impl Material2d for HyphaMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hypha.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

struct EdgeVisual {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<HyphaMaterial>,
    built_diameter: f32,
}

struct NodeVisual {
    sprite_entity: Entity,
    halo_entity: Entity,
    halo_material: Handle<ColorMaterial>,
    halo_radius: f32,
    rendered_kind: NodeKind,
}

#[derive(Resource, Default)]
pub struct NetworkRenderCache {
    edges: HashMap<u32, EdgeVisual>,
    nodes: HashMap<u32, NodeVisual>,
    nematodes: HashMap<u32, Entity>,
    unit_circle: Option<Handle<Mesh>>,
}

impl NetworkRenderCache {
    pub fn clear_all(&mut self, commands: &mut Commands) {
        for (_, vis) in self.edges.drain() {
            commands.entity(vis.entity).despawn();
        }
        for (_, vis) in self.nodes.drain() {
            commands.entity(vis.sprite_entity).despawn();
            commands.entity(vis.halo_entity).despawn();
        }
        for (_, ent) in self.nematodes.drain() {
            commands.entity(ent).despawn();
        }
    }
}

/// Colores HDR (> 1.0) para que los pulsos de nutrientes activen el Bloom nativo de Bevy.
pub fn resource_hdr_color(kind: ResourceKind) -> LinearRgba {
    match kind {
        ResourceKind::Water => LinearRgba::new(0.75, 1.75, 3.10, 1.0),    // Blanco/azul
        ResourceKind::Glucose => LinearRgba::new(3.15, 1.95, 0.32, 1.0),  // Ambar dorado
        ResourceKind::Nitrogen => LinearRgba::new(0.25, 2.75, 2.35, 1.0), // Cian
        ResourceKind::Minerals => LinearRgba::new(2.20, 0.65, 3.10, 1.0), // Violeta
    }
}

/// Construye una malla `TriangleStrip` organica sobre una curva cubica de Bezier.
pub fn build_hypha_strip_mesh(pts: [Vec2; 4], diameter: f32, length_m: f32) -> Mesh {
    const SEGMENTS: usize = 26;
    let vert_count = (SEGMENTS + 1) * 2;
    let mut positions = Vec::with_capacity(vert_count);
    let mut normals = Vec::with_capacity(vert_count);
    let mut uvs = Vec::with_capacity(vert_count);

    let base_half_w = 2.4 + diameter.clamp(0.3, 4.0) * 4.2;

    for i in 0..=SEGMENTS {
        let t = i as f32 / SEGMENTS as f32;
        let center = eval_cubic_bezier(pts, t);
        let mut tangent = eval_cubic_bezier_tangent(pts, t);
        if tangent.length_squared() < 1e-6 {
            tangent = (pts[3] - pts[0]).normalize_or_zero();
        } else {
            tangent = tangent.normalize();
        }
        let perp = Vec2::new(-tangent.y, tangent.x);

        let end_flare = ((1.0 - t * 6.0).max(0.0) + ((t - 1.0) * 6.0 + 1.0).max(0.0)).min(1.0);
        let half_w = base_half_w * (1.0 + 0.24 * end_flare * end_flare);

        let left = center + perp * half_w;
        let right = center - perp * half_w;
        let u_arc = t * length_m.max(0.2);

        positions.push([left.x, left.y, 0.0]);
        positions.push([right.x, right.y, 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_arc, 0.0]);
        uvs.push([u_arc, 1.0]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleStrip,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

pub fn sync_network_render_system(
    mut commands: Commands,
    time: Res<Time>,
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
    sprites: Res<GameSprites>,
    mut cache: ResMut<NetworkRenderCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hypha_mats: ResMut<Assets<HyphaMaterial>>,
    mut color_mats: ResMut<Assets<ColorMaterial>>,
    mut sprite_q: Query<
        (&mut Transform, &mut Sprite),
        (
            With<NodeSpriteMarker>,
            Without<NodeHaloMarker>,
            Without<NematodeSpriteMarker>,
        ),
    >,
    mut halo_tf_q: Query<
        &mut Transform,
        (
            With<NodeHaloMarker>,
            Without<NodeSpriteMarker>,
            Without<NematodeSpriteMarker>,
        ),
    >,
    mut nem_q: Query<
        &mut Transform,
        (
            With<NematodeSpriteMarker>,
            Without<NodeSpriteMarker>,
            Without<NodeHaloMarker>,
        ),
    >,
) {
    let elapsed = time.elapsed_secs();
    let unit_circle = cache
        .unit_circle
        .get_or_insert_with(|| meshes.add(Circle::new(1.0)))
        .clone();

    // 1. Sincronizar aristas (mallas TriangleStrip + uniforms WGSL)
    let mut alive_edge_ids = HashSet::with_capacity(network.edges.len());
    for edge in &network.edges {
        alive_edge_ids.insert(edge.id);

        let mut color = if edge.hibernated {
            LinearRgba::new(0.25, 0.26, 0.28, 0.85)
        } else {
            resource_hdr_color(edge.dominant)
        };
        if edge.is_calcified && !edge.hibernated {
            let mineral_sheen = LinearRgba::new(2.25, 0.90, 3.10, 1.0);
            color = LinearRgba::new(
                color.red * 0.55 + mineral_sheen.red * 0.55,
                color.green * 0.55 + mineral_sheen.green * 0.55,
                color.blue * 0.55 + mineral_sheen.blue * 0.55,
                1.0,
            );
        }

        let params = Vec4::new(
            edge.flow,
            elapsed,
            if edge.hibernated { 1.0 } else { 0.0 },
            if edge.is_calcified { 1.55 } else { 1.25 },
        );

        if let Some(vis) = cache.edges.get_mut(&edge.id) {
            if let Some(mut mat) = hypha_mats.get_mut(&vis.material) {
                mat.data.color = color;
                mat.data.params = params;
            }
            if (edge.diameter - vis.built_diameter).abs() >= 0.06 {
                let updated = build_hypha_strip_mesh(
                    edge.control_points_bezier,
                    edge.diameter,
                    edge.length,
                );
                if let Some(mut m) = meshes.get_mut(&vis.mesh) {
                    *m = updated;
                }
                vis.built_diameter = edge.diameter;
            }
        } else {
            let mesh_handle = meshes.add(build_hypha_strip_mesh(
                edge.control_points_bezier,
                edge.diameter,
                edge.length,
            ));
            let mat_handle = hypha_mats.add(HyphaMaterial {
                data: HyphaUniform { color, params },
            });
            let entity = commands
                .spawn((
                    Mesh2d(mesh_handle.clone()),
                    MeshMaterial2d(mat_handle.clone()),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                ))
                .id();
            cache.edges.insert(
                edge.id,
                EdgeVisual {
                    entity,
                    mesh: mesh_handle,
                    material: mat_handle,
                    built_diameter: edge.diameter,
                },
            );
        }
    }

    cache.edges.retain(|id, vis| {
        if alive_edge_ids.contains(id) {
            true
        } else {
            commands.entity(vis.entity).despawn();
            false
        }
    });

    // 2. Sincronizar nodos con sprites HD de agent-sprite-forge + aura HDR sutil
    let mut alive_node_ids = HashSet::with_capacity(network.nodes.len());
    for node in network.nodes.iter().flatten() {
        alive_node_ids.insert(node.id);

        let (img, size, halo_r) = node_sprite_spec(node.kind, &sprites, &soil);
        let pulse =
            1.0 + (elapsed * 2.6 + node.id as f32 * 0.9).sin() * 0.045 * (0.4 + node.pressure_visual);
        let tint = node_sprite_tint(node.kind, node.hibernated, node.valve_closed, &network, &soil);
        let halo_col = node_halo_color(node.kind, node.hibernated, node.valve_closed, &network, &soil);

        if let Some(vis) = cache.nodes.get_mut(&node.id) {
            if let Ok((mut tf, mut sp)) = sprite_q.get_mut(vis.sprite_entity) {
                tf.scale = Vec3::splat(pulse);
                sp.color = tint;
                if vis.rendered_kind != node.kind {
                    sp.image = img;
                    sp.custom_size = Some(size);
                    vis.halo_radius = halo_r;
                    vis.rendered_kind = node.kind;
                }
            }
            if let Some(mut mat) = color_mats.get_mut(&vis.halo_material) {
                mat.color = Color::LinearRgba(halo_col);
            }
            if let Ok(mut htf) = halo_tf_q.get_mut(vis.halo_entity) {
                htf.scale = Vec3::splat(vis.halo_radius * (0.95 + 0.14 * pulse));
            }
        } else {
            let sprite_entity = commands
                .spawn((
                    NodeSpriteMarker,
                    Sprite {
                        image: img,
                        color: tint,
                        custom_size: Some(size),
                        ..default()
                    },
                    Transform::from_xyz(node.pos.x, node.pos.y, 2.6),
                ))
                .id();

            let halo_mat = color_mats.add(ColorMaterial::from_color(Color::LinearRgba(halo_col)));
            let halo_entity = commands
                .spawn((
                    NodeHaloMarker,
                    Mesh2d(unit_circle.clone()),
                    MeshMaterial2d(halo_mat.clone()),
                    Transform::from_xyz(node.pos.x, node.pos.y, 2.0)
                        .with_scale(Vec3::splat(halo_r)),
                ))
                .id();

            cache.nodes.insert(
                node.id,
                NodeVisual {
                    sprite_entity,
                    halo_entity,
                    halo_material: halo_mat,
                    halo_radius: halo_r,
                    rendered_kind: node.kind,
                },
            );
        }
    }

    cache.nodes.retain(|id, vis| {
        if alive_node_ids.contains(id) {
            true
        } else {
            commands.entity(vis.sprite_entity).despawn();
            commands.entity(vis.halo_entity).despawn();
            false
        }
    });

    // 3. Sincronizar nematodos activos
    let mut alive_nem_ids = HashSet::with_capacity(network.nematodes.len());
    for nem in &network.nematodes {
        alive_nem_ids.insert(nem.id);
        let wiggle = (elapsed * 8.0 + nem.id as f32 * 1.7).sin() * 0.22;
        if let Some(&ent) = cache.nematodes.get(&nem.id) {
            if let Ok(mut tf) = nem_q.get_mut(ent) {
                tf.translation.x = nem.pos.x;
                tf.translation.y = nem.pos.y;
                tf.rotation = Quat::from_rotation_z(wiggle);
            }
        } else {
            let ent = commands
                .spawn((
                    NematodeSpriteMarker,
                    Sprite {
                        image: sprites.pest_nematode.clone(),
                        custom_size: Some(Vec2::new(38.0, 22.0)),
                        color: Color::LinearRgba(LinearRgba::new(1.25, 1.15, 1.10, 1.0)),
                        ..default()
                    },
                    Transform::from_xyz(nem.pos.x, nem.pos.y, 3.2),
                ))
                .id();
            cache.nematodes.insert(nem.id, ent);
        }
    }

    cache.nematodes.retain(|id, ent| {
        if alive_nem_ids.contains(id) {
            true
        } else {
            commands.entity(*ent).despawn();
            false
        }
    });
}

fn node_sprite_spec(
    kind: NodeKind,
    sprites: &GameSprites,
    soil: &SoilGrid,
) -> (Handle<Image>, Vec2, f32) {
    match kind {
        NodeKind::Raiz => (sprites.node_root.clone(), Vec2::new(56.0, 58.0), 25.0),
        NodeKind::Union => (sprites.node_union.clone(), Vec2::new(30.0, 30.0), 13.0),
        NodeKind::Esclerocio => (sprites.node_esclerocio.clone(), Vec2::new(46.0, 45.0), 22.0),
        NodeKind::CorazonOsmotico => (sprites.node_osmotico.clone(), Vec2::new(38.0, 54.0), 22.0),
        NodeKind::Valvula => (sprites.node_valvula.clone(), Vec2::new(38.0, 35.0), 17.0),
        NodeKind::Carnivoro => (sprites.node_carnivoro.clone(), Vec2::new(48.0, 47.0), 22.0),
        NodeKind::ArbolMadre => (sprites.mother_tree_heart.clone(), Vec2::new(96.0, 89.0), 44.0),
        NodeKind::Extractor { deposit_idx } => match soil.deposits.get(deposit_idx).map(|d| d.kind) {
            Some(DepositKind::Water) => {
                (sprites.node_extractor_w.clone(), Vec2::new(38.0, 48.0), 19.0)
            }
            Some(DepositKind::Nitrogen) | Some(DepositKind::Minerals) | None => {
                (sprites.node_extractor_n.clone(), Vec2::new(46.0, 44.0), 19.0)
            }
        },
        NodeKind::Arbol { .. } => (sprites.collar_root.clone(), Vec2::new(42.0, 42.0), 18.0),
    }
}

fn node_sprite_tint(
    kind: NodeKind,
    hibernated: bool,
    valve_closed: bool,
    network: &MycelialNetwork,
    soil: &SoilGrid,
) -> Color {
    if hibernated {
        return Color::srgba(0.45, 0.48, 0.54, 0.88);
    }
    match kind {
        NodeKind::Raiz | NodeKind::Esclerocio => {
            Color::LinearRgba(LinearRgba::new(1.18, 1.12, 1.02, 1.0))
        }
        NodeKind::CorazonOsmotico => Color::LinearRgba(LinearRgba::new(1.06, 1.18, 1.28, 1.0)),
        NodeKind::Valvula => {
            if valve_closed {
                Color::LinearRgba(LinearRgba::new(1.45, 0.65, 0.70, 1.0))
            } else {
                Color::LinearRgba(LinearRgba::new(1.12, 1.05, 1.25, 1.0))
            }
        }
        NodeKind::Carnivoro => Color::LinearRgba(LinearRgba::new(1.15, 1.22, 1.12, 1.0)),
        NodeKind::ArbolMadre => {
            let k = 0.75 + 0.55 * (network.mother_awakening / 100.0);
            Color::LinearRgba(LinearRgba::new(k * 1.12, k, k * 1.18, 1.0))
        }
        NodeKind::Arbol { tree_idx } => {
            let h = network
                .trees
                .get(tree_idx)
                .map(|t| t.canopy_health)
                .unwrap_or(0.2);
            let k = 0.65 + 0.50 * h;
            Color::LinearRgba(LinearRgba::new(k, k * 1.05, k * 0.95, 1.0))
        }
        NodeKind::Extractor { deposit_idx } => {
            if soil.deposits.get(deposit_idx).map(|d| d.kind) == Some(DepositKind::Minerals) {
                Color::LinearRgba(LinearRgba::new(1.45, 0.80, 1.65, 1.0))
            } else {
                Color::LinearRgba(LinearRgba::new(1.12, 1.18, 1.22, 1.0))
            }
        }
        NodeKind::Union => Color::LinearRgba(LinearRgba::new(1.05, 1.08, 1.10, 1.0)),
    }
}

fn node_halo_color(
    kind: NodeKind,
    hibernated: bool,
    valve_closed: bool,
    network: &MycelialNetwork,
    soil: &SoilGrid,
) -> LinearRgba {
    if hibernated {
        return LinearRgba::new(0.0, 0.0, 0.0, 0.0);
    }
    match kind {
        NodeKind::Raiz => LinearRgba::new(2.20, 1.45, 0.38, 0.36),
        NodeKind::Esclerocio => LinearRgba::new(2.40, 1.55, 0.28, 0.32),
        NodeKind::CorazonOsmotico => LinearRgba::new(0.45, 1.65, 2.85, 0.36),
        NodeKind::Valvula => {
            if valve_closed {
                LinearRgba::new(2.35, 0.45, 0.45, 0.38)
            } else {
                LinearRgba::new(1.55, 0.70, 2.45, 0.28)
            }
        }
        NodeKind::Carnivoro => LinearRgba::new(0.55, 2.15, 1.25, 0.30),
        NodeKind::ArbolMadre => {
            let a = network.mother_awakening / 100.0;
            LinearRgba::new(1.60 + 1.40 * a, 0.95 + 0.90 * a, 2.20 + 0.80 * a, 0.25 + 0.25 * a)
        }
        NodeKind::Union => LinearRgba::new(0.75, 1.30, 1.45, 0.24),
        NodeKind::Extractor { deposit_idx } => match soil.deposits.get(deposit_idx).map(|d| d.kind) {
            Some(DepositKind::Water) => LinearRgba::new(0.45, 1.45, 2.65, 0.34),
            Some(DepositKind::Nitrogen) => LinearRgba::new(0.25, 2.35, 1.85, 0.34),
            Some(DepositKind::Minerals) => LinearRgba::new(2.15, 0.65, 2.95, 0.36),
            None => LinearRgba::new(0.80, 0.85, 0.95, 0.20),
        },
        NodeKind::Arbol { tree_idx } => {
            let h = network
                .trees
                .get(tree_idx)
                .map(|t| t.canopy_health)
                .unwrap_or(0.2);
            LinearRgba::new(0.45 + 1.10 * h, 0.50 + 1.45 * h, 0.25 + 0.25 * h, 0.16 + 0.20 * h)
        }
    }
}
