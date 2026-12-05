use std::collections::VecDeque;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::balance::Balance;
use crate::seasons::{Season, SeasonState};
use crate::soil::{
    DepositKind, SoilGrid, eval_cubic_bezier, organic_bezier_points, root_start_pos, surface_y_at,
    tree_positions,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    Water,
    Glucose,
    Nitrogen,
    #[allow(dead_code)]
    Minerals,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Stock {
    pub w: f32,
    pub n: f32,
    pub c: f32,
}

impl Stock {
    pub fn new(w: f32, n: f32, c: f32) -> Self {
        Self { w, n, c }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Raiz,
    Union,
    Extractor { deposit_idx: usize },
    Arbol { tree_idx: usize },
    Esclerocio,
    CorazonOsmotico,
}

impl NodeKind {
    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Raiz => "Raiz Primaria",
            NodeKind::Union => "Union",
            NodeKind::Extractor { .. } => "Extractor",
            NodeKind::Arbol { .. } => "Arbol",
            NodeKind::Esclerocio => "Bulbo Esclerocio",
            NodeKind::CorazonOsmotico => "Corazon Osmotico",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkNode {
    pub id: u32,
    pub pos: Vec2,
    pub kind: NodeKind,
    pub stock: Stock,
    pub volume: f32,
    /// Profundidad en metros bajo la linea de superficie (>= 0).
    pub depth: f32,
    pub hibernated: bool,
    pub pressure_visual: f32,
    /// Eficiencia energetica en [min_unpowered, 1.0] segun Glucosa (C) recibida.
    pub power_efficiency: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkEdge {
    pub id: u32,
    pub u: usize,
    pub v: usize,
    /// Longitud fisica en metros.
    pub length: f32,
    pub diameter: f32,
    /// Flujo neto del recurso dominante (signo indica direccion u -> v).
    pub flow: f32,
    pub flow_w: f32,
    pub flow_n: f32,
    pub flow_c: f32,
    pub dominant: ResourceKind,
    pub control_points_bezier: [Vec2; 4],
    pub is_calcified: bool,
    pub hibernated: bool,
    pub build_cost_n: f32,
    pub starve_timer: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeState {
    pub name: String,
    pub node_idx: usize,
    /// Salud de la copa en [0.0, 1.0]: 0 = seco, 1 = fronda plena.
    pub canopy_health: f32,
    pub last_flow_nw: f32,
    pub last_c_output: f32,
    pub last_litter_n_rate: f32,
}

impl TreeState {
    pub fn c_max(&self, c_max_base: f32) -> f32 {
        c_max_base * (0.35 + 1.15 * self.canopy_health.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TelemetrySample {
    pub total_c: f32,
    pub c_prod_rate: f32,
    pub c_upkeep_rate: f32,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkTelemetry {
    pub total_w: f32,
    pub total_n: f32,
    pub total_c: f32,
    pub rate_w: f32,
    pub rate_n: f32,
    pub rate_c: f32,
    pub c_prod_rate: f32,
    pub c_upkeep_rate: f32,
    pub active_edges: usize,
    pub hibernated_edges: usize,
    pub avg_diameter: f32,
    pub history: VecDeque<TelemetrySample>,
    sample_accum: f32,
}

#[derive(Resource)]
pub struct MycelialNetwork {
    pub nodes: Vec<Option<NetworkNode>>,
    pub edges: Vec<NetworkEdge>,
    pub trees: Vec<TreeState>,
    pub root_idx: usize,
    pub next_node_id: u32,
    pub next_edge_id: u32,
    pub telemetry: NetworkTelemetry,
}

// ============================================================================
// Formulas fisicas puras (testables y parametrizadas desde Balance)
// ============================================================================

/// 1. Presion nodal en corte lateral con gravedad:
///    P_u = S_u / V_u + P_bomba(u) - rho_g * profundidad_u
#[inline]
pub fn nodal_pressure(stock: f32, volume: f32, pump: f32, depth: f32, rho_g: f32) -> f32 {
    let v = volume.max(1e-4);
    (stock / v) + pump - rho_g * depth
}

/// 2. Flujo discreto de Poiseuille acotado por capacidad D^2:
///    Q_e = clamp((k_f * D^2 / L) * (P_u - P_v), -c_q * D^2, c_q * D^2)
#[inline]
pub fn poiseuille_flow(
    p_u: f32,
    p_v: f32,
    diameter: f32,
    length: f32,
    k_f: f32,
    c_q: f32,
) -> f32 {
    let d2 = diameter * diameter;
    let l = length.max(0.05);
    let q_max = (c_q * d2).max(0.0);
    let raw = (k_f * d2 / l) * (p_u - p_v);
    raw.clamp(-q_max, q_max)
}

/// 3. Auto-refuerzo vascular (Physarum polycephalum):
///    dD/dt = alpha * |Q|^1.8 / (K^1.8 + |Q|^1.8) - mu * D
#[inline]
pub fn physarum_diameter_step(
    diameter: f32,
    abs_flow: f32,
    dt: f32,
    alpha: f32,
    k_half: f32,
    mu: f32,
    d_min: f32,
    d_max: f32,
    is_calcified: bool,
) -> f32 {
    let q_pow = abs_flow.max(0.0).powf(1.8);
    let k_pow = k_half.max(1e-4).powf(1.8);
    let growth = alpha * (q_pow / (k_pow + q_pow));
    let atrophy = if is_calcified { 0.0 } else { mu * diameter };
    (diameter + dt * (growth - atrophy)).clamp(d_min, d_max)
}

/// 4. Mantenimiento metabolico sublineal (Ley de Kleiber):
///    U_C(e) = k_m * L_e * D_e^0.75
#[inline]
pub fn kleiber_upkeep(length: f32, diameter: f32, k_m: f32) -> f32 {
    k_m * length.max(0.0) * diameter.max(0.0).powf(0.75)
}

/// 5. Produccion de Glucosa por arbol con saturacion de Michaelis-Menten:
///    C_salida = C_max(copa) * Flujo_{N,W} / (K_m + Flujo_{N,W})
#[inline]
pub fn michaelis_menten_glucose(c_max: f32, flow_nw: f32, k_m: f32) -> f32 {
    if flow_nw <= 0.0 || c_max <= 0.0 {
        return 0.0;
    }
    let denom = k_m.max(1e-4) + flow_nw;
    c_max * (flow_nw / denom)
}

// ============================================================================
// Construccion, edicion y simulacion del grafo O(|V| + |E|)
// ============================================================================

impl MycelialNetwork {
    pub fn new_starter(balance: &Balance) -> Self {
        let mut net = Self {
            nodes: Vec::with_capacity(64),
            edges: Vec::with_capacity(96),
            trees: Vec::with_capacity(2),
            root_idx: 0,
            next_node_id: 1,
            next_edge_id: 1,
            telemetry: NetworkTelemetry::default(),
        };

        let root_pos = root_start_pos();
        let trees_pos = tree_positions();
        let ppm = balance.world.pixels_per_meter.max(1.0);

        let root_idx = net.add_node(
            root_pos,
            NodeKind::Raiz,
            Stock::new(
                balance.economy.initial_w,
                balance.economy.initial_n,
                balance.economy.initial_c,
            ),
            18.0,
            ppm,
        );
        net.root_idx = root_idx;

        let tree0_idx = net.add_node(
            trees_pos[0],
            NodeKind::Arbol { tree_idx: 0 },
            Stock::new(6.0, 6.0, 10.0),
            14.0,
            ppm,
        );
        let tree1_idx = net.add_node(
            trees_pos[1],
            NodeKind::Arbol { tree_idx: 1 },
            Stock::new(0.0, 0.0, 0.0),
            14.0,
            ppm,
        );

        net.trees.push(TreeState {
            name: "Roble Joven".to_string(),
            node_idx: tree0_idx,
            canopy_health: 0.62,
            last_flow_nw: 0.0,
            last_c_output: 0.0,
            last_litter_n_rate: 0.0,
        });
        net.trees.push(TreeState {
            name: "Sauce Seco".to_string(),
            node_idx: tree1_idx,
            canopy_health: 0.06,
            last_flow_nw: 0.0,
            last_c_output: 0.0,
            last_litter_n_rate: 0.0,
        });

        // Hifa inicial viva entre la Raiz y el Roble Joven para arrancar con flujo visible
        let pts = organic_bezier_points(root_pos, trees_pos[0], 1001);
        let length_m = bezier_arc_length(pts) / ppm;
        net.add_edge(
            root_idx,
            tree0_idx,
            pts,
            length_m,
            balance.physarum.d_initial * 1.15,
            12.0,
        );

        net.refresh_telemetry(0.0, 0.0, 0.0);
        net
    }

    pub fn add_node(
        &mut self,
        pos: Vec2,
        kind: NodeKind,
        stock: Stock,
        volume: f32,
        pixels_per_meter: f32,
    ) -> usize {
        let id = self.next_node_id;
        self.next_node_id += 1;
        let depth = ((surface_y_at(pos.x) - pos.y).max(0.0)) / pixels_per_meter.max(1.0);
        let node = NetworkNode {
            id,
            pos,
            kind,
            stock,
            volume,
            depth,
            hibernated: false,
            pressure_visual: 0.0,
            power_efficiency: 1.0,
        };
        self.nodes.push(Some(node));
        self.nodes.len() - 1
    }

    pub fn add_edge(
        &mut self,
        u: usize,
        v: usize,
        control_points_bezier: [Vec2; 4],
        length: f32,
        diameter: f32,
        build_cost_n: f32,
    ) -> Option<u32> {
        if u == v || self.has_edge_between(u, v) {
            return None;
        }
        let id = self.next_edge_id;
        self.next_edge_id += 1;
        self.edges.push(NetworkEdge {
            id,
            u,
            v,
            length: length.max(0.2),
            diameter,
            flow: 0.0,
            flow_w: 0.0,
            flow_n: 0.0,
            flow_c: 0.0,
            dominant: ResourceKind::Glucose,
            control_points_bezier,
            is_calcified: false,
            hibernated: false,
            build_cost_n,
            starve_timer: 0.0,
        });
        Some(id)
    }

    pub fn has_edge_between(&self, a: usize, b: usize) -> bool {
        self.edges
            .iter()
            .any(|e| (e.u == a && e.v == b) || (e.u == b && e.v == a))
    }

    pub fn total_nitrogen(&self) -> f32 {
        self.nodes
            .iter()
            .flatten()
            .map(|n| n.stock.n)
            .sum()
    }

    /// Descuenta costo en Nitrogeno de la red comenzando por el nodo origen y la Raiz.
    pub fn spend_nitrogen(&mut self, preferred_node: usize, cost: f32) -> bool {
        if self.total_nitrogen() + 1e-4 < cost {
            return false;
        }
        let mut remaining = cost;

        // 1. Primero desde el nodo origen
        if let Some(Some(n)) = self.nodes.get_mut(preferred_node) {
            let take = n.stock.n.min(remaining);
            n.stock.n -= take;
            remaining -= take;
        }
        // 2. Luego desde la Raiz primaria
        if remaining > 1e-4
            && let Some(Some(r)) = self.nodes.get_mut(self.root_idx)
        {
            let take = r.stock.n.min(remaining);
            r.stock.n -= take;
            remaining -= take;
        }
        // 3. Finalmente del resto de nodos conectados
        if remaining > 1e-4 {
            for slot in &mut self.nodes {
                if remaining <= 1e-4 {
                    break;
                }
                if let Some(n) = slot {
                    let take = n.stock.n.min(remaining);
                    n.stock.n -= take;
                    remaining -= take;
                }
            }
        }
        true
    }

    /// Poda la arista `edge_idx`, devuelve 80% de N y limpia nodos huerfanos temporales.
    pub fn prune_edge(&mut self, edge_idx: usize, refund_ratio: f32) -> Option<f32> {
        if edge_idx >= self.edges.len() {
            return None;
        }
        let edge = self.edges.remove(edge_idx);
        let refund = edge.build_cost_n * refund_ratio.clamp(0.0, 1.0);

        // Devolver biomasa al extremo que siga conectado o a la Raiz
        let target_node = if self.degree(edge.u) > 0 || edge.u == self.root_idx {
            edge.u
        } else if self.degree(edge.v) > 0 {
            edge.v
        } else {
            self.root_idx
        };
        if let Some(Some(n)) = self.nodes.get_mut(target_node) {
            n.stock.n += refund;
        }

        // Limpiar nodos Union/Organo completamente desconectados devolviendo su stock a Raiz
        let mut recycled_stock = Stock::default();
        for idx in [edge.u, edge.v] {
            if self.degree(idx) == 0
                && let Some(Some(node)) = self.nodes.get(idx)
                && matches!(
                    node.kind,
                    NodeKind::Union
                        | NodeKind::Extractor { .. }
                        | NodeKind::Esclerocio
                        | NodeKind::CorazonOsmotico
                )
            {
                recycled_stock.w += node.stock.w;
                recycled_stock.n += node.stock.n;
                recycled_stock.c += node.stock.c;
                self.nodes[idx] = None;
            }
        }
        if let Some(Some(root)) = self.nodes.get_mut(self.root_idx) {
            root.stock.w += recycled_stock.w;
            root.stock.n += recycled_stock.n;
            root.stock.c += recycled_stock.c;
        }

        Some(refund)
    }

    pub fn degree(&self, node_idx: usize) -> usize {
        self.edges
            .iter()
            .filter(|e| e.u == node_idx || e.v == node_idx)
            .count()
    }

    pub fn find_nearest_node(&self, pos: Vec2, max_dist: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, slot) in self.nodes.iter().enumerate() {
            let Some(node) = slot else { continue };
            let d = node.pos.distance(pos);
            if d <= max_dist && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn find_nearest_edge(&self, pos: Vec2, max_dist: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (idx, edge) in self.edges.iter().enumerate() {
            let mut min_d = f32::MAX;
            for s in 0..=16 {
                let t = s as f32 / 16.0;
                let p = eval_cubic_bezier(edge.control_points_bezier, t);
                min_d = min_d.min(p.distance(pos));
            }
            if min_d <= max_dist && best.map(|(_, bd)| min_d < bd).unwrap_or(true) {
                best = Some((idx, min_d));
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Evoluciona un nodo `Union` existente a `Esclerocio` o `CorazonOsmotico`.
    pub fn upgrade_union_node(
        &mut self,
        node_idx: usize,
        target_kind: NodeKind,
        balance: &Balance,
    ) -> Result<(), &'static str> {
        let extra_n = match target_kind {
            NodeKind::Esclerocio => balance.organs.esclerocio_extra_n,
            NodeKind::CorazonOsmotico => balance.organs.osmotico_extra_n,
            _ => return Err("Organo no valido"),
        };
        let Some(Some(node)) = self.nodes.get(node_idx) else {
            return Err("Nodo inexistente");
        };
        if node.kind != NodeKind::Union {
            return Err("Solo se pueden evolucionar nodos Union");
        }
        if !self.spend_nitrogen(node_idx, extra_n) {
            return Err("Nitrogeno insuficiente para evolucionar");
        }
        if let Some(Some(node_mut)) = self.nodes.get_mut(node_idx) {
            node_mut.kind = target_kind;
            node_mut.volume = match target_kind {
                NodeKind::Esclerocio => balance.organs.esclerocio_volume,
                NodeKind::CorazonOsmotico => 18.0,
                _ => node_mut.volume,
            };
        }
        Ok(())
    }

    /// Paso determinista completo (usa Primavera por defecto en tests unitarios sin SeasonState).
    #[allow(dead_code)]
    pub fn step(&mut self, dt: f32, balance: &Balance, soil: &mut SoilGrid) {
        let default_season = SeasonState::default();
        self.step_with_season(dt, balance, soil, &default_season);
    }

    /// Paso determinista completo de simulacion (FixedUpdate a 30 Hz), complejidad O(|V| + |E|).
    pub fn step_with_season(
        &mut self,
        dt: f32,
        balance: &Balance,
        soil: &mut SoilGrid,
        season: &SeasonState,
    ) {
        if dt <= 0.0 {
            return;
        }

        if season.current == Season::Spring {
            soil.recharge_shallow_water_deposits(balance.seasons.spring_w_recharge_per_sec * dt);
        }

        let mut c_produced_tick = 0.0;
        let mut c_upkeep_tick = 0.0;

        // 1. Subsidio basal Zero-Softlock en Raiz + Extraccion/Bombeo alimentados por Glucosa (C)
        for slot in &mut self.nodes {
            let Some(node) = slot else { continue };
            match node.kind {
                NodeKind::Raiz => {
                    let add_c = balance.metabolism.root_basal_c_subsidy * dt;
                    node.stock.c = (node.stock.c + add_c).min(balance.extraction.node_capacity_c);
                    c_produced_tick += add_c;
                    node.power_efficiency = 1.0;
                }
                NodeKind::Extractor { deposit_idx } => {
                    if !node.hibernated {
                        let c_rate = balance.extraction.c_cost_base
                            + balance.extraction.c_cost_per_meter * node.depth;
                        let c_need = (c_rate * dt).max(0.0);
                        let c_paid = node.stock.c.min(c_need);
                        node.stock.c = (node.stock.c - c_paid).max(0.0);
                        c_upkeep_tick += c_paid;

                        let eff = if c_need > 1e-6 {
                            (c_paid / c_need).clamp(balance.extraction.min_unpowered_efficiency, 1.0)
                        } else {
                            1.0
                        };
                        node.power_efficiency = eff;

                        let req_w = balance.extraction.rate_w * eff * dt;
                        let req_n = balance.extraction.rate_n * eff * dt;
                        let trickle = balance.extraction.deposit_min_trickle_ratio;
                        let kind = soil.deposits.get(deposit_idx).map(|d| d.kind);
                        match kind {
                            Some(DepositKind::Water) => {
                                let room = (balance.extraction.node_capacity_w - node.stock.w).max(0.0);
                                let (_, got) = soil.extract_from_deposit(deposit_idx, req_w.min(room), trickle);
                                node.stock.w += got;
                            }
                            Some(DepositKind::Nitrogen) => {
                                let room = (balance.extraction.node_capacity_n - node.stock.n).max(0.0);
                                let (_, got) = soil.extract_from_deposit(deposit_idx, req_n.min(room), trickle);
                                node.stock.n += got;
                            }
                            None => {}
                        }
                    } else {
                        node.power_efficiency = 0.0;
                    }
                }
                NodeKind::CorazonOsmotico => {
                    if !node.hibernated {
                        let c_need = (balance.organs.osmotico_c_cost * dt).max(0.0);
                        let c_paid = node.stock.c.min(c_need);
                        node.stock.c = (node.stock.c - c_paid).max(0.0);
                        c_upkeep_tick += c_paid;
                        node.power_efficiency = if c_need > 1e-6 {
                            (c_paid / c_need).clamp(0.15, 1.0)
                        } else {
                            1.0
                        };
                    } else {
                        node.power_efficiency = 0.0;
                    }
                }
                NodeKind::Esclerocio => {
                    let mult = balance.organs.esclerocio_cap_mult.max(1.0);
                    node.stock.w = node.stock.w.min(balance.extraction.node_capacity_w * mult);
                    node.stock.n = node.stock.n.min(balance.extraction.node_capacity_n * mult);
                    node.stock.c = node.stock.c.min(balance.extraction.node_capacity_c * mult);
                    node.power_efficiency = 1.0;
                }
                NodeKind::Union | NodeKind::Arbol { .. } => {
                    node.power_efficiency = 1.0;
                }
            }
        }

        // 2. Trueque micorrizico en arboles (Michaelis-Menten + modulacion estacional + hojarasca)
        let c_max_mult = season.current.c_max_multiplier(balance);
        let litter_mult = season.current.litter_multiplier(balance);

        for tree in &mut self.trees {
            let Some(Some(node)) = self.nodes.get_mut(tree.node_idx) else {
                continue;
            };
            let tree_x = node.pos.x;

            // Evaporacion superficial en verano
            if season.current == Season::Summer {
                let evap = (balance.seasons.summer_evap_per_sec * dt).min(node.stock.w);
                node.stock.w -= evap;
            }

            let w_use = (node.stock.w * balance.trees.uptake_rate)
                .min(balance.trees.max_uptake_per_sec);
            let n_use = (node.stock.n * balance.trees.uptake_rate)
                .min(balance.trees.max_uptake_per_sec);

            let flow_nw = if w_use + n_use > 1e-4 {
                2.0 * (w_use * n_use) / (w_use + n_use)
            } else {
                0.0
            };

            let w_spent = (w_use * dt).min(node.stock.w);
            let n_spent = (n_use * dt).min(node.stock.n);
            node.stock.w -= w_spent;
            node.stock.n -= n_spent;

            let c_max = tree.c_max(balance.trees.c_max_base) * c_max_mult;
            let c_rate = michaelis_menten_glucose(c_max, flow_nw, balance.trees.k_m);
            let c_gain = c_rate * dt;
            node.stock.c = (node.stock.c + c_gain).min(balance.extraction.node_capacity_c);
            c_produced_tick += c_gain;

            tree.last_flow_nw = flow_nw;
            tree.last_c_output = c_rate;

            if season.current != Season::Winter {
                if flow_nw > 0.25 {
                    let growth = balance.trees.canopy_growth_rate * (flow_nw / (flow_nw + 2.5)) * dt;
                    tree.canopy_health = (tree.canopy_health + growth).clamp(0.05, 1.0);
                } else {
                    tree.canopy_health =
                        (tree.canopy_health - balance.trees.canopy_decay_rate * dt).clamp(0.05, 1.0);
                }
            }

            if tree.canopy_health > 0.20 {
                let litter_soil_rate =
                    balance.trees.litter_n_to_soil_per_sec * tree.canopy_health * litter_mult;
                let litter_collar_rate =
                    balance.trees.litter_n_to_collar_per_sec * tree.canopy_health * litter_mult;
                soil.recharge_nearest_nitrogen_deposit(tree_x, litter_soil_rate * dt);
                node.stock.n =
                    (node.stock.n + litter_collar_rate * dt).min(balance.extraction.node_capacity_n);
                tree.last_litter_n_rate = litter_soil_rate + litter_collar_rate;
            } else {
                tree.last_litter_n_rate = 0.0;
            }
        }

        // 3. Flujo por presion y Poiseuille acotado con conservacion estricta de masa
        self.step_resource_channel(dt, balance, ResourceKind::Water);
        self.step_resource_channel(dt, balance, ResourceKind::Nitrogen);
        self.step_resource_channel(dt, balance, ResourceKind::Glucose);

        // 4. Auto-refuerzo Physarum + Mantenimiento Kleiber + Hibernacion sin game over
        let mut active_incident = vec![0usize; self.nodes.len()];
        let mut total_incident = vec![0usize; self.nodes.len()];

        for edge in &mut self.edges {
            total_incident[edge.u] += 1;
            total_incident[edge.v] += 1;

            let c_u = self.nodes[edge.u].as_ref().map(|n| n.stock.c).unwrap_or(0.0);
            let c_v = self.nodes[edge.v].as_ref().map(|n| n.stock.c).unwrap_or(0.0);

            if edge.hibernated {
                edge.flow = 0.0;
                edge.flow_w = 0.0;
                edge.flow_n = 0.0;
                edge.flow_c = 0.0;

                // Despertar automatico cuando se restaura la presion de Glucosa en algun extremo
                if c_u >= balance.metabolism.wake_c_threshold
                    || c_v >= balance.metabolism.wake_c_threshold
                {
                    edge.hibernated = false;
                    edge.starve_timer = 0.0;
                } else {
                    continue;
                }
            }

            // Determinar recurso dominante para el shader HDR
            let aw = edge.flow_w.abs();
            let an = edge.flow_n.abs();
            let ac = edge.flow_c.abs();
            if ac >= aw && ac >= an && ac > 0.01 {
                edge.dominant = ResourceKind::Glucose;
                edge.flow = edge.flow_c;
            } else if an >= aw && an > 0.01 {
                edge.dominant = ResourceKind::Nitrogen;
                edge.flow = edge.flow_n;
            } else {
                edge.dominant = ResourceKind::Water;
                edge.flow = edge.flow_w;
            }

            // Physarum: el caudal total engrosa autopistas activas y atrofia las ociosas
            let abs_total_flow = aw + an + ac;
            edge.diameter = physarum_diameter_step(
                edge.diameter,
                abs_total_flow,
                dt,
                balance.physarum.alpha,
                balance.physarum.k_half,
                balance.physarum.mu,
                balance.physarum.d_min,
                balance.physarum.d_max,
                edge.is_calcified,
            );

            // Mantenimiento metabolico sublineal (Ley de Kleiber)
            let upkeep_cost = kleiber_upkeep(edge.length, edge.diameter, balance.metabolism.kleiber_k_m) * dt;
            let avail_total = c_u + c_v;
            if avail_total >= upkeep_cost {
                let take_u = (upkeep_cost * 0.5).min(c_u);
                let rem = upkeep_cost - take_u;
                let take_v = rem.min(c_v);
                let rem2 = rem - take_v;
                if let Some(nu) = self.nodes[edge.u].as_mut() {
                    nu.stock.c = (nu.stock.c - take_u - rem2).max(0.0);
                }
                if let Some(nv) = self.nodes[edge.v].as_mut() {
                    nv.stock.c = (nv.stock.c - take_v).max(0.0);
                }
                c_upkeep_tick += upkeep_cost;
                edge.starve_timer = (edge.starve_timer - dt * 2.0).max(0.0);
                active_incident[edge.u] += 1;
                active_incident[edge.v] += 1;
            } else {
                // Sin suficiente C: consumir lo poco disponible y avanzar temporizador a hibernacion
                if let Some(nu) = self.nodes[edge.u].as_mut() {
                    c_upkeep_tick += nu.stock.c;
                    nu.stock.c = 0.0;
                }
                if let Some(nv) = self.nodes[edge.v].as_mut() {
                    c_upkeep_tick += nv.stock.c;
                    nv.stock.c = 0.0;
                }
                edge.starve_timer += dt;
                if edge.starve_timer >= balance.metabolism.hibernation_grace_secs {
                    edge.hibernated = true;
                    edge.flow = 0.0;
                    edge.flow_w = 0.0;
                    edge.flow_n = 0.0;
                    edge.flow_c = 0.0;
                } else {
                    active_incident[edge.u] += 1;
                    active_incident[edge.v] += 1;
                }
            }
        }

        // Actualizar estado hibernado y presion visual de nodos
        for (i, slot) in self.nodes.iter_mut().enumerate() {
            let Some(node) = slot else { continue };
            node.hibernated =
                node.kind != NodeKind::Raiz && total_incident[i] > 0 && active_incident[i] == 0;
            let total_s = node.stock.w + node.stock.n + node.stock.c;
            node.pressure_visual = (total_s / (node.volume * 12.0)).clamp(0.0, 1.5);
        }

        self.refresh_telemetry(dt, c_produced_tick / dt, c_upkeep_tick / dt);
    }

    /// Resuelve transporte para un canal de recurso garantizando conservacion estricta de masa.
    pub fn step_resource_channel(&mut self, dt: f32, balance: &Balance, kind: ResourceKind) {
        let n_nodes = self.nodes.len();
        let n_edges = self.edges.len();
        if n_edges == 0 {
            return;
        }

        let mut desired = vec![0.0_f32; n_edges];
        let mut outgoing = vec![0.0_f32; n_nodes];

        for (ei, edge) in self.edges.iter().enumerate() {
            if edge.hibernated {
                continue;
            }
            let (Some(nu), Some(nv)) = (&self.nodes[edge.u], &self.nodes[edge.v]) else {
                continue;
            };

            let (p_u, p_v, s_u, s_v) = match kind {
                ResourceKind::Water => {
                    let pump_u = pump_for_node(nu, balance, ResourceKind::Water);
                    let pump_v = pump_for_node(nv, balance, ResourceKind::Water);
                    let pu = nodal_pressure(nu.stock.w, nu.volume, pump_u, nu.depth, balance.flow.rho_g);
                    let pv = nodal_pressure(nv.stock.w, nv.volume, pump_v, nv.depth, balance.flow.rho_g);
                    (pu, pv, nu.stock.w, nv.stock.w)
                }
                ResourceKind::Nitrogen => {
                    // Reserva protegida en Raiz: solo fluye hacia afuera el excedente sobre root_protected_n_reserve
                    let n_u = transferable_nitrogen(nu, balance);
                    let n_v = transferable_nitrogen(nv, balance);
                    // El agua aporta presion turgente para elevar Nitrogeno contra gravedad
                    let turgor_u = (nu.stock.w / nu.volume) * balance.flow.w_turgor_boost;
                    let turgor_v = (nv.stock.w / nv.volume) * balance.flow.w_turgor_boost;
                    let pump_u = pump_for_node(nu, balance, ResourceKind::Nitrogen) + turgor_u;
                    let pump_v = pump_for_node(nv, balance, ResourceKind::Nitrogen) + turgor_v;
                    let pu = nodal_pressure(n_u, nu.volume, pump_u, nu.depth, balance.flow.rho_g);
                    let pv = nodal_pressure(n_v, nv.volume, pump_v, nv.depth, balance.flow.rho_g);
                    (pu, pv, n_u, n_v)
                }
                ResourceKind::Glucose => {
                    let g_c = balance.flow.rho_g * balance.flow.c_gravity_factor;
                    let pump_u = pump_for_node(nu, balance, ResourceKind::Glucose);
                    let pump_v = pump_for_node(nv, balance, ResourceKind::Glucose);
                    let pu = nodal_pressure(nu.stock.c, nu.volume, pump_u, nu.depth, g_c);
                    let pv = nodal_pressure(nv.stock.c, nv.volume, pump_v, nv.depth, g_c);
                    (pu, pv, nu.stock.c, nv.stock.c)
                }
                ResourceKind::Minerals => (0.0, 0.0, 0.0, 0.0),
            };

            let q = poiseuille_flow(
                p_u,
                p_v,
                edge.diameter,
                edge.length,
                balance.flow.k_f,
                balance.flow.c_q,
            );

            // Limite de estabilidad numerica para evitar oscilacion cuando k_f es alto
            let eq_limit = ((p_u - p_v).abs() / (1.0 / nu.volume.max(1e-4) + 1.0 / nv.volume.max(1e-4))) * 0.48;
            let raw_delta = q * dt;
            let clamped = if raw_delta > 0.0 {
                raw_delta.min(eq_limit).min(s_u)
            } else {
                -((-raw_delta).min(eq_limit).min(s_v))
            };

            desired[ei] = clamped;
            if clamped > 0.0 {
                outgoing[edge.u] += clamped;
            } else if clamped < 0.0 {
                outgoing[edge.v] += -clamped;
            }
        }

        // Factor de escala por nodo: ningun nodo envia mas masa de la que posee
        let mut scale = vec![1.0_f32; n_nodes];
        for (ni, &out_sum) in outgoing.iter().enumerate() {
            if out_sum > 1e-6
                && let Some(node) = &self.nodes[ni]
            {
                let avail = match kind {
                    ResourceKind::Water => node.stock.w,
                    ResourceKind::Nitrogen => transferable_nitrogen(node, balance),
                    ResourceKind::Glucose => node.stock.c,
                    ResourceKind::Minerals => 0.0,
                };
                if out_sum > avail {
                    scale[ni] = (avail / out_sum).clamp(0.0, 1.0);
                }
            }
        }

        // Aplicar transferencia simetrica (conservacion exacta: -delta en origen, +delta en destino)
        for (ei, edge) in self.edges.iter_mut().enumerate() {
            let d = desired[ei];
            let actual = if d > 0.0 {
                d * scale[edge.u]
            } else if d < 0.0 {
                d * scale[edge.v]
            } else {
                0.0
            };

            if actual.abs() > 1e-9 {
                match kind {
                    ResourceKind::Water => {
                        if let Some(nu) = self.nodes[edge.u].as_mut() {
                            nu.stock.w -= actual;
                        }
                        if let Some(nv) = self.nodes[edge.v].as_mut() {
                            nv.stock.w += actual;
                        }
                    }
                    ResourceKind::Nitrogen => {
                        if let Some(nu) = self.nodes[edge.u].as_mut() {
                            nu.stock.n -= actual;
                        }
                        if let Some(nv) = self.nodes[edge.v].as_mut() {
                            nv.stock.n += actual;
                        }
                    }
                    ResourceKind::Glucose => {
                        if let Some(nu) = self.nodes[edge.u].as_mut() {
                            nu.stock.c -= actual;
                        }
                        if let Some(nv) = self.nodes[edge.v].as_mut() {
                            nv.stock.c += actual;
                        }
                    }
                    ResourceKind::Minerals => {}
                }
            }

            let flow_rate = actual / dt;
            match kind {
                ResourceKind::Water => edge.flow_w = flow_rate,
                ResourceKind::Nitrogen => edge.flow_n = flow_rate,
                ResourceKind::Glucose => edge.flow_c = flow_rate,
                ResourceKind::Minerals => {}
            }
        }
    }

    fn refresh_telemetry(&mut self, dt: f32, c_prod: f32, c_upkeep: f32) {
        let mut w = 0.0;
        let mut n = 0.0;
        let mut c = 0.0;
        for node in self.nodes.iter().flatten() {
            w += node.stock.w;
            n += node.stock.n;
            c += node.stock.c;
        }

        if dt > 0.0 {
            let alpha = (dt * 2.5).clamp(0.02, 0.35);
            let rw = (w - self.telemetry.total_w) / dt;
            let rn = (n - self.telemetry.total_n) / dt;
            let rc = (c - self.telemetry.total_c) / dt;
            self.telemetry.rate_w += (rw - self.telemetry.rate_w) * alpha;
            self.telemetry.rate_n += (rn - self.telemetry.rate_n) * alpha;
            self.telemetry.rate_c += (rc - self.telemetry.rate_c) * alpha;
            self.telemetry.c_prod_rate += (c_prod - self.telemetry.c_prod_rate) * alpha;
            self.telemetry.c_upkeep_rate += (c_upkeep - self.telemetry.c_upkeep_rate) * alpha;
        }

        self.telemetry.total_w = w;
        self.telemetry.total_n = n;
        self.telemetry.total_c = c;

        let mut active = 0usize;
        let mut hib = 0usize;
        let mut d_sum = 0.0;
        for e in &self.edges {
            if e.hibernated {
                hib += 1;
            } else {
                active += 1;
                d_sum += e.diameter;
            }
        }
        self.telemetry.active_edges = active;
        self.telemetry.hibernated_edges = hib;
        self.telemetry.avg_diameter = if active > 0 { d_sum / active as f32 } else { 0.0 };

        self.telemetry.sample_accum += dt;
        if self.telemetry.sample_accum >= 0.4 || self.telemetry.history.is_empty() {
            self.telemetry.sample_accum = 0.0;
            self.telemetry.history.push_back(TelemetrySample {
                total_c: c,
                c_prod_rate: self.telemetry.c_prod_rate,
                c_upkeep_rate: self.telemetry.c_upkeep_rate,
            });
            while self.telemetry.history.len() > 160 {
                self.telemetry.history.pop_front();
            }
        }
    }
}

#[inline]
fn transferable_nitrogen(node: &NetworkNode, balance: &Balance) -> f32 {
    if node.kind == NodeKind::Raiz {
        (node.stock.n - balance.economy.root_protected_n_reserve).max(0.0)
    } else {
        node.stock.n
    }
}

fn pump_for_node(node: &NetworkNode, balance: &Balance, kind: ResourceKind) -> f32 {
    match (node.kind, kind) {
        (NodeKind::Raiz, _) => balance.flow.root_pump,
        (NodeKind::Extractor { .. }, ResourceKind::Water | ResourceKind::Nitrogen) => {
            balance.flow.extractor_pump * node.power_efficiency.clamp(0.15, 1.0)
        }
        (NodeKind::CorazonOsmotico, ResourceKind::Water | ResourceKind::Nitrogen) => {
            balance.organs.osmotico_pump * node.power_efficiency.clamp(0.15, 1.0)
        }
        (NodeKind::Arbol { .. }, ResourceKind::Glucose) => balance.flow.root_pump * 0.9,
        _ => 0.0,
    }
}

pub fn bezier_arc_length(pts: [Vec2; 4]) -> f32 {
    let steps = 24usize;
    let mut len = 0.0;
    let mut prev = pts[0];
    for i in 1..=steps {
        let p = eval_cubic_bezier(pts, i as f32 / steps as f32);
        len += p.distance(prev);
        prev = p;
    }
    len
}

pub fn network_fixed_update_system(
    time: Res<Time<Fixed>>,
    balance: Res<Balance>,
    mut network: ResMut<MycelialNetwork>,
    mut soil: ResMut<SoilGrid>,
    mut season: ResMut<SeasonState>,
) {
    let dt = time.delta_secs();
    network.step_with_season(dt, &balance, &mut soil, &season);
    let total_flow: f32 = network
        .edges
        .iter()
        .filter(|e| !e.hibernated)
        .map(|e| e.flow_w.abs() + e.flow_n.abs() + e.flow_c.abs())
        .sum();
    season.advance(dt, total_flow, network.telemetry.active_edges);
}

// ============================================================================
// Pruebas unitarias obligatorias de Fase 1
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_two_node_network(stock_a: Stock, stock_b: Stock, diameter: f32, length: f32) -> MycelialNetwork {
        let mut net = MycelialNetwork {
            nodes: Vec::new(),
            edges: Vec::new(),
            trees: Vec::new(),
            root_idx: 0,
            next_node_id: 1,
            next_edge_id: 1,
            telemetry: NetworkTelemetry::default(),
        };
        let a = net.add_node(Vec2::new(0.0, 200.0), NodeKind::Union, stock_a, 10.0, 64.0);
        let b = net.add_node(Vec2::new(128.0, 200.0), NodeKind::Union, stock_b, 12.0, 64.0);
        net.add_edge(
            a,
            b,
            [
                Vec2::new(0.0, 200.0),
                Vec2::new(42.0, 200.0),
                Vec2::new(86.0, 200.0),
                Vec2::new(128.0, 200.0),
            ],
            length,
            diameter,
            10.0,
        );
        net
    }

    #[test]
    fn test_mass_conservation_two_nodes() {
        let balance = Balance::default();
        let mut net = make_two_node_network(
            Stock::new(80.0, 50.0, 40.0),
            Stock::new(10.0, 5.0, 15.0),
            1.2,
            2.0,
        );

        let initial_w = net.nodes[0].as_ref().unwrap().stock.w + net.nodes[1].as_ref().unwrap().stock.w;
        let initial_n = net.nodes[0].as_ref().unwrap().stock.n + net.nodes[1].as_ref().unwrap().stock.n;
        let initial_c = net.nodes[0].as_ref().unwrap().stock.c + net.nodes[1].as_ref().unwrap().stock.c;

        for _ in 0..120 {
            net.step_resource_channel(1.0 / 30.0, &balance, ResourceKind::Water);
            net.step_resource_channel(1.0 / 30.0, &balance, ResourceKind::Nitrogen);
            net.step_resource_channel(1.0 / 30.0, &balance, ResourceKind::Glucose);
        }

        let final_w = net.nodes[0].as_ref().unwrap().stock.w + net.nodes[1].as_ref().unwrap().stock.w;
        let final_n = net.nodes[0].as_ref().unwrap().stock.n + net.nodes[1].as_ref().unwrap().stock.n;
        let final_c = net.nodes[0].as_ref().unwrap().stock.c + net.nodes[1].as_ref().unwrap().stock.c;

        assert!((final_w - initial_w).abs() < 1e-4, "W no conservada: {initial_w} vs {final_w}");
        assert!((final_n - initial_n).abs() < 1e-4, "N no conservada: {initial_n} vs {final_n}");
        assert!((final_c - initial_c).abs() < 1e-4, "C no conservada: {initial_c} vs {final_c}");
        // Verificar que efectivamente hubo flujo del nodo mas lleno al mas vacio
        assert!(net.nodes[1].as_ref().unwrap().stock.w > 15.0);
    }

    #[test]
    fn test_poiseuille_capacity_clamp_d2() {
        let k_f = 50.0;
        let c_q = 12.0;
        let diameter = 1.5;
        let length = 0.5;
        let q_max = c_q * diameter * diameter; // 27.0

        // Gradiente extremo positivo debe quedar acotado exactamente a +c_q * D^2
        let q_pos = poiseuille_flow(10_000.0, 0.0, diameter, length, k_f, c_q);
        assert!((q_pos - q_max).abs() < 1e-5, "esperado {q_max}, obtenido {q_pos}");

        // Gradiente extremo negativo debe quedar acotado exactamente a -c_q * D^2
        let q_neg = poiseuille_flow(0.0, 10_000.0, diameter, length, k_f, c_q);
        assert!((q_neg + q_max).abs() < 1e-5, "esperado -{q_max}, obtenido {q_neg}");

        // Gradiente moderado no saturado debe respetar la pendiente lineal k_f * D^2 / L
        let dp = 0.1;
        let expected = (k_f * diameter * diameter / length) * dp;
        let q_mid = poiseuille_flow(dp, 0.0, diameter, length, k_f, c_q);
        assert!((q_mid - expected).abs() < 1e-5);
    }

    #[test]
    fn test_michaelis_menten_saturation() {
        let c_max = 12.0;
        let k_m = 6.0;

        // Flujo nulo -> produccion nula
        assert_eq!(michaelis_menten_glucose(c_max, 0.0, k_m), 0.0);
        assert_eq!(michaelis_menten_glucose(c_max, -5.0, k_m), 0.0);

        // En Flujo == K_m -> exactamente C_max / 2
        let half = michaelis_menten_glucose(c_max, k_m, k_m);
        assert!((half - c_max * 0.5).abs() < 1e-5, "esperado {}, obtenido {half}", c_max * 0.5);

        // Monotonicidad y saturacion asintotica estrictamente < C_max
        let low = michaelis_menten_glucose(c_max, 2.0, k_m);
        let high = michaelis_menten_glucose(c_max, 100.0, k_m);
        let huge = michaelis_menten_glucose(c_max, 1_000_000.0, k_m);
        assert!(low < half && half < high && high < huge);
        assert!(huge <= c_max && huge > c_max * 0.999);
    }

    #[test]
    fn test_physarum_reinforces_and_atrophies() {
        let b = Balance::default().physarum;
        let d0 = b.d_initial;
        let d_busy = physarum_diameter_step(d0, 20.0, 1.0, b.alpha, b.k_half, b.mu, b.d_min, b.d_max, false);
        let d_idle = physarum_diameter_step(d0, 0.0, 1.0, b.alpha, b.k_half, b.mu, b.d_min, b.d_max, false);
        let d_calc = physarum_diameter_step(d0, 0.0, 1.0, b.alpha, b.k_half, b.mu, b.d_min, b.d_max, true);

        assert!(d_busy > d0, "trafico alto debe engrosar la hifa");
        assert!(d_idle < d0, "hifa ociosa sin calcificar debe atrofiarse");
        assert!((d_calc - d0).abs() < 1e-6, "hifa calcificada no debe atrofiarse");
    }

    #[test]
    fn test_hibernation_and_prune_refund() {
        let balance = Balance::default();
        let mut soil = SoilGrid::generate();
        let mut net = make_two_node_network(
            Stock::new(0.0, 10.0, 0.0),
            Stock::new(0.0, 10.0, 0.0),
            1.0,
            4.0,
        );
        // Avanzar mas alla del periodo de gracia sin C -> la arista debe hibernar sin panic
        for _ in 0..90 {
            net.step(1.0 / 30.0, &balance, &mut soil);
        }
        assert!(net.edges[0].hibernated, "arista sin C debe hibernar");
        assert_eq!(net.edges[0].flow, 0.0);

        // Podar devuelve exactamente 80% de build_cost_n (10.0 -> 8.0)
        let refund = net.prune_edge(0, balance.economy.prune_refund_ratio).unwrap();
        assert!((refund - 8.0).abs() < 1e-5);
    }

    #[test]
    fn test_root_protected_n_reserve() {
        let balance = Balance::default();
        let mut soil = SoilGrid::generate();
        let mut net = MycelialNetwork::new_starter(&balance);

        // Simular 60 segundos completos sin conectar ningun extractor:
        // el Roble Joven NO debe drenar la reserva protegida de N de la Raiz.
        for _ in 0..(60 * 30) {
            net.step(1.0 / 30.0, &balance, &mut soil);
        }
        let root_n = net.nodes[net.root_idx].as_ref().unwrap().stock.n;
        assert!(
            root_n + 1e-3 >= balance.economy.root_protected_n_reserve,
            "La Raiz perdio su reserva protegida: {root_n} < {}",
            balance.economy.root_protected_n_reserve
        );
        // Pero el jugador SI puede gastar esa reserva para construir
        assert!(net.spend_nitrogen(net.root_idx, 20.0));
    }

    #[test]
    fn test_deposit_factorio_trickle_and_litter() {
        let balance = Balance::default();
        let mut soil = SoilGrid::generate();
        // Vaciar el deposito 0 (Agua) por completo
        soil.deposits[0].remaining = 0.0;
        let (_, trickle) = soil.extract_from_deposit(0, 10.0, balance.extraction.deposit_min_trickle_ratio);
        assert!(
            (trickle - 1.5).abs() < 1e-4,
            "Goteo renovable 15% esperado 1.5, obtenido {trickle}"
        );

        // Reciclaje de hojarasca recarga veta de Nitrogeno agotada
        soil.deposits[1].remaining = 10.0;
        soil.recharge_nearest_nitrogen_deposit(170.0, 5.0);
        assert!((soil.deposits[1].remaining - 15.0).abs() < 1e-4);
    }

    #[test]
    fn test_extractor_glucose_power_scaling() {
        let balance = Balance::default();
        let mut soil = SoilGrid::generate();
        let mut net = MycelialNetwork::new_starter(&balance);

        // Extractor profundo sin Glucosa -> cae a eficiencia minima (20%)
        let ext_unpowered = net.add_node(
            Vec2::new(-640.0, -455.0),
            NodeKind::Extractor { deposit_idx: 5 },
            Stock::new(0.0, 0.0, 0.0),
            12.0,
            64.0,
        );
        // Extractor profundo con Glucosa abundante -> rinde al 100%
        let ext_powered = net.add_node(
            Vec2::new(625.0, -470.0),
            NodeKind::Extractor { deposit_idx: 7 },
            Stock::new(0.0, 0.0, 50.0),
            12.0,
            64.0,
        );

        net.step(1.0 / 30.0, &balance, &mut soil);

        let n_low = net.nodes[ext_unpowered].as_ref().unwrap();
        let n_high = net.nodes[ext_powered].as_ref().unwrap();

        assert!(
            (n_low.power_efficiency - balance.extraction.min_unpowered_efficiency).abs() < 1e-3,
            "eficiencia sin C esperada {}, obtenida {}",
            balance.extraction.min_unpowered_efficiency,
            n_low.power_efficiency
        );
        assert!((n_high.power_efficiency - 1.0).abs() < 1e-3);
        assert!(n_high.stock.w > n_low.stock.w * 4.0);
        assert!(n_high.stock.c < 50.0, "extractor profundo debe consumir C");
    }

    #[test]
    fn test_winter_dormancy_and_esclerocio_upgrade() {
        let balance = Balance::default();
        let mut soil = SoilGrid::generate();
        let mut net = MycelialNetwork::new_starter(&balance);

        let union_idx = net.add_node(
            Vec2::new(60.0, 260.0),
            NodeKind::Union,
            Stock::default(),
            10.0,
            64.0,
        );
        assert!(net.upgrade_union_node(union_idx, NodeKind::Esclerocio, &balance).is_ok());
        assert_eq!(net.nodes[union_idx].as_ref().unwrap().kind, NodeKind::Esclerocio);
        assert!((net.nodes[union_idx].as_ref().unwrap().volume - balance.organs.esclerocio_volume).abs() < 1e-4);

        let mut winter = SeasonState::default();
        winter.current = Season::Winter;
        net.step_with_season(1.0 / 30.0, &balance, &mut soil, &winter);
        let winter_c_out = net.trees[0].last_c_output;

        let mut summer = SeasonState::default();
        summer.current = Season::Summer;
        net.step_with_season(1.0 / 30.0, &balance, &mut soil, &summer);
        let summer_c_out = net.trees[0].last_c_output;

        assert!(
            summer_c_out > winter_c_out * 10.0,
            "Verano ({summer_c_out}) debe producir mucho mas C que Invierno ({winter_c_out})"
        );
    }
}
