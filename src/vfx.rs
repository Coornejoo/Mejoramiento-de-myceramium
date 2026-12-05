use bevy::prelude::*;

use crate::balance::Balance;
use crate::network::{MycelialNetwork, NodeKind};
use crate::soil::SoilGrid;

#[derive(Debug, Clone)]
pub struct PendingBurst {
    pub pos: Vec2,
    pub color: LinearRgba,
    pub count: usize,
    pub speed: f32,
}

#[derive(Resource, Default)]
pub struct ParticleQueue {
    pub pending: Vec<PendingBurst>,
    seed: u32,
}

impl ParticleQueue {
    pub fn spawn_burst(&mut self, pos: Vec2, color: LinearRgba, count: usize, speed: f32) {
        self.pending.push(PendingBurst {
            pos,
            color,
            count,
            speed,
        });
    }

    fn next_unit(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (u32::MAX >> 8) as f32
    }
}

#[derive(Component)]
pub struct BurstParticle {
    pub vel: Vec2,
    pub age: f32,
    pub lifetime: f32,
    pub base_color: LinearRgba,
    pub base_scale: f32,
}

#[derive(Resource, Default)]
pub struct ParticleAssets {
    circle: Option<Handle<Mesh>>,
}

pub fn update_burst_particles_system(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut queue: ResMut<ParticleQueue>,
    mut assets: ResMut<ParticleAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut particles_q: Query<(
        Entity,
        &mut BurstParticle,
        &mut Transform,
        &MeshMaterial2d<ColorMaterial>,
    )>,
) {
    let dt = time.delta_secs();
    let circle = assets
        .circle
        .get_or_insert_with(|| meshes.add(Circle::new(1.0)))
        .clone();

    let pending = std::mem::take(&mut queue.pending);
    for burst in pending {
        for i in 0..burst.count {
            let angle = (i as f32 / burst.count.max(1) as f32) * std::f32::consts::TAU
                + queue.next_unit() * 0.6;
            let spd = burst.speed * (0.55 + queue.next_unit() * 0.85);
            let vel = Vec2::from_angle(angle) * spd;
            let scale = 2.6 + queue.next_unit() * 2.8;
            let lifetime = 0.42 + queue.next_unit() * 0.35;

            let mat = materials.add(ColorMaterial::from_color(Color::LinearRgba(burst.color)));
            commands.spawn((
                BurstParticle {
                    vel,
                    age: 0.0,
                    lifetime,
                    base_color: burst.color,
                    base_scale: scale,
                },
                Mesh2d(circle.clone()),
                MeshMaterial2d(mat),
                Transform::from_xyz(burst.pos.x, burst.pos.y, 4.0)
                    .with_scale(Vec3::splat(scale)),
            ));
        }
    }

    for (entity, mut p, mut tf, mat_handle) in &mut particles_q {
        p.age += dt;
        if p.age >= p.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let u = (p.age / p.lifetime).clamp(0.0, 1.0);
        tf.translation.x += p.vel.x * dt;
        tf.translation.y += p.vel.y * dt;
        p.vel *= (1.0 - 2.8 * dt).max(0.0);
        tf.scale = Vec3::splat(p.base_scale * (1.0 - u * 0.7));

        if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
            let mut c = p.base_color;
            c.alpha *= 1.0 - u;
            mat.color = Color::LinearRgba(c);
        }
    }
}

/// Anillos visuales de llenado en Bulbos Esclerocios y barras de capacidad de depositos (con Alt).
pub fn draw_organ_and_deposit_overlays_system(
    mut gizmos: Gizmos,
    keys: Res<ButtonInput<KeyCode>>,
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
    balance: Res<Balance>,
) {
    let show_deposits = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);

    let esclerocio_cap = (balance.extraction.node_capacity_w
        + balance.extraction.node_capacity_n
        + balance.extraction.node_capacity_c)
        * balance.organs.esclerocio_cap_mult;

    for node in network.nodes.iter().flatten() {
        if node.kind == NodeKind::Esclerocio {
            let fill = ((node.stock.w + node.stock.n + node.stock.c) / esclerocio_cap.max(1.0))
                .clamp(0.0, 1.0);
            let angle = fill * std::f32::consts::TAU;
            gizmos.arc_2d(
                Isometry2d::from_translation(node.pos),
                angle,
                27.0,
                Color::LinearRgba(LinearRgba::new(2.3, 1.65, 0.35, 0.90)),
            );
        }
    }

    if show_deposits {
        for dep in &soil.deposits {
            let r = dep.ratio();
            let col = match dep.kind {
                crate::soil::DepositKind::Water => Color::srgb(0.42, 0.78, 1.0),
                crate::soil::DepositKind::Nitrogen => Color::srgb(0.28, 0.92, 0.82),
            };
            let w = 48.0;
            let base = dep.pos + Vec2::new(-w * 0.5, dep.radius + 10.0);
            gizmos.line_2d(base, base + Vec2::new(w, 0.0), Color::srgba(0.1, 0.15, 0.2, 0.85));
            gizmos.line_2d(base, base + Vec2::new(w * r, 0.0), col);
        }
    }
}
