use bevy::prelude::*;

use crate::balance::Balance;
use crate::genetics::GeneticsState;
use crate::network::{MycelialNetwork, NodeKind};
use crate::save::MilestonesState;
use crate::soil::{DepositKind, SoilGrid, eval_cubic_bezier};

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub world_pos: Vec2,
    pub text: String,
    pub color: [u8; 3],
    pub age: f32,
    pub lifetime: f32,
}

#[derive(Resource, Default)]
pub struct FloatingTextQueue {
    pub items: Vec<FloatingText>,
}

impl FloatingTextQueue {
    pub fn push(&mut self, world_pos: Vec2, text: impl Into<String>, color: [u8; 3]) {
        if self.items.len() >= 24 {
            self.items.remove(0);
        }
        self.items.push(FloatingText {
            world_pos,
            text: text.into(),
            color,
            age: 0.0,
            lifetime: 1.55,
        });
    }
}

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
    mut float_texts: ResMut<FloatingTextQueue>,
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
    for item in &mut float_texts.items {
        item.age += dt;
        item.world_pos.y += 26.0 * dt;
    }
    float_texts.items.retain(|i| i.age < i.lifetime);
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

/// Anillos visuales de llenado, beacons iniciales, alertas de sobrepresion y barras con Alt.
pub fn draw_organ_and_deposit_overlays_system(
    mut gizmos: Gizmos,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    network: Res<MycelialNetwork>,
    soil: Res<SoilGrid>,
    balance: Res<Balance>,
    genetics: Res<GeneticsState>,
    milestones: Res<MilestonesState>,
) {
    let show_deposits = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    let t = time.elapsed_secs();
    let pulse = (t * 3.4).sin() * 3.0;

    let esclerocio_cap = (balance.extraction.node_capacity_w
        + balance.extraction.node_capacity_n
        + balance.extraction.node_capacity_c
        + balance.extraction.node_capacity_m)
        * balance.organs.esclerocio_cap_mult
        * genetics.esclerocio_cap_mult();

    let carn_r = balance.organs.carnivoro_radius_px * genetics.carnivoro_radius_mult();

    for node in network.nodes.iter().flatten() {
        match node.kind {
            NodeKind::Esclerocio => {
                let fill = ((node.stock.w + node.stock.n + node.stock.c + node.stock.m)
                    / esclerocio_cap.max(1.0))
                .clamp(0.0, 1.0);
                let angle = fill * std::f32::consts::TAU;
                gizmos.arc_2d(
                    Isometry2d::from_translation(node.pos),
                    angle,
                    27.0,
                    Color::LinearRgba(LinearRgba::new(2.3, 1.65, 0.35, 0.90)),
                );
            }
            NodeKind::ArbolMadre => {
                let frac = (network.mother_awakening / 100.0).clamp(0.0, 1.0);
                if frac > 0.01 {
                    gizmos.arc_2d(
                        Isometry2d::from_translation(node.pos),
                        frac * std::f32::consts::TAU,
                        50.0,
                        Color::LinearRgba(LinearRgba::new(2.6, 1.8, 2.8, 0.95)),
                    );
                }
                if frac >= 0.999 {
                    gizmos.circle_2d(
                        Isometry2d::from_translation(node.pos),
                        58.0 + pulse * 1.4,
                        Color::LinearRgba(LinearRgba::new(2.9, 2.2, 1.1, 0.85)),
                    );
                } else {
                    let aura_rot = t * 0.7;
                    gizmos.arc_2d(
                        Isometry2d::new(node.pos, Rot2::radians(aura_rot)),
                        1.4,
                        56.0 + pulse * 0.6,
                        Color::LinearRgba(LinearRgba::new(1.5, 0.9, 2.2, 0.35 + 0.4 * frac)),
                    );
                }
            }
            NodeKind::Carnivoro if !network.nematodes.is_empty() => {
                gizmos.circle_2d(
                    Isometry2d::from_translation(node.pos),
                    carn_r,
                    Color::srgba(0.25, 0.85, 0.55, 0.22),
                );
            }
            _ => {}
        }
    }

    // Alerta visual de sobrepresion en aristas sin calcificar antes de que rompan en plaga
    let leak_thresh = balance.pests.leak_threshold.max(0.1);
    for edge in &network.edges {
        if !edge.hibernated && !edge.is_calcified && edge.leak_accum > 0.25 {
            let warn = (edge.leak_accum / leak_thresh).clamp(0.0, 1.0);
            let mid = eval_cubic_bezier(edge.control_points_bezier, 0.5);
            gizmos.circle_2d(
                Isometry2d::from_translation(mid),
                8.0 + 7.0 * warn + pulse * 0.5,
                Color::LinearRgba(LinearRgba::new(2.5, 0.85 + 0.5 * (1.0 - warn), 0.3, 0.75)),
            );
        }
    }

    // Arcos sutiles de brujula botánica en depositos iniciales hasta completar Hito 1
    if !milestones.extracted_w_and_n {
        for idx in 0..2usize {
            let connected = network.nodes.iter().flatten().any(|n| {
                matches!(n.kind, NodeKind::Extractor { deposit_idx } if deposit_idx == idx)
            });
            if !connected && let Some(dep) = soil.deposits.get(idx) {
                let col = match dep.kind {
                    DepositKind::Water => Color::srgba(0.68, 0.80, 0.86, 0.46),
                    DepositKind::Nitrogen => Color::srgba(0.84, 0.76, 0.54, 0.46),
                    DepositKind::Minerals => Color::srgba(0.76, 0.66, 0.82, 0.46),
                };
                for k in 0..4 {
                    let ang = t * 0.35 + k as f32 * std::f32::consts::FRAC_PI_2;
                    gizmos.arc_2d(
                        Isometry2d::new(dep.pos, Rot2::radians(ang)),
                        0.72,
                        dep.radius + 7.0 + pulse * 0.7,
                        col,
                    );
                }
            }
        }
    }

    if show_deposits {
        for dep in &soil.deposits {
            let r = dep.ratio();
            let col = match dep.kind {
                DepositKind::Water => Color::srgb(0.42, 0.78, 1.0),
                DepositKind::Nitrogen => Color::srgb(0.28, 0.92, 0.82),
                DepositKind::Minerals => Color::srgb(0.82, 0.45, 0.98),
            };
            let w = 48.0;
            let base = dep.pos + Vec2::new(-w * 0.5, dep.radius + 10.0);
            gizmos.line_2d(base, base + Vec2::new(w, 0.0), Color::srgba(0.1, 0.15, 0.2, 0.85));
            gizmos.line_2d(base, base + Vec2::new(w * r, 0.0), col);
        }
    }
}
