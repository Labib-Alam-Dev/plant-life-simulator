//! A safe Rust interface to the simulation core, which is written in Blood (`sim/`).

use std::path::Path;

use libloading::Library;

/// Must match `c_abi_version` in `sim/soil.blood`.
const ABI_VERSION: u32 = 1;

type AbiVersion = unsafe extern "C" fn() -> u32;
type SoilSpread =
    unsafe extern "C" fn(*const f32, usize, *mut f32, usize, u32, u32, u32, f32) -> bool;

#[derive(Debug)]
pub enum LoadError {
    Library(libloading::Error),
    WrongVersion { found: u32 },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Library(e) => write!(f, "could not load the simulation library: {e}"),
            Self::WrongVersion { found } => {
                write!(f, "the simulation library has interface version {found}, expected {ABI_VERSION}")
            }
        }
    }
}

impl std::error::Error for LoadError {}

/// Grid size in cells. `y` is height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSize {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

impl GridSize {
    pub fn cells(self) -> usize {
        self.x as usize * self.y as usize * self.z as usize
    }
}

/// The loaded simulation core.
pub struct Sim {
    soil_spread: SoilSpread,
    // Keeps the function pointers above valid.
    _library: Library,
}

impl Sim {
    /// Loads the library that this crate's build script made.
    pub fn load() -> Result<Self, LoadError> {
        Self::load_from(env!("PLANTSIM_LIBRARY"))
    }

    /// Loads the library from `path`, for a packaged game.
    pub fn load_from(path: impl AsRef<Path>) -> Result<Self, LoadError> {
        // SAFETY: the signatures match the `@export` functions in `sim/`, and the version check
        // refuses a library whose signatures differ.
        unsafe {
            let library = Library::new(path.as_ref()).map_err(LoadError::Library)?;
            let version = library
                .get::<AbiVersion>(b"plantsim_abi_version")
                .map_err(LoadError::Library)?;
            let found = version();
            if found != ABI_VERSION {
                return Err(LoadError::WrongVersion { found });
            }
            let soil_spread = *library
                .get::<SoilSpread>(b"plantsim_soil_spread")
                .map_err(LoadError::Library)?;
            Ok(Self { soil_spread, _library: library })
        }
    }

    /// Spreads water or a nutrient between neighbouring soil cells, from `src` into `dst`.
    ///
    /// # Panics
    /// If a slice doesn't match `size`, or `rate` is outside `0..=1/6`.
    pub fn soil_spread(&self, src: &[f32], dst: &mut [f32], size: GridSize, rate: f32) {
        // SAFETY: both pointers come with their own lengths, and Rust guarantees they don't overlap.
        let ok = unsafe {
            (self.soil_spread)(
                src.as_ptr(), src.len(), dst.as_mut_ptr(), dst.len(),
                size.x, size.y, size.z, rate,
            )
        };
        assert!(ok, "soil_spread refused grid {size:?} with rate {rate}");
    }
}
