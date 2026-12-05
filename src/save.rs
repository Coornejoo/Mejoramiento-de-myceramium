use std::fs;
use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::balance::Balance;
use crate::genetics::GeneticsState;
use crate::input::InteractionState;
use crate::network::{
    MycelialNetwork, Nematode, NetworkEdge, NetworkNode, NodeKind, Stock, TreeState,
};
use crate::render::NetworkRenderCache;
use crate::seasons::SeasonState;
use crate::soil::{DepositKind, SoilGrid};

pub const DEFAULT_SAVE_PATH: &str = "saves/partida.toml";

#[derive(Resource, Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MilestonesState {
    pub extracted_w_and_n: bool,
    pub willow_revived: bool,
    pub esclerocio_winter_survived: bool,
    pub caliza_osmotic_pumped: bool,
    pub mother_tree_awakened: bool,
}

impl MilestonesState {
    pub fn evaluate(
        &mut self,
        network: &MycelialNetwork,
        soil: &SoilGrid,
        season: &SeasonState,
    ) -> Vec<&'static str> {
        let mut newly_completed = Vec::new();

        let has_w_ext = network.nodes.iter().flatten().any(|n| {
            matches!(n.kind, NodeKind::Extractor { deposit_idx } if soil.deposits.get(deposit_idx).map(|d| d.kind == DepositKind::Water).unwrap_or(false))
        });
        let has_n_ext = network.nodes.iter().flatten().any(|n| {
            matches!(n.kind, NodeKind::Extractor { deposit_idx } if soil.deposits.get(deposit_idx).map(|d| d.kind == DepositKind::Nitrogen).unwrap_or(false))
        });
        if !self.extracted_w_and_n && has_w_ext && has_n_ext {
            self.extracted_w_and_n = true;
            newly_completed.push("Extraer Agua (W) y Nitrogeno (N)");
        }

        if !self.willow_revived
            && network
                .trees
                .get(1)
                .map(|t| t.canopy_health >= 0.65)
                .unwrap_or(false)
        {
            self.willow_revived = true;
            newly_completed.push("Revivir al Sauce Seco (>= 65%)");
        }

        let has_esclerocio = network
            .nodes
            .iter()
            .flatten()
            .any(|n| n.kind == NodeKind::Esclerocio);
        if !self.esclerocio_winter_survived && has_esclerocio && season.winters_survived >= 1 {
            self.esclerocio_winter_survived = true;
            newly_completed.push("Superar 1 invierno con Bulbo Esclerocio");
        }

        let has_caliza_osmotic = network
            .nodes
            .iter()
            .flatten()
            .any(|n| n.kind == NodeKind::CorazonOsmotico && n.depth >= 12.0);
        if !self.caliza_osmotic_pumped && has_caliza_osmotic {
            self.caliza_osmotic_pumped = true;
            newly_completed.push("Bombear desde Caliza con Corazon Osmotico");
        }

        if !self.mother_tree_awakened && network.mother_awakening >= 100.0 {
            self.mother_tree_awakened = true;
            newly_completed.push("Despertar la Raiz del Arbol Madre (100%)");
        }

        newly_completed
    }

    pub fn items(&self) -> [(&'static str, bool); 5] {
        [
            ("1. Extraer W y N con extractores", self.extracted_w_and_n),
            ("2. Revivir el Sauce Seco (>= 65%)", self.willow_revived),
            (
                "3. Sobrevivir 1 invierno con Esclerocio",
                self.esclerocio_winter_survived,
            ),
            (
                "4. Instalar Corazon Osmotico en Caliza",
                self.caliza_osmotic_pumped,
            ),
            (
                "5. Despertar la Raiz del Arbol Madre",
                self.mother_tree_awakened,
            ),
        ]
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PrestigeState {
    pub ancestral_essence: u32,
    pub generation: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u32,
    #[serde(default = "default_seed")]
    pub world_seed: u64,
    pub nodes: Vec<Option<NetworkNode>>,
    pub edges: Vec<NetworkEdge>,
    pub trees: Vec<TreeState>,
    #[serde(default)]
    pub nematodes: Vec<Nematode>,
    pub next_node_id: u32,
    pub next_edge_id: u32,
    #[serde(default = "default_one")]
    pub next_nematode_id: u32,
    #[serde(default)]
    pub mother_awakening: f32,
    pub deposit_remaining: Vec<f32>,
    pub season: SeasonState,
    pub milestones: MilestonesState,
    pub prestige: PrestigeState,
    #[serde(default)]
    pub genetics: GeneticsState,
}

fn default_one() -> u32 {
    1
}

fn default_seed() -> u64 {
    1
}

impl SaveGame {
    pub fn capture(
        network: &MycelialNetwork,
        soil: &SoilGrid,
        season: &SeasonState,
        milestones: &MilestonesState,
        prestige: &PrestigeState,
        genetics: &GeneticsState,
    ) -> Self {
        Self {
            version: 3,
            world_seed: soil.seed,
            nodes: network.nodes.clone(),
            edges: network.edges.clone(),
            trees: network.trees.clone(),
            nematodes: network.nematodes.clone(),
            next_node_id: network.next_node_id,
            next_edge_id: network.next_edge_id,
            next_nematode_id: network.next_nematode_id,
            mother_awakening: network.mother_awakening,
            deposit_remaining: soil.deposits.iter().map(|d| d.remaining).collect(),
            season: season.clone(),
            milestones: milestones.clone(),
            prestige: prestige.clone(),
            genetics: genetics.clone(),
        }
    }

    pub fn save_to_path(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let p = path.as_ref();
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando carpeta {}: {e}", parent.display()))?;
        }
        let body = toml::to_string_pretty(self)
            .map_err(|e| format!("Error serializando partida: {e}"))?;
        fs::write(p, body).map_err(|e| format!("Error guardando {}: {e}", p.display()))
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let raw = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("No se pudo leer {}: {e}", path.as_ref().display()))?;
        toml::from_str::<SaveGame>(&raw)
            .map_err(|e| format!("Archivo de guardado invalido: {e}"))
    }
}

