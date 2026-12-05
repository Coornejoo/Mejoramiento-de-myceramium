use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locus1 {
    #[default]
    Estandar,
    Litofaga,
    Hidrofila,
}

impl Locus1 {
    pub fn label(self) -> &'static str {
        match self {
            Locus1::Estandar => "Estandar",
            Locus1::Litofaga => "Litofaga (Perfora Roca)",
            Locus1::Hidrofila => "Hidrofila (Freatica)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Locus1::Estandar => "Sin modificadores",
            Locus1::Litofaga => "Atraviesa roca dura (2.2x N en roca), +30% M | -15% W",
            Locus1::Hidrofila => "+40% extraccion W | -20% extraccion N",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locus2 {
    #[default]
    Elastico,
    Rizomorfo,
    Austero,
}

impl Locus2 {
    pub fn label(self) -> &'static str {
        match self {
            Locus2::Elastico => "Elastico",
            Locus2::Rizomorfo => "Rizomorfo (Autopista)",
            Locus2::Austero => "Austero (Bajo Upkeep)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Locus2::Elastico => "Sin modificadores",
            Locus2::Rizomorfo => "+45% diametro max y +30% capacidad c_q | +25% upkeep",
            Locus2::Austero => "-35% upkeep Kleiber | -20% capacidad c_q",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locus3 {
    #[default]
    Mutualista,
    Esclerotica,
    Depredadora,
}

impl Locus3 {
    pub fn label(self) -> &'static str {
        match self {
            Locus3::Mutualista => "Mutualista",
            Locus3::Esclerotica => "Esclerotica",
            Locus3::Depredadora => "Depredadora",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Locus3::Mutualista => "+25% C_max arboreo y +40% hojarasca | -20% bombeo extractor",
            Locus3::Esclerotica => "+65% capacidad en Esclerocio | -15% alpha Physarum",
            Locus3::Depredadora => "+50% radio y +50% N en Hongo Carnivoro | -15% C_max arboreo",
        }
    }
}

#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneticsState {
    pub locus1: Locus1,
    pub locus2: Locus2,
    pub locus3: Locus3,
}

impl GeneticsState {
    #[inline]
    pub fn can_pierce_rock(&self) -> bool {
        self.locus1 == Locus1::Litofaga
    }

    #[inline]
    pub fn water_extract_mult(&self) -> f32 {
        match self.locus1 {
            Locus1::Estandar => 1.0,
            Locus1::Litofaga => 0.85,
            Locus1::Hidrofila => 1.40,
        }
    }

    #[inline]
    pub fn nitrogen_extract_mult(&self) -> f32 {
        match self.locus1 {
            Locus1::Hidrofila => 0.80,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn mineral_extract_mult(&self) -> f32 {
        match self.locus1 {
            Locus1::Litofaga => 1.30,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn cq_mult(&self) -> f32 {
        match self.locus2 {
            Locus2::Elastico => 1.0,
            Locus2::Rizomorfo => 1.30,
            Locus2::Austero => 0.80,
        }
    }

    #[inline]
    pub fn d_max_mult(&self) -> f32 {
        match self.locus2 {
            Locus2::Rizomorfo => 1.45,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn kleiber_mult(&self) -> f32 {
        match self.locus2 {
            Locus2::Elastico => 1.0,
            Locus2::Rizomorfo => 1.25,
            Locus2::Austero => 0.65,
        }
    }

    #[inline]
    pub fn tree_c_max_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Mutualista => 1.25,
            Locus3::Esclerotica => 1.0,
            Locus3::Depredadora => 0.85,
        }
    }

    #[inline]
    pub fn litter_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Mutualista => 1.40,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn extractor_pump_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Mutualista => 0.80,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn esclerocio_cap_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Esclerotica => 1.65,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn physarum_alpha_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Esclerotica => 0.85,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn carnivoro_radius_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Depredadora => 1.50,
            _ => 1.0,
        }
    }

    #[inline]
    pub fn carnivoro_yield_mult(&self) -> f32 {
        match self.locus3 {
            Locus3::Depredadora => 1.50,
            _ => 1.0,
        }
    }
}
