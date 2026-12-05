use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::balance::Balance;
use crate::soil::{BASE_SURFACE_Y, WORLD_W, hash_u32, surface_y_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn next(self) -> Self {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Season::Spring => "Primavera",
            Season::Summer => "Verano",
            Season::Autumn => "Otono",
            Season::Winter => "Invierno",
        }
    }

    pub fn short_hint(self) -> &'static str {
        match self {
            Season::Spring => "Lluvia (+W)",
            Season::Summer => "Pico solar (+C, evap.)",
            Season::Autumn => "Hojarasca (+N x2.5)",
            Season::Winter => "Dormancia (C -> 0)",
        }
    }

    pub fn c_max_multiplier(self, b: &Balance) -> f32 {
        match self {
            Season::Spring => 1.0,
            Season::Summer => b.seasons.summer_c_max_mult,
            Season::Autumn => b.seasons.autumn_c_max_mult,
            Season::Winter => b.seasons.winter_c_max_mult,
        }
    }

    pub fn litter_multiplier(self, b: &Balance) -> f32 {
        match self {
            Season::Spring => 1.0,
            Season::Summer => 0.85,
            Season::Autumn => b.seasons.autumn_litter_mult,
            Season::Winter => 0.10,
        }
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonState {
    pub current: Season,
    pub timer: f32,
    pub duration_secs: f32,
    pub year: u32,
    pub winter_flow_sum: f32,
    pub winter_samples: u32,
    pub last_winter_avg_flow: f32,
    pub winters_survived: u32,
    #[serde(skip)]
    pub just_changed: Option<Season>,
}

impl Default for SeasonState {
    fn default() -> Self {
        Self {
            current: Season::Spring,
            timer: 0.0,
            duration_secs: 36.0,
            year: 1,
            winter_flow_sum: 0.0,
            winter_samples: 0,
            last_winter_avg_flow: 0.0,
            winters_survived: 0,
            just_changed: None,
        }
    }
}

impl SeasonState {
    pub fn from_balance(balance: &Balance) -> Self {
        Self {
            duration_secs: balance.seasons.duration_secs.max(10.0),
            ..Default::default()
        }
    }

    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 1e-4 {
            0.0
        } else {
            (self.timer / self.duration_secs).clamp(0.0, 1.0)
        }
    }

    pub fn advance(&mut self, dt: f32, current_network_flow: f32, active_edges: usize) {
        self.just_changed = None;
        if self.current == Season::Winter {
            self.winter_flow_sum += current_network_flow;
            self.winter_samples += 1;
        }

        self.timer += dt;
        if self.timer >= self.duration_secs {
            self.timer -= self.duration_secs;
            let prev = self.current;
            let next = prev.next();
            if prev == Season::Winter {
                if self.winter_samples > 0 {
                    self.last_winter_avg_flow =
                        self.winter_flow_sum / self.winter_samples as f32;
                }
                if active_edges > 0 {
                    self.winters_survived += 1;
                }
                self.winter_flow_sum = 0.0;
                self.winter_samples = 0;
                self.year += 1;
            }
            self.current = next;
            self.just_changed = Some(next);
        }
    }
}

#[derive(Component)]
pub struct WeatherParticle {
    pub x: f32,
    pub y: f32,
    pub speed_y: f32,
    pub drift: f32,
    pub phase: f32,
}

pub fn setup_weather_system(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let half_w = WORLD_W * 0.46;

    for i in 0..48u32 {
        let rx = (hash_u32(i * 401 + 3) as f32 / u32::MAX as f32) * (half_w * 2.0) - half_w;
        let ry = BASE_SURFACE_Y + 20.0 + (hash_u32(i * 617 + 19) as f32 / u32::MAX as f32) * 380.0;
        let speed_y = 65.0 + (hash_u32(i * 809 + 7) as f32 / u32::MAX as f32) * 85.0;
        let drift = (hash_u32(i * 971) as f32 / u32::MAX as f32 - 0.5) * 32.0;
        let phase = (hash_u32(i * 311) as f32 / u32::MAX as f32) * std::f32::consts::TAU;

        let mat = materials.add(ColorMaterial::from_color(Color::srgba(0.45, 0.72, 1.0, 0.55)));
        commands.spawn((
            WeatherParticle {
                x: rx,
                y: ry,
                speed_y,
                drift,
                phase,
            },
            Mesh2d(quad.clone()),
            MeshMaterial2d(mat),
            Transform::from_xyz(rx, ry, -0.4),
        ));
    }
}

pub fn update_weather_system(
    time: Res<Time>,
    season: Res<SeasonState>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut q: Query<(&mut WeatherParticle, &mut Transform, &MeshMaterial2d<ColorMaterial>)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let half_w = WORLD_W * 0.46;

    for (mut p, mut tf, mat_handle) in &mut q {
        match season.current {
            Season::Spring => {
                // Lluvia ligera diagonal
                p.y -= p.speed_y * 2.4 * dt;
                p.x -= 48.0 * dt;
                tf.scale = Vec3::new(1.6, 12.0, 1.0);
                tf.rotation = Quat::from_rotation_z(-0.22);
                if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
                    mat.color = Color::srgba(0.42, 0.75, 1.0, 0.48);
                }
            }
            Season::Summer => {
                // Polen calido flotando suave
                p.y -= p.speed_y * 0.16 * dt;
                p.x += (t * 0.9 + p.phase).sin() * 18.0 * dt;
                tf.scale = Vec3::new(2.8, 2.8, 1.0);
                tf.rotation = Quat::IDENTITY;
                if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
                    mat.color = Color::LinearRgba(LinearRgba::new(1.55, 1.25, 0.35, 0.52));
                }
            }
            Season::Autumn => {
                // Hojas ambar/ocres cayendo en zig-zag
                p.y -= p.speed_y * 0.65 * dt;
                p.x += (t * 2.2 + p.phase).sin() * 44.0 * dt + p.drift * 0.4 * dt;
                tf.scale = Vec3::new(5.5, 3.0, 1.0);
                tf.rotation = Quat::from_rotation_z((t * 3.0 + p.phase).sin() * 0.8);
                if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
                    mat.color = Color::srgba(0.92, 0.52, 0.18, 0.82);
                }
            }
            Season::Winter => {
                // Nieve suave
                p.y -= p.speed_y * 0.52 * dt;
                p.x += (t * 1.4 + p.phase).cos() * 24.0 * dt;
                tf.scale = Vec3::new(4.0, 4.0, 1.0);
                tf.rotation = Quat::IDENTITY;
                if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
                    mat.color = Color::srgba(0.92, 0.96, 1.0, 0.75);
                }
            }
        }

        if p.x < -half_w {
            p.x += half_w * 2.0;
        } else if p.x > half_w {
            p.x -= half_w * 2.0;
        }
        let ground = surface_y_at(p.x);
        if p.y < ground + 4.0 {
            p.y = BASE_SURFACE_Y + 380.0;
        }

        tf.translation.x = p.x;
        tf.translation.y = p.y;
    }
}
