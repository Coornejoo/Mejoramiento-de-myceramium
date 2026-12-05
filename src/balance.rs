use std::fs;
use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const BALANCE_PATH: &str = "assets/balance.toml";

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Balance {
    pub world: WorldBalance,
    pub flow: FlowBalance,
    pub physarum: PhysarumBalance,
    pub metabolism: MetabolismBalance,
    pub trees: TreesBalance,
    pub extraction: ExtractionBalance,
    pub economy: EconomyBalance,
    pub seasons: SeasonsBalance,
    pub organs: OrgansBalance,
    pub pests: PestsBalance,
    pub prestige: PrestigeBalance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldBalance {
    pub pixels_per_meter: f32,
    pub sim_hz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FlowBalance {
    pub k_f: f32,
    pub c_q: f32,
    pub rho_g: f32,
    pub w_turgor_boost: f32,
    pub c_gravity_factor: f32,
    pub root_pump: f32,
    pub extractor_pump: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PhysarumBalance {
    pub alpha: f32,
    pub k_half: f32,
    pub mu: f32,
    pub d_min: f32,
    pub d_max: f32,
    pub d_initial: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MetabolismBalance {
    pub kleiber_k_m: f32,
    pub root_basal_c_subsidy: f32,
    pub hibernation_grace_secs: f32,
    pub wake_c_threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TreesBalance {
    pub c_max_base: f32,
    pub k_m: f32,
    pub uptake_rate: f32,
    pub max_uptake_per_sec: f32,
    pub canopy_growth_rate: f32,
    pub canopy_decay_rate: f32,
    pub litter_n_to_soil_per_sec: f32,
    pub litter_n_to_collar_per_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtractionBalance {
    pub rate_w: f32,
    pub rate_n: f32,
    pub rate_m: f32,
    pub deposit_min_trickle_ratio: f32,
    pub c_cost_base: f32,
    pub c_cost_per_meter: f32,
    pub min_unpowered_efficiency: f32,
    pub node_capacity_w: f32,
    pub node_capacity_n: f32,
    pub node_capacity_c: f32,
    pub node_capacity_m: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EconomyBalance {
    pub build_cost_n_per_meter: f32,
    pub min_build_cost_n: f32,
    pub root_protected_n_reserve: f32,
    pub prune_refund_ratio: f32,
    pub max_segment_px: f32,
    pub min_segment_px: f32,
    pub initial_w: f32,
    pub initial_n: f32,
    pub initial_c: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonsBalance {
    pub duration_secs: f32,
    pub spring_w_recharge_per_sec: f32,
    pub summer_evap_per_sec: f32,
    pub summer_c_max_mult: f32,
    pub autumn_c_max_mult: f32,
    pub autumn_litter_mult: f32,
    pub winter_c_max_mult: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OrgansBalance {
    pub esclerocio_extra_n: f32,
    pub esclerocio_volume: f32,
    pub esclerocio_cap_mult: f32,
    pub osmotico_extra_n: f32,
    pub osmotico_pump: f32,
    pub osmotico_c_cost: f32,
    pub calcify_cost_m: f32,
    pub valvula_extra_n: f32,
    pub valvula_close_radius_px: f32,
    pub carnivoro_extra_n: f32,
    pub carnivoro_radius_px: f32,
    pub carnivoro_digest_secs: f32,
    pub carnivoro_reward_n: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PestsBalance {
    pub overpressure_flow_ratio: f32,
    pub leak_threshold: f32,
    pub max_nematodes: usize,
    pub nematode_speed_px: f32,
    pub nematode_drain_c_per_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PrestigeBalance {
    pub q_base: f32,
    pub mother_tree_awake_rate: f32,
}

impl Default for WorldBalance {
    fn default() -> Self {
        Self {
            pixels_per_meter: 64.0,
            sim_hz: 30.0,
        }
    }
}

impl Default for FlowBalance {
    fn default() -> Self {
        Self {
            k_f: 18.0,
            c_q: 14.0,
            rho_g: 0.32,
            w_turgor_boost: 0.55,
            c_gravity_factor: 0.28,
            root_pump: 2.0,
            extractor_pump: 4.4,
        }
    }
}

impl Default for PhysarumBalance {
    fn default() -> Self {
        Self {
            alpha: 0.28,
            k_half: 3.2,
            mu: 0.042,
            d_min: 0.45,
            d_max: 3.20,
            d_initial: 0.85,
        }
    }
}

impl Default for MetabolismBalance {
    fn default() -> Self {
        Self {
            kleiber_k_m: 0.20,
            root_basal_c_subsidy: 1.0,
            hibernation_grace_secs: 2.5,
            wake_c_threshold: 2.5,
        }
    }
}

impl Default for TreesBalance {
    fn default() -> Self {
        Self {
            c_max_base: 8.5,
            k_m: 2.6,
            uptake_rate: 0.09,
            max_uptake_per_sec: 10.0,
            canopy_growth_rate: 0.055,
            canopy_decay_rate: 0.004,
            litter_n_to_soil_per_sec: 0.45,
            litter_n_to_collar_per_sec: 0.28,
        }
    }
}

impl Default for ExtractionBalance {
    fn default() -> Self {
        Self {
            rate_w: 9.5,
            rate_n: 7.0,
            rate_m: 4.2,
            deposit_min_trickle_ratio: 0.15,
            c_cost_base: 0.45,
            c_cost_per_meter: 0.08,
            min_unpowered_efficiency: 0.20,
            node_capacity_w: 120.0,
            node_capacity_n: 120.0,
            node_capacity_c: 140.0,
            node_capacity_m: 90.0,
        }
    }
}

impl Default for EconomyBalance {
    fn default() -> Self {
        Self {
            build_cost_n_per_meter: 3.2,
            min_build_cost_n: 2.0,
            root_protected_n_reserve: 28.0,
            prune_refund_ratio: 0.80,
            max_segment_px: 460.0,
            min_segment_px: 36.0,
            initial_w: 50.0,
            initial_n: 58.0,
            initial_c: 45.0,
        }
    }
}

impl Default for SeasonsBalance {
    fn default() -> Self {
        Self {
            duration_secs: 36.0,
            spring_w_recharge_per_sec: 0.75,
            summer_evap_per_sec: 0.30,
            summer_c_max_mult: 1.35,
            autumn_c_max_mult: 0.85,
            autumn_litter_mult: 2.5,
            winter_c_max_mult: 0.08,
        }
    }
}

impl Default for OrgansBalance {
    fn default() -> Self {
        Self {
            esclerocio_extra_n: 16.0,
            esclerocio_volume: 65.0,
            esclerocio_cap_mult: 3.2,
            osmotico_extra_n: 20.0,
            osmotico_pump: 5.8,
            osmotico_c_cost: 0.55,
            calcify_cost_m: 12.0,
            valvula_extra_n: 14.0,
            valvula_close_radius_px: 95.0,
            carnivoro_extra_n: 18.0,
            carnivoro_radius_px: 165.0,
            carnivoro_digest_secs: 2.0,
            carnivoro_reward_n: 18.0,
        }
    }
}

impl Default for PestsBalance {
    fn default() -> Self {
        Self {
            overpressure_flow_ratio: 0.82,
            leak_threshold: 3.5,
            max_nematodes: 6,
            nematode_speed_px: 42.0,
            nematode_drain_c_per_sec: 0.90,
        }
    }
}

impl Default for PrestigeBalance {
    fn default() -> Self {
        Self {
            q_base: 12.0,
            mother_tree_awake_rate: 3.2,
        }
    }
}

impl Default for Balance {
    fn default() -> Self {
        Self {
            world: WorldBalance::default(),
            flow: FlowBalance::default(),
            physarum: PhysarumBalance::default(),
            metabolism: MetabolismBalance::default(),
            trees: TreesBalance::default(),
            extraction: ExtractionBalance::default(),
            economy: EconomyBalance::default(),
            seasons: SeasonsBalance::default(),
            organs: OrgansBalance::default(),
            pests: PestsBalance::default(),
            prestige: PrestigeBalance::default(),
        }
    }
}

impl Balance {
    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let raw = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("Error leyendo {}: {e}", path.as_ref().display()))?;
        toml::from_str::<Balance>(&raw)
            .map_err(|e| format!("Error parseando {}: {e}", path.as_ref().display()))
    }

    pub fn load_or_default() -> Self {
        match Self::load_from_path(BALANCE_PATH) {
            Ok(b) => b,
            Err(err) => {
                warn!("{err}; usando valores por defecto");
                Self::default()
            }
        }
    }

    pub fn save_to_path(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let body = toml::to_string_pretty(self)
            .map_err(|e| format!("Error serializando balance: {e}"))?;
        fs::write(path.as_ref(), body)
            .map_err(|e| format!("Error escribiendo {}: {e}", path.as_ref().display()))
    }
}

/// Estado del ultimo mensaje de recarga/guardado para mostrar en el HUD.
#[derive(Resource, Default)]
pub struct BalanceToast {
    pub message: String,
    pub timer: f32,
    pub is_error: bool,
}

impl BalanceToast {
    pub fn push(&mut self, msg: impl Into<String>, is_error: bool) {
        self.message = msg.into();
        self.timer = 3.5;
        self.is_error = is_error;
    }
}

pub fn hot_reload_balance_system(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut balance: ResMut<Balance>,
    mut toast: ResMut<BalanceToast>,
) {
    if toast.timer > 0.0 {
        toast.timer = (toast.timer - time.delta_secs()).max(0.0);
    }

    if keys.just_pressed(KeyCode::F5) {
        match Balance::load_from_path(BALANCE_PATH) {
            Ok(loaded) => {
                *balance = loaded;
                toast.push("balance.toml recargado (F5)", false);
                info!("Recargado {BALANCE_PATH}");
            }
            Err(err) => {
                toast.push(err.clone(), true);
                error!("{err}");
            }
        }
    }
}
