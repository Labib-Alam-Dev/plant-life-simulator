//! Loads the Blood library and calls it. All `unsafe` code of the crate is here.

use std::ffi::{CStr, c_char};
use std::path::PathBuf;
use std::sync::OnceLock;

use libloading::Library;

use crate::World;
use crate::types::*;

/// Must match `abi_version` in `sim/exports.blood`.
const ABI_VERSION: u32 = 7;

type BuildFn = unsafe extern "C" fn(
    *mut Env, *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut u8, usize, *mut u8, usize,
    *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize,
    *mut Patch, usize, *mut u8, usize,
) -> bool;
type TickFn = unsafe extern "C" fn(
    *mut Env, *const Species, usize, *mut Plant, usize, *mut Node, usize, *mut Event, usize,
    *const f32, usize, *const f32, usize, *const u8, usize,
    *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize, *mut f32, usize,
) -> bool;
type SowFn = unsafe extern "C" fn(
    *const Env, *const Species, usize, *mut Plant, usize, *const f32, usize, u32, f32, f32, *const Genes,
) -> u32;
type GroundFn = unsafe extern "C" fn(*const Env, *const f32, usize, f32, f32) -> f32;
type WeatherFn = unsafe extern "C" fn(*mut Env);
type LightFn = unsafe extern "C" fn(*const Env, *const Node, usize, *mut f32, usize, *mut f32, usize) -> bool;

struct Sim {
    build: BuildFn,
    tick: TickFn,
    sow: SowFn,
    ground: GroundFn,
    light: LightFn,
    weather: WeatherFn,
    trap_message: unsafe extern "C" fn() -> *const c_char,
    // Keeps the function pointers above valid.
    _library: Library,
}

static SIM: OnceLock<Result<Sim, String>> = OnceLock::new();

/// A packaged game keeps the library beside its program. A development build uses the one just built.
fn library_path() -> PathBuf {
    let built = PathBuf::from(env!("PLANTSIM_LIBRARY"));
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(built.file_name()?)));
    match beside {
        Some(path) if path.exists() => path,
        _ => built,
    }
}

fn open() -> Result<Sim, String> {
    let path = library_path();
    let explain = |e: libloading::Error| format!("could not load the simulation from {}: {e}", path.display());
    // SAFETY: the signatures match the `@export` functions in `sim/exports.blood`, and the version check
    // refuses a library whose signatures or structs differ.
    unsafe {
        let library = Library::new(&path).map_err(explain)?;
        let version = library.get::<unsafe extern "C" fn() -> u32>(b"plantsim_abi_version").map_err(explain)?();
        if version != ABI_VERSION {
            return Err(format!("the simulation library is version {version}, but the game needs {ABI_VERSION}"));
        }
        Ok(Sim {
            build: *library.get(b"plantsim_build").map_err(explain)?,
            tick: *library.get(b"plantsim_tick").map_err(explain)?,
            sow: *library.get(b"plantsim_sow").map_err(explain)?,
            ground: *library.get(b"plantsim_ground").map_err(explain)?,
            light: *library.get(b"plantsim_light").map_err(explain)?,
            weather: *library.get(b"plantsim_weather").map_err(explain)?,
            trap_message: *library.get(b"blood_last_trap_msg").map_err(explain)?,
            _library: library,
        })
    }
}

fn sim() -> &'static Sim {
    match SIM.get_or_init(open) {
        Ok(sim) => sim,
        Err(message) => panic!("{message}"),
    }
}

/// Checks that the simulation library is there and matches. Call it early to show a clear message.
pub fn check() -> Result<(), String> {
    SIM.get_or_init(open).as_ref().map(|_| ()).map_err(Clone::clone)
}

fn refuse(what: &str) -> ! {
    // SAFETY: the pointer is null or a C string that stays valid until this thread's next call.
    let reason = unsafe {
        let text = (sim().trap_message)();
        if text.is_null() { "sizes don't match".into() } else { CStr::from_ptr(text).to_string_lossy() }
    };
    panic!("the simulation stopped in {what}: {reason}");
}

// SAFETY for every call below: each pointer comes with the length of the vector it points into, the
// vectors are separate, and Blood does not keep the pointers after it returns.

pub fn build(w: &mut World) {
    let ok = unsafe {
        (sim().build)(
            &mut w.env, w.height.as_mut_ptr(), w.height.len(), w.table.as_mut_ptr(), w.table.len(),
            w.rock.as_mut_ptr(), w.rock.len(), w.zone.as_mut_ptr(), w.zone.len(), w.kind.as_mut_ptr(), w.kind.len(),
            w.water.as_mut_ptr(), w.water.len(), w.nitrogen.as_mut_ptr(), w.nitrogen.len(),
            w.phosphorus.as_mut_ptr(), w.phosphorus.len(), w.potassium.as_mut_ptr(), w.potassium.len(),
            w.carbon.as_mut_ptr(), w.carbon.len(), w.patches.as_mut_ptr(), w.patches.len(), w.patch.as_mut_ptr(), w.patch.len(),
        )
    };
    if !ok { refuse("build") }
}

pub fn tick(w: &mut World) {
    let ok = unsafe {
        (sim().tick)(
            &mut w.env, w.species.as_ptr(), w.species.len(), w.plants.as_mut_ptr(), w.plants.len(),
            w.nodes.as_mut_ptr(), w.nodes.len(), w.events.as_mut_ptr(), w.events.len(),
            w.height.as_ptr(), w.height.len(), w.table.as_ptr(), w.table.len(), w.kind.as_ptr(), w.kind.len(),
            w.water.as_mut_ptr(), w.water.len(), w.nitrogen.as_mut_ptr(), w.nitrogen.len(),
            w.phosphorus.as_mut_ptr(), w.phosphorus.len(), w.potassium.as_mut_ptr(), w.potassium.len(),
            w.carbon.as_mut_ptr(), w.carbon.len(), w.shade.as_mut_ptr(), w.shade.len(),
            w.light.as_mut_ptr(), w.light.len(),
        )
    };
    if !ok { refuse("tick") }
}

pub fn sow(w: &mut World, species: u32, x: f32, z: f32, genes: &Genes) -> u32 {
    unsafe {
        (sim().sow)(
            &w.env, w.species.as_ptr(), w.species.len(), w.plants.as_mut_ptr(), w.plants.len(),
            w.height.as_ptr(), w.height.len(), species, x, z, genes,
        )
    }
}

pub fn ground(w: &World, x: f32, z: f32) -> f32 {
    unsafe { (sim().ground)(&w.env, w.height.as_ptr(), w.height.len(), x, z) }
}

/// Sets sun and weather to those of the hour `env.tick`.
pub fn weather(env: &mut Env) {
    unsafe { (sim().weather)(env) }
}

pub fn light(w: &mut World) {
    let ok = unsafe {
        (sim().light)(
            &w.env, w.nodes.as_ptr(), w.nodes.len(), w.shade.as_mut_ptr(), w.shade.len(),
            w.light.as_mut_ptr(), w.light.len(),
        )
    };
    if !ok { refuse("light") }
}