pub fn apply_save_game(
    save: SaveGame,
    commands: &mut Commands,
    render_cache: &mut NetworkRenderCache,
    network: &mut MycelialNetwork,
    soil: &mut SoilGrid,
    season: &mut SeasonState,
    milestones: &mut MilestonesState,
    prestige: &mut PrestigeState,
    genetics: &mut GeneticsState,
    interaction: &mut InteractionState,
) {
    render_cache.clear_all(commands);

    network.nodes = save.nodes;
    network.edges = save.edges;
    network.trees = save.trees;
    network.nematodes = save.nematodes;
    network.next_node_id = save.next_node_id.max(1);
    network.next_edge_id = save.next_edge_id.max(1);
    network.next_nematode_id = save.next_nematode_id.max(1);
    network.mother_awakening = save.mother_awakening;
    network.root_idx = network
        .nodes
        .iter()
        .position(|s| matches!(s, Some(n) if n.kind == NodeKind::Raiz))
        .unwrap_or(0);
    network.mother_tree_idx = network
        .nodes
        .iter()
        .position(|s| matches!(s, Some(n) if n.kind == NodeKind::ArbolMadre))
        .unwrap_or(0);
    network.recent_pest_spawned = None;
    network.recent_digested_positions.clear();

    if soil.seed != save.world_seed {
        *soil = SoilGrid::generate_with_seed(save.world_seed);
        soil.sprites_dirty = true;
    }

    for (dep, rem) in soil.deposits.iter_mut().zip(save.deposit_remaining.into_iter()) {
        dep.remaining = rem.clamp(0.0, dep.initial);
        dep.last_rendered_ratio = dep.ratio();
    }
    soil.texture_dirty = true;

    *season = save.season;
    *milestones = save.milestones;
    *prestige = save.prestige;
    *genetics = save.genetics;
    interaction.drag = None;
    interaction.hovered_node = None;
    interaction.hovered_edge = None;
}

pub fn reset_new_game(
    commands: &mut Commands,
    world_seed: u64,
    balance: &Balance,
    render_cache: &mut NetworkRenderCache,
    network: &mut MycelialNetwork,
    soil: &mut SoilGrid,
    season: &mut SeasonState,
    milestones: &mut MilestonesState,
    prestige: &PrestigeState,
    interaction: &mut InteractionState,
) {
    render_cache.clear_all(commands);
    *soil = SoilGrid::generate_with_seed(world_seed);
    soil.sprites_dirty = true;
    *network = MycelialNetwork::new_starter(balance);
    if prestige.ancestral_essence > 0
        && let Some(Some(root)) = network.nodes.get_mut(network.root_idx)
    {
        let bonus = (prestige.ancestral_essence as f32) * 4.0;
        root.stock = Stock::new_with_m(
            root.stock.w + bonus,
            root.stock.n + bonus,
            root.stock.c + bonus,
            (prestige.ancestral_essence as f32) * 1.5,
        );
    }
    *season = SeasonState::from_balance(balance);
    *milestones = MilestonesState::default();
    interaction.drag = None;
    interaction.hovered_node = None;
    interaction.hovered_edge = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_game_toml_roundtrip() {
        let balance = Balance::default();
        let soil = SoilGrid::generate();
        let net = MycelialNetwork::new_starter(&balance);
        let season = SeasonState::from_balance(&balance);
        let milestones = MilestonesState::default();
        let prestige = PrestigeState {
            ancestral_essence: 4,
            generation: 2,
        };
        let genetics = GeneticsState::default();

        let save = SaveGame::capture(&net, &soil, &season, &milestones, &prestige, &genetics);
        let serialized = toml::to_string_pretty(&save).expect("serialize SaveGame");
        let parsed: SaveGame = toml::from_str(&serialized).expect("deserialize SaveGame");

        assert_eq!(parsed.version, 3);
        assert_eq!(parsed.world_seed, soil.seed);
        assert_eq!(parsed.nodes.len(), net.nodes.len());
        assert_eq!(parsed.edges.len(), net.edges.len());
        assert_eq!(parsed.prestige.ancestral_essence, 4);
        assert_eq!(parsed.deposit_remaining.len(), soil.deposits.len());
    }
}
