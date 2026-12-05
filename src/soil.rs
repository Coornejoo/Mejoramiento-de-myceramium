use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, TextureFormatPixelInfo},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::render::GameSprites;

pub const GRID_W: usize = 150;
pub const GRID_H: usize = 112;
pub const CELL_SIZE: f32 = 16.0;
pub const WORLD_W: f32 = GRID_W as f32 * CELL_SIZE; // 2400 px
pub const WORLD_H: f32 = GRID_H as f32 * CELL_SIZE; // 1792 px (~1800 px)

/// Coordenada base de la linea de superficie (deja ~360 px de cielo arriba para los arboles).
pub const BASE_SURFACE_Y: f32 = 532.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stratum {
    Air,
    Humus,
    Arcilla,
    Caliza,
}

impl Stratum {
    pub fn hardness(self) -> f32 {
        match self {
            Stratum::Air => 0.0,
            Stratum::Humus => 1.0,
            Stratum::Arcilla => 1.65,
            Stratum::Caliza => 2.40,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Stratum::Air => "Superficie",
            Stratum::Humus => "Humus",
            Stratum::Arcilla => "Arcilla",
            Stratum::Caliza => "Caliza",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositKind {
    Water,
    Nitrogen,
    Minerals,
}

impl DepositKind {
    pub fn symbol(self) -> &'static str {
        match self {
            DepositKind::Water => "W",
            DepositKind::Nitrogen => "N",
            DepositKind::Minerals => "M",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DepositKind::Water => "Acuifero (W)",
            DepositKind::Nitrogen => "Veta de Nitrogeno (N)",
            DepositKind::Minerals => "Veta de Minerales (M)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Deposit {
    pub kind: DepositKind,
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
    pub initial: f32,
    pub last_rendered_ratio: f32,
}

impl Deposit {
    pub fn ratio(&self) -> f32 {
        if self.initial <= 0.0 {
            0.0
        } else {
            (self.remaining / self.initial).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoilCell {
    pub stratum: Stratum,
    pub hardness: f32,
    pub moisture: f32,
    pub ph: f32,
    pub is_rock: bool,
    #[allow(dead_code)]
    pub deposit_idx: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathBlockReason {
    HardRock,
    AboveSurface,
    TooShort,
    TooLong,
    OutOfBounds,
}

#[derive(Debug, Clone, Copy)]
pub struct PathCheck {
    pub valid: bool,
    pub block_reason: Option<PathBlockReason>,
    pub length_px: f32,
    pub weighted_hardness_meters: f32,
}

#[derive(Resource)]
pub struct SoilGrid {
    pub seed: u64,
    pub cells: Vec<SoilCell>,
    pub deposits: Vec<Deposit>,
    pub texture_dirty: bool,
    pub sprites_dirty: bool,
}

#[derive(Resource)]
pub struct SoilTextureHandle(pub Handle<Image>);

#[derive(Component)]
pub struct SoilBackdrop;

#[derive(Component)]
pub struct DepositSprite {
    pub deposit_idx: usize,
    pub base_size: Vec2,
}

#[derive(Component)]
pub struct RockBoulderSprite;

#[derive(Component)]
pub struct SoilPropSprite;

/// Posiciones canonicas de la Raiz inicial y los 2 arboles en superficie.
pub fn root_start_pos() -> Vec2 {
    Vec2::new(0.0, surface_y_at(0.0) - 165.0)
}

pub fn tree_positions() -> [Vec2; 2] {
    let x0 = -280.0;
    let x1 = 380.0;
    [
        Vec2::new(x0, surface_y_at(x0) - 14.0),
        Vec2::new(x1, surface_y_at(x1) - 14.0),
    ]
}

/// Posicion de la Raiz del Arbol Madre en las profundidades de Caliza.
pub fn mother_tree_pos() -> Vec2 {
    Vec2::new(0.0, -730.0)
}

/// Curva organica de la superficie del bosque (x en [-1200, 1200]).
pub fn surface_y_at(x: f32) -> f32 {
    BASE_SURFACE_Y
        + (x * 0.0042).sin() * 16.0
        + (x * 0.0115 + 1.2).cos() * 7.0
        + (x * 0.0019 - 0.5).sin() * 12.0
}

/// Evalua una curva cubica de Bezier en t in [0, 1].
pub fn eval_cubic_bezier(pts: [Vec2; 4], t: f32) -> Vec2 {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    pts[0] * uuu + pts[1] * (3.0 * uu * t) + pts[2] * (3.0 * u * tt) + pts[3] * ttt
}

/// Derivada de una curva cubica de Bezier en t in [0, 1].
pub fn eval_cubic_bezier_tangent(pts: [Vec2; 4], t: f32) -> Vec2 {
    let u = 1.0 - t;
    (pts[1] - pts[0]) * (3.0 * u * u)
        + (pts[2] - pts[1]) * (6.0 * u * t)
        + (pts[3] - pts[2]) * (3.0 * t * t)
}

/// Genera puntos de control organicos y deterministas para una hifa entre `a` y `b`.
pub fn organic_bezier_points(a: Vec2, b: Vec2, seed: u32) -> [Vec2; 4] {
    let delta = b - a;
    let dist = delta.length().max(1.0);
    let dir = delta / dist;
    let perp = Vec2::new(-dir.y, dir.x);

    let s1 = (hash_u32(seed ^ 0x9E37_79B9) as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let s2 = (hash_u32(seed.wrapping_mul(0x85EB_CA6B)) as f32 / u32::MAX as f32) * 2.0 - 1.0;

    let bend = (dist * 0.14).clamp(8.0, 44.0);
    let p1 = a + dir * (dist * 0.33) + perp * (s1 * bend);
    let p2 = a + dir * (dist * 0.67) + perp * (s2 * bend * 0.85);
    [a, p1, p2, b]
}

#[inline]
fn soil_seed_mix(seed: u64) -> u32 {
    if seed == 1 {
        0
    } else {
        hash_u32((seed as u32).wrapping_mul(0x9E37_79B9) ^ ((seed >> 32) as u32))
    }
}

impl SoilGrid {
    pub fn generate() -> Self {
        Self::generate_with_seed(1)
    }

    pub fn generate_with_seed(seed: u64) -> Self {
        let seed_mix = soil_seed_mix(seed);
        let mother_pos = mother_tree_pos();

        let mut deposits = vec![
            // Humus (accesibles al inicio)
            Deposit {
                kind: DepositKind::Water,
                pos: Vec2::new(-205.0, 265.0),
                radius: 44.0,
                remaining: 340.0,
                initial: 340.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Nitrogen,
                pos: Vec2::new(175.0, 255.0),
                radius: 42.0,
                remaining: 280.0,
                initial: 280.0,
                last_rendered_ratio: 1.0,
            },
            // Arcilla (estrato medio)
            Deposit {
                kind: DepositKind::Nitrogen,
                pos: Vec2::new(-490.0, 15.0),
                radius: 50.0,
                remaining: 520.0,
                initial: 520.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Water,
                pos: Vec2::new(55.0, -55.0),
                radius: 54.0,
                remaining: 680.0,
                initial: 680.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Nitrogen,
                pos: Vec2::new(515.0, 45.0),
                radius: 48.0,
                remaining: 540.0,
                initial: 540.0,
                last_rendered_ratio: 1.0,
            },
            // Caliza (estrato profundo de alto rendimiento)
            Deposit {
                kind: DepositKind::Water,
                pos: Vec2::new(-640.0, -455.0),
                radius: 62.0,
                remaining: 1150.0,
                initial: 1150.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Nitrogen,
                pos: Vec2::new(-45.0, -525.0),
                radius: 58.0,
                remaining: 980.0,
                initial: 980.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Water,
                pos: Vec2::new(625.0, -470.0),
                radius: 60.0,
                remaining: 1100.0,
                initial: 1100.0,
                last_rendered_ratio: 1.0,
            },
            // Vetas de Minerales (M) en Arcilla baja y Caliza
            Deposit {
                kind: DepositKind::Minerals,
                pos: Vec2::new(-320.0, -250.0),
                radius: 48.0,
                remaining: 420.0,
                initial: 420.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Minerals,
                pos: Vec2::new(290.0, -310.0),
                radius: 50.0,
                remaining: 460.0,
                initial: 460.0,
                last_rendered_ratio: 1.0,
            },
            Deposit {
                kind: DepositKind::Minerals,
                pos: Vec2::new(-210.0, -640.0),
                radius: 54.0,
                remaining: 650.0,
                initial: 650.0,
                last_rendered_ratio: 1.0,
            },
        ];

        if seed != 1 {
            for (i, dep) in deposits.iter_mut().enumerate() {
                let h1 = hash_u32(seed_mix ^ (i as u32).wrapping_mul(7919));
                let h2 = hash_u32(h1 ^ 0xA5A5_5A5A);
                let ux = (h1 as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let uy = (h2 as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let (max_dx, max_dy) = if i < 2 {
                    (45.0, 24.0)
                } else {
                    (115.0, 52.0)
                };
                let mut pos = Vec2::new(
                    (dep.pos.x + ux * max_dx).clamp(-980.0, 980.0),
                    (dep.pos.y + uy * max_dy).clamp(-680.0, 320.0),
                );
                let delta = pos - mother_pos;
                let d_mom = delta.length();
                if d_mom < 125.0 {
                    let dir = if d_mom > 1e-3 { delta / d_mom } else { Vec2::X };
                    pos = mother_pos + dir * 125.0;
                }
                dep.pos = pos;
            }
        }

        let root_pos = root_start_pos();
        let trees = tree_positions();

        let mut cells = Vec::with_capacity(GRID_W * GRID_H);
        for gy in 0..GRID_H {
            for gx in 0..GRID_W {
                let pos = Self::cell_center(gx, gy);
                let surf = surface_y_at(pos.x);
                let depth_px = surf - pos.y;

                if depth_px < 0.0 {
                    cells.push(SoilCell {
                        stratum: Stratum::Air,
                        hardness: 0.0,
                        moisture: 0.0,
                        ph: 7.0,
                        is_rock: false,
                        deposit_idx: None,
                    });
                    continue;
                }

                // Fronteras onduladas de estratos mediante ruido determinista
                let boundary_wave_1 = fbm_2d(pos.x * 0.0035, 1.7, 101u32.wrapping_add(seed_mix)) * 70.0;
                let boundary_wave_2 = fbm_2d(pos.x * 0.0032, 8.3, 202u32.wrapping_add(seed_mix)) * 90.0;
                let clay_start = 340.0 + boundary_wave_1;
                let lime_start = 840.0 + boundary_wave_2;

                let stratum = if depth_px < clay_start {
                    Stratum::Humus
                } else if depth_px < lime_start {
                    Stratum::Arcilla
                } else {
                    Stratum::Caliza
                };

                let moisture_noise = fbm_2d(pos.x * 0.005, pos.y * 0.005, 303u32.wrapping_add(seed_mix));
                let ph_noise = fbm_2d(pos.x * 0.004, pos.y * 0.004, 404u32.wrapping_add(seed_mix));
                let base_ph = match stratum {
                    Stratum::Humus => 5.9,
                    Stratum::Arcilla => 6.6,
                    Stratum::Caliza => 7.7,
                    Stratum::Air => 7.0,
                };

                // Generacion determinista de rocas obstaculo (mas densas en Arcilla y Caliza)
                let rock_noise = fbm_2d(pos.x * 0.011, pos.y * 0.014, 505u32.wrapping_add(seed_mix));
                let rock_threshold = match stratum {
                    Stratum::Air => 9.9,
                    Stratum::Humus => 0.77,
                    Stratum::Arcilla => 0.67,
                    Stratum::Caliza => 0.61,
                };
                let mut is_rock = depth_px > 52.0 && rock_noise > rock_threshold;

                // Despejar corredores seguros alrededor de Raiz, Arboles y Depositos
                let mut deposit_idx = None;
                for (i, dep) in deposits.iter().enumerate() {
                    let d = pos.distance(dep.pos);
                    if d <= dep.radius {
                        deposit_idx = Some(i);
                        is_rock = false;
                    } else if d <= dep.radius + 46.0 {
                        is_rock = false;
                    }
                }
                if pos.distance(root_pos) < 115.0
                    || pos.distance(trees[0]) < 110.0
                    || pos.distance(trees[1]) < 110.0
                {
                    is_rock = false;
                }
                // Corredor limpio entre raiz y arbol joven inicial
                if dist_to_segment(pos, root_pos, trees[0]) < 42.0 {
                    is_rock = false;
                }
                // Santuario del Arbol Madre: camara limpia en centro, barrera parcial de roca
                // y una fisura natural alternando flanco segun la semilla
                let d_mother = pos.distance(mother_pos);
                if d_mother < 68.0 {
                    is_rock = false;
                } else if d_mother >= 74.0 && d_mother <= 132.0 {
                    let right_side = seed % 2 == 1;
                    let on_fissure_side = if right_side {
                        pos.x > mother_pos.x + 52.0
                    } else {
                        pos.x < mother_pos.x - 52.0
                    };
                    let in_fissure =
                        on_fissure_side && (pos.y - (mother_pos.y + 30.0)).abs() < 42.0;
                    if in_fissure {
                        is_rock = false;
                    } else if pos.y > mother_pos.y - 45.0 {
                        is_rock = true;
                    }
                }

                let hardness = if is_rock {
                    10.0
                } else {
                    stratum.hardness()
                };

                cells.push(SoilCell {
                    stratum,
                    hardness,
                    moisture: (0.35 + 0.5 * moisture_noise).clamp(0.05, 1.0),
                    ph: (base_ph + (ph_noise - 0.5) * 1.1).clamp(4.5, 8.8),
                    is_rock,
                    deposit_idx,
                });
            }
        }

        Self {
            seed,
            cells,
            deposits,
            texture_dirty: true,
            sprites_dirty: false,
        }
    }

    #[inline]
    pub fn cell_center(gx: usize, gy: usize) -> Vec2 {
        let x = -WORLD_W * 0.5 + (gx as f32 + 0.5) * CELL_SIZE;
        let y = WORLD_H * 0.5 - (gy as f32 + 0.5) * CELL_SIZE;
        Vec2::new(x, y)
    }

    #[inline]
    pub fn world_to_cell(pos: Vec2) -> Option<(usize, usize)> {
        let fx = (pos.x + WORLD_W * 0.5) / CELL_SIZE;
        let fy = (WORLD_H * 0.5 - pos.y) / CELL_SIZE;
        if fx < 0.0 || fy < 0.0 {
            return None;
        }
        let gx = fx as usize;
        let gy = fy as usize;
        if gx < GRID_W && gy < GRID_H {
            Some((gx, gy))
        } else {
            None
        }
    }

    #[inline]
    pub fn cell_at(&self, pos: Vec2) -> Option<&SoilCell> {
        let (gx, gy) = Self::world_to_cell(pos)?;
        Some(&self.cells[gy * GRID_W + gx])
    }

    /// Devuelve el indice del deposito si `pos` cae dentro de su radio (+ margen de iman).
    /// Incluso agotado (0) sigue siendo conectable para aprovechar el goteo renovable (15%).
    pub fn deposit_at(&self, pos: Vec2) -> Option<usize> {
        self.deposits
            .iter()
            .enumerate()
            .find_map(|(i, d)| (pos.distance(d.pos) <= d.radius + 10.0).then_some(i))
    }

    /// Extrae recurso de un deposito con goteo minimo renovable estilo Factorio al agotarse.
    pub fn extract_from_deposit(
        &mut self,
        deposit_idx: usize,
        amount: f32,
        min_trickle_ratio: f32,
    ) -> (DepositKind, f32) {
        let Some(dep) = self.deposits.get_mut(deposit_idx) else {
            return (DepositKind::Water, 0.0);
        };
        let amount = amount.max(0.0);
        let finite_taken = amount.min(dep.remaining);
        dep.remaining = (dep.remaining - finite_taken).max(0.0);

        let trickle_floor = amount * min_trickle_ratio.clamp(0.0, 1.0);
        let delivered = finite_taken.max(trickle_floor);

        let new_ratio = dep.ratio();
        if (dep.last_rendered_ratio - new_ratio).abs() >= 0.025
            || (new_ratio <= 0.001 && dep.last_rendered_ratio > 0.0)
        {
            dep.last_rendered_ratio = new_ratio;
            self.texture_dirty = true;
        }
        (dep.kind, delivered)
    }

    /// Recarga lentamente la veta de Nitrogeno superficial mas cercana con hojarasca organica.
    pub fn recharge_nearest_nitrogen_deposit(&mut self, tree_x: f32, amount: f32) {
        if amount <= 0.0 {
            return;
        }
        let target = self
            .deposits
            .iter()
            .enumerate()
            .filter(|(_, d)| d.kind == DepositKind::Nitrogen && d.remaining < d.initial)
            .min_by(|(_, a), (_, b)| {
                // Prioriza vetas cercanas al arbol y poco profundas
                let score_a = (a.pos.x - tree_x).abs() + (BASE_SURFACE_Y - a.pos.y).max(0.0) * 0.7;
                let score_b = (b.pos.x - tree_x).abs() + (BASE_SURFACE_Y - b.pos.y).max(0.0) * 0.7;
                score_a.total_cmp(&score_b)
            })
            .map(|(i, _)| i);

        if let Some(idx) = target {
            let dep = &mut self.deposits[idx];
            dep.remaining = (dep.remaining + amount).min(dep.initial);
            let new_ratio = dep.ratio();
            if (dep.last_rendered_ratio - new_ratio).abs() >= 0.025 {
                dep.last_rendered_ratio = new_ratio;
                self.texture_dirty = true;
            }
        }
    }

    /// Recarga lenta de acuiferos superficiales de Agua durante la lluvia de Primavera.
    pub fn recharge_shallow_water_deposits(&mut self, amount_each: f32) {
        if amount_each <= 0.0 {
            return;
        }
        for dep in &mut self.deposits {
            if dep.kind == DepositKind::Water && dep.pos.y > -120.0 && dep.remaining < dep.initial {
                dep.remaining = (dep.remaining + amount_each).min(dep.initial);
                let new_ratio = dep.ratio();
                if (dep.last_rendered_ratio - new_ratio).abs() >= 0.025 {
                    dep.last_rendered_ratio = new_ratio;
                    self.texture_dirty = true;
                }
            }
        }
    }

    /// Valida una curva de Bezier contra rocas, superficie y limites de longitud,
    /// e integra la dureza del terreno para calcular el costo exacto en N.
    pub fn validate_bezier_with_rock(
        &self,
        pts: [Vec2; 4],
        pixels_per_meter: f32,
        min_px: f32,
        max_px: f32,
        allow_surface_endpoint: bool,
        allow_rock_pierce: bool,
    ) -> PathCheck {
        let samples = 28usize;
        let mut prev = pts[0];
        let mut total_px = 0.0;
        let mut weighted_m = 0.0;
        let mut block = None;

        for i in 1..=samples {
            let t = i as f32 / samples as f32;
            let p = eval_cubic_bezier(pts, t);
            let seg = p.distance(prev);
            total_px += seg;

            let mid = (prev + p) * 0.5;
            if Self::world_to_cell(mid).is_none() {
                block = Some(PathBlockReason::OutOfBounds);
            } else {
                let surf = surface_y_at(mid.x);
                let surface_margin = if allow_surface_endpoint && t > 0.85 {
                    8.0
                } else {
                    -6.0
                };
                if mid.y > surf + surface_margin {
                    block = Some(PathBlockReason::AboveSurface);
                } else if let Some(cell) = self.cell_at(mid) {
                    if cell.is_rock && !allow_rock_pierce {
                        block = Some(PathBlockReason::HardRock);
                    }
                    let eff_hardness = if cell.is_rock {
                        cell.stratum.hardness().max(1.0) * 2.2
                    } else {
                        cell.hardness.max(0.8)
                    };
                    weighted_m += (seg / pixels_per_meter) * eff_hardness;
                }
            }
            prev = p;
        }

        if block.is_none() {
            if total_px < min_px {
                block = Some(PathBlockReason::TooShort);
            } else if total_px > max_px {
                block = Some(PathBlockReason::TooLong);
            }
        }

        PathCheck {
            valid: block.is_none(),
            block_reason: block,
            length_px: total_px,
            weighted_hardness_meters: weighted_m,
        }
    }

    /// Renderiza el mapa de suelo en una textura `Rgba8Unorm` (4x submuestreo = 600x448)
    /// con paleta oscura terrosa/pizarra, rocas organicas suaves y depositos luminiscentes.
    pub fn render_rgba8_data(&self) -> (u32, u32, Vec<u8>) {
        let seed_mix = soil_seed_mix(self.seed);
        let scale = 4usize;
        let tex_w = GRID_W * scale;
        let tex_h = GRID_H * scale;
        let mut data = vec![0u8; tex_w * tex_h * 4];

        let sample_rock_smooth = |fx: f32, fy: f32| -> f32 {
            let x0 = (fx.floor() as isize).clamp(0, GRID_W as isize - 1) as usize;
            let y0 = (fy.floor() as isize).clamp(0, GRID_H as isize - 1) as usize;
            let x1 = (x0 + 1).min(GRID_W - 1);
            let y1 = (y0 + 1).min(GRID_H - 1);
            let tx = (fx - fx.floor()).clamp(0.0, 1.0);
            let ty = (fy - fy.floor()).clamp(0.0, 1.0);
            let r00 = if self.cells[y0 * GRID_W + x0].is_rock { 1.0 } else { 0.0 };
            let r10 = if self.cells[y0 * GRID_W + x1].is_rock { 1.0 } else { 0.0 };
            let r01 = if self.cells[y1 * GRID_W + x0].is_rock { 1.0 } else { 0.0 };
            let r11 = if self.cells[y1 * GRID_W + x1].is_rock { 1.0 } else { 0.0 };
            let a = r00 + (r10 - r00) * tx;
            let b = r01 + (r11 - r01) * tx;
            a + (b - a) * ty
        };

        for py in 0..tex_h {
            for px in 0..tex_w {
                let world_x = -WORLD_W * 0.5 + (px as f32 + 0.5) * (CELL_SIZE / scale as f32);
                let world_y = WORLD_H * 0.5 - (py as f32 + 0.5) * (CELL_SIZE / scale as f32);
                let surf = surface_y_at(world_x);
                let idx = (py * tex_w + px) * 4;

                if world_y > surf {
                    // Cielo transparente: lo renderiza world_surface.rs
                    data[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                    continue;
                }

                let f_gx = ((px as f32 + 0.5) / scale as f32) - 0.5;
                let f_gy = ((py as f32 + 0.5) / scale as f32) - 0.5;
                let gx = (px / scale).min(GRID_W - 1);
                let gy = (py / scale).min(GRID_H - 1);
                let cell = &self.cells[gy * GRID_W + gx];

                // Textura geologica artesanal: granulo fino, estrias sedimentarias de 2 frecuencias y vetas
                let grain = hash2_f32(px as i32, py as i32, 919u32.wrapping_add(seed_mix)) - 0.5;
                let pebble = hash2_f32(px as i32 / 2, py as i32 / 2, 613u32.wrapping_add(seed_mix));
                let strata_wave =
                    fbm_2d(world_x * 0.008, world_y * 0.008, 707u32.wrapping_add(seed_mix)) * 2.8;
                let band_broad = ((world_y * 0.042 + strata_wave).sin()) * 0.5 + 0.5;
                let band_fine = ((world_y * 0.135 + strata_wave * 1.4).sin()) * 0.5 + 0.5;
                let band = band_broad * 0.68 + band_fine * 0.32;

                // Transicion organica entre estratos segun profundidad real del subpixel
                let depth_px = surf - world_y;
                let clay_start = 340.0 + fbm_2d(world_x * 0.0035, 1.7, 101u32.wrapping_add(seed_mix)) * 70.0;
                let lime_start = 840.0 + fbm_2d(world_x * 0.0032, 8.3, 202u32.wrapping_add(seed_mix)) * 90.0;
                let t_clay = ((depth_px - (clay_start - 26.0)) / 52.0).clamp(0.0, 1.0);
                let t_lime = ((depth_px - (lime_start - 30.0)) / 60.0).clamp(0.0, 1.0);

                let humus = Vec3::new(0.052, 0.036, 0.025);
                let clay = Vec3::new(0.068, 0.041, 0.033);
                let lime = Vec3::new(0.036, 0.043, 0.058);
                let mut col = humus.lerp(clay, t_clay).lerp(lime, t_lime);
                let var = 0.017 * band + 0.010 * grain;
                col += Vec3::new(var, var * 0.85, var * 0.78);

                // Guijarros de tinta sutiles y raicillas en Humus somero
                if pebble > 0.93 {
                    col *= 0.80;
                }
                if depth_px < 170.0 {
                    let fiber = fbm_2d(world_x * 0.032, world_y * 0.012, 433u32.wrapping_add(seed_mix));
                    if (fiber - 0.52).abs() < 0.035 {
                        let w = (1.0 - depth_px / 170.0) * 0.22;
                        col = col.lerp(Vec3::new(0.095, 0.072, 0.044), w);
                    }
                }
                // Vetas calciticas finas en Caliza profunda
                if t_lime > 0.35 && band_fine > 0.92 {
                    col += Vec3::new(0.012, 0.013, 0.016) * t_lime;
                }

                // Borde de humus/cesped superior justo debajo de la superficie
                if depth_px < 18.0 {
                    let t = 1.0 - (depth_px / 18.0);
                    col = col.lerp(Vec3::new(0.048, 0.112, 0.046), t * 0.65);
                }

                // Humedad sutil oscurece ligeramente el tono hacia azulado
                col.x *= 1.0 - cell.moisture * 0.12;
                col.y *= 1.0 - cell.moisture * 0.07;
                col.z *= 1.0 + cell.moisture * 0.06;

                let (mut r, mut g, mut b) = (col.x, col.y, col.z);

                // Oclusion ambiental terrosa + rocas obstaculo con contorno suavizado
                let rock_field = sample_rock_smooth(f_gx, f_gy)
                    + (fbm_2d(world_x * 0.035, world_y * 0.035, 811u32.wrapping_add(seed_mix)) - 0.5) * 0.28;
                if rock_field > 0.34 && rock_field <= 0.50 {
                    let ao = ((rock_field - 0.34) / 0.16).clamp(0.0, 1.0) * 0.32;
                    r *= 1.0 - ao;
                    g *= 1.0 - ao;
                    b *= 1.0 - ao;
                }
                if rock_field > 0.48 {
                    let edge_blend = ((rock_field - 0.48) / 0.16).clamp(0.0, 1.0);
                    let rock_above = sample_rock_smooth(f_gx, f_gy - 0.45);
                    let rock_below = sample_rock_smooth(f_gx, f_gy + 0.45);
                    let bevel = (1.0 + (rock_below - rock_above) * 0.45).clamp(0.68, 1.42);
                    let stone_var = 0.018 * grain + 0.014 * band;
                    let sr = (0.058 + stone_var * 0.7) * bevel;
                    let sg = (0.055 + stone_var * 0.7) * bevel;
                    let sb = (0.057 + stone_var * 0.7) * bevel;
                    r = r + (sr - r) * edge_blend;
                    g = g + (sg - g) * edge_blend;
                    b = b + (sb - b) * edge_blend;
                }

                // Nicho de tierra excavada y mancha humeda organica tras frutos/vetas (sin anillos neon)
                let p = Vec2::new(world_x, world_y);
                for dep in &self.deposits {
                    let dist = p.distance(dep.pos);
                    if dist < dep.radius * 1.28 {
                        let ratio = dep.ratio();
                        let norm = (dist / dep.radius).clamp(0.0, 1.28);
                        let alcove = (1.0 - norm / 1.15).clamp(0.0, 1.0);
                        let damp = alcove.powf(1.6) * 0.38;
                        r *= 1.0 - damp;
                        g *= 1.0 - damp;
                        b *= 1.0 - damp * 0.85;

                        let tint = alcove.powf(1.8) * (0.15 + 0.35 * ratio);
                        match dep.kind {
                            DepositKind::Water => {
                                r += tint * 0.02;
                                g += tint * 0.08;
                                b += tint * 0.14;
                            }
                            DepositKind::Nitrogen => {
                                r += tint * 0.06;
                                g += tint * 0.11;
                                b += tint * 0.07;
                            }
                            DepositKind::Minerals => {
                                r += tint * 0.11;
                                g += tint * 0.05;
                                b += tint * 0.14;
                            }
                        }
                    }
                }

                data[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
                data[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
                data[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
                data[idx + 3] = 255;
            }
        }

        (tex_w as u32, tex_h as u32, data)
    }
}

pub fn setup_soil_system(
    mut commands: Commands,
    mut soil: ResMut<SoilGrid>,
    sprites: Res<GameSprites>,
    mut images: ResMut<Assets<Image>>,
) {
    let (w, h, data) = soil.render_rgba8_data();
    soil.texture_dirty = false;

    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();

    let handle = images.add(image);
    commands.insert_resource(SoilTextureHandle(handle.clone()));

    commands.spawn((
        SoilBackdrop,
        Sprite {
            image: handle,
            custom_size: Some(Vec2::new(WORLD_W, WORLD_H)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -5.0),
    ));

    spawn_soil_overlays(&mut commands, &soil, &sprites);
}

fn spawn_soil_overlays(commands: &mut Commands, soil: &SoilGrid, sprites: &GameSprites) {
    // Sprites artesanales de frutos de agua, nodulos de humus y geodas de minerales
    for (idx, dep) in soil.deposits.iter().enumerate() {
        let (img, base_size) = match dep.kind {
            DepositKind::Water => {
                let tex = if idx % 2 == 0 {
                    sprites.deposit_water.clone()
                } else {
                    sprites.deposit_water_alt.clone()
                };
                (tex, Vec2::new(dep.radius * 2.15, dep.radius * 2.25))
            }
            DepositKind::Nitrogen => (
                sprites.deposit_nitrogen.clone(),
                Vec2::new(dep.radius * 2.22, dep.radius * 2.18),
            ),
            DepositKind::Minerals => (
                sprites.deposit_mineral.clone(),
                Vec2::new(dep.radius * 2.20, dep.radius * 2.20),
            ),
        };
        commands.spawn((
            DepositSprite {
                deposit_idx: idx,
                base_size,
            },
            Sprite {
                image: img,
                color: Color::srgba(0.95, 0.94, 0.91, 0.98),
                custom_size: Some(base_size),
                ..default()
            },
            Transform::from_xyz(dep.pos.x, dep.pos.y, -1.8),
        ));
    }

    // Overlays de rocas variadas (3 siluetas en tinta) sobre nucleos rocosos del grid
    for gy in (26..GRID_H - 2).step_by(4) {
        for gx in (2..GRID_W - 2).step_by(5) {
            let cell = soil.cells[gy * GRID_W + gx];
            if !cell.is_rock {
                continue;
            }
            // Verificar nucleo rocoso (al menos 4 vecinos rocosos en 3x3)
            let mut rock_neighbors = 0u32;
            for dy in -1..=1isize {
                for dx in -1..=1isize {
                    let nx = (gx as isize + dx) as usize;
                    let ny = (gy as isize + dy) as usize;
                    if soil.cells[ny * GRID_W + nx].is_rock {
                        rock_neighbors += 1;
                    }
                }
            }
            if rock_neighbors < 2 {
                continue;
            }

            let h = hash_u32(
                (gx as u32).wrapping_mul(374_761_393)
                    ^ (gy as u32).wrapping_mul(668_265_263)
                    ^ soil_seed_mix(soil.seed),
            );
            let pos = SoilGrid::cell_center(gx, gy);
            let flip_x = (h & 1) == 1;
            let scale = 0.78 + ((h >> 8) & 255) as f32 / 255.0 * 0.48;
            let rot = (((h >> 16) & 255) as f32 / 255.0 - 0.5) * 0.22;

            let (img, size) = match ((h >> 2) % 3, cell.stratum) {
                (1, _) | (_, Stratum::Caliza) if (h >> 2) % 3 != 2 => {
                    (sprites.rock_boulder_b.clone(), Vec2::new(92.0, 50.0) * scale)
                }
                (2, _) => (sprites.rock_boulder_c.clone(), Vec2::new(62.0, 78.0) * scale),
                _ => (sprites.rock_boulder_a.clone(), Vec2::new(72.0, 62.0) * scale),
            };
            let rock_tint = match cell.stratum {
                Stratum::Humus => Color::srgba(0.84, 0.80, 0.75, 0.94),
                Stratum::Arcilla => Color::srgba(0.86, 0.77, 0.72, 0.94),
                Stratum::Caliza | Stratum::Air => Color::srgba(0.76, 0.82, 0.90, 0.94),
            };

            commands.spawn((
                RockBoulderSprite,
                Sprite {
                    image: img,
                    color: rock_tint,
                    flip_x,
                    custom_size: Some(size),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, -2.6).with_rotation(Quat::from_rotation_z(rot)),
            ));
        }
    }

    // Raices fosiles y maderas enterradas en Humus/Arcilla de fondo para dar narrativa geologica
    let root_pos = root_start_pos();
    let mut prop_count = 0usize;
    for gy in (28..74).step_by(7) {
        for gx in (8..GRID_W - 8).step_by(11) {
            if prop_count >= 20 {
                break;
            }
            let h = hash_u32(
                (gx as u32).wrapping_mul(1_597_334_677)
                    ^ (gy as u32).wrapping_mul(3_812_015_801)
                    ^ soil_seed_mix(soil.seed),
            );
            if h % 3 != 0 {
                continue;
            }
            let cell = soil.cells[gy * GRID_W + gx];
            if cell.is_rock || !matches!(cell.stratum, Stratum::Humus | Stratum::Arcilla) {
                continue;
            }
            let pos = SoilGrid::cell_center(gx, gy);
            if pos.distance(root_pos) < 150.0
                || soil.deposits.iter().any(|d| pos.distance(d.pos) < d.radius + 70.0)
            {
                continue;
            }
            let flip_x = (h >> 3) & 1 == 1;
            let scale = 0.75 + ((h >> 10) & 255) as f32 / 255.0 * 0.45;
            let rot = (((h >> 18) & 255) as f32 / 255.0 - 0.5) * 0.35;
            commands.spawn((
                SoilPropSprite,
                Sprite {
                    image: sprites.rock_fossil_root.clone(),
                    color: Color::srgba(0.62, 0.56, 0.50, 0.72),
                    flip_x,
                    custom_size: Some(Vec2::new(78.0, 68.0) * scale),
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, -3.6).with_rotation(Quat::from_rotation_z(rot)),
            ));
            prop_count += 1;
        }
    }
}

pub fn sync_soil_sprites_system(
    mut commands: Commands,
    mut soil: ResMut<SoilGrid>,
    sprites: Res<GameSprites>,
    old_deposits: Query<Entity, With<DepositSprite>>,
    old_rocks: Query<Entity, With<RockBoulderSprite>>,
    old_props: Query<Entity, With<SoilPropSprite>>,
) {
    if !soil.sprites_dirty {
        return;
    }
    for entity in &old_deposits {
        commands.entity(entity).despawn();
    }
    for entity in &old_rocks {
        commands.entity(entity).despawn();
    }
    for entity in &old_props {
        commands.entity(entity).despawn();
    }
    spawn_soil_overlays(&mut commands, &soil, &sprites);
    soil.sprites_dirty = false;
}

pub fn update_deposit_sprites_system(
    time: Res<Time>,
    soil: Res<SoilGrid>,
    mut query: Query<(&DepositSprite, &mut Transform, &mut Sprite)>,
) {
    let t = time.elapsed_secs();
    for (ds, mut tf, mut sprite) in &mut query {
        let Some(dep) = soil.deposits.get(ds.deposit_idx) else {
            continue;
        };
        let ratio = dep.ratio();
        let breathe = 1.0 + (t * 1.4 + ds.deposit_idx as f32 * 1.3).sin() * 0.020 * ratio;
        let s = (0.64 + 0.36 * ratio) * breathe;
        tf.scale = Vec3::splat(s);
        if dep.kind == DepositKind::Water {
            tf.rotation = Quat::from_rotation_z((t * 1.1 + ds.deposit_idx as f32).sin() * 0.032 * ratio);
        }
        let shade = 0.44 + 0.54 * ratio;
        let alpha = 0.52 + 0.46 * ratio;
        sprite.color = Color::srgba(shade * 0.97, shade * 0.96, shade * 0.94, alpha);
        let _ = ds.base_size;
    }
}

pub fn sync_soil_texture_system(
    mut soil: ResMut<SoilGrid>,
    handle: Option<Res<SoilTextureHandle>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !soil.texture_dirty {
        return;
    }
    let Some(handle) = handle else {
        return;
    };
    if let Some(mut image) = images.get_mut(&handle.0) {
        let (w, h, data) = soil.render_rgba8_data();
        let expected_len = (w as usize)
            * (h as usize)
            * image.texture_descriptor.format.pixel_size().unwrap_or(4);
        if data.len() == expected_len {
            image.data = Some(data);
        }
        soil.texture_dirty = false;
    }
}

// --- Utilidades matematicas deterministas (cero dependencias extra) ---

#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

#[inline]
fn hash2_f32(ix: i32, iy: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (ix as u32).wrapping_mul(374_761_393)
            ^ (iy as u32).wrapping_mul(668_265_263)
            ^ seed.wrapping_mul(1_442_695_041),
    );
    h as f32 / u32::MAX as f32
}

fn value_noise_2d(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2_f32(ix, iy, seed);
    let b = hash2_f32(ix + 1, iy, seed);
    let c = hash2_f32(ix, iy + 1, seed);
    let d = hash2_f32(ix + 1, iy + 1, seed);

    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

pub fn fbm_2d(x: f32, y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for octave in 0..4u32 {
        sum += amp * value_noise_2d(x * freq, y * freq, seed.wrapping_add(octave * 97));
        norm += amp;
        amp *= 0.5;
        freq *= 2.05;
    }
    sum / norm
}

pub fn dist_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seeded_soil_determinism_and_variety() {
        let s1 = SoilGrid::generate_with_seed(1);
        let s7_a = SoilGrid::generate_with_seed(7);
        let s7_b = SoilGrid::generate_with_seed(7);

        assert_eq!(s7_a.deposits.len(), s7_b.deposits.len());
        for (a, b) in s7_a.deposits.iter().zip(s7_b.deposits.iter()) {
            assert_eq!(a.pos, b.pos);
        }
        assert!(
            s7_a.deposits
                .iter()
                .zip(s1.deposits.iter())
                .any(|(a, b)| a.pos.distance(b.pos) > 5.0),
            "Seed 7 must move deposit positions relative to seed 1"
        );
        let rocks_1 = s1.cells.iter().filter(|c| c.is_rock).count();
        let rocks_7 = s7_a.cells.iter().filter(|c| c.is_rock).count();
        assert_ne!(rocks_1, rocks_7, "Rock layouts should vary across seeds");
    }

    #[test]
    fn test_seeded_soil_safe_corridors() {
        for seed in 1..=5 {
            let soil = SoilGrid::generate_with_seed(seed);
            let root = root_start_pos();
            let trees = tree_positions();
            let mid = (root + trees[0]) * 0.5;
            let mother = mother_tree_pos();

            for pos in [root, trees[0], trees[1], mid, mother] {
                assert!(
                    !soil.cell_at(pos).expect("cell in bounds").is_rock,
                    "Landmark {:?} blocked by rock on seed {seed}",
                    pos
                );
            }
            for dep in &soil.deposits {
                assert!(
                    !soil.cell_at(dep.pos).expect("deposit in bounds").is_rock,
                    "Deposit blocked by rock on seed {seed}"
                );
            }
        }
    }
}
