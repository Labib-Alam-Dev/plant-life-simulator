//! Reads `data/species.toml`.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::types::{Genes, Species};

/// The values match the zones made by `sim/terrain.blood`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Habitat {
    Loam = 0,
    Sand = 1,
    Peat = 2,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpeciesInfo {
    pub name: String,
    pub latin: String,
    pub habitat: Habitat,
    pub traits: Species,
    /// The evolved growth pattern of its mature trees.
    pub genes: Genes,
}

#[derive(Deserialize)]
struct File {
    species: Vec<SpeciesInfo>,
}

static SPECIES: LazyLock<Vec<SpeciesInfo>> = LazyLock::new(|| {
    let file: File = toml::from_str(include_str!("../../../data/species.toml")).expect("data/species.toml is valid");
    file.species
});

/// Every species in the game. `Plant::species` is an index into this.
pub fn species() -> &'static [SpeciesInfo] {
    &SPECIES
}
