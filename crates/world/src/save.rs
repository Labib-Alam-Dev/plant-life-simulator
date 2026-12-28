//! Saving and loading. A save is a small header and then every array, compressed.

use std::io::{self, Read, Write};
use std::path::Path;

use bytemuck::Pod;
use lz4_flex::frame::{FrameDecoder, FrameEncoder};

use crate::{Env, World};

/// Changes with the layout of anything saved, so that an old file is refused instead of misread.
const HEADER: &[u8; 8] = b"PLANTS06";

fn put<T: Pod>(out: &mut impl Write, values: &[T]) -> io::Result<()> {
    out.write_all(&(values.len() as u64).to_le_bytes())?;
    out.write_all(bytemuck::cast_slice(values))
}

fn take<T: Pod>(from: &mut impl Read, expected: usize) -> io::Result<Vec<T>> {
    let mut size = [0; 8];
    from.read_exact(&mut size)?;
    if u64::from_le_bytes(size) != expected as u64 { return Err(damaged()) }
    let mut values = vec![T::zeroed(); expected];
    from.read_exact(bytemuck::cast_slice_mut(&mut values))?;
    Ok(values)
}

fn damaged() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "this save is damaged or from another version of the game")
}

impl World {
    /// Writes to a temporary file first, so a crash can't ruin the last save.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() { std::fs::create_dir_all(folder)? }
        let temporary = path.with_extension("part");
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(HEADER)?;
        let mut out = FrameEncoder::new(io::BufWriter::new(file));
        put(&mut out, &[self.env])?;
        out.write_all(&(self.nodes.len() as u64).to_le_bytes())?;
        put(&mut out, &self.plants)?;
        put(&mut out, self.live_nodes())?;
        for column in [&self.height, &self.table, &self.rock] { put(&mut out, column)? }
        put(&mut out, &self.zone)?;
        put(&mut out, &self.kind)?;
        for cells in [&self.water, &self.nitrogen, &self.phosphorus, &self.potassium, &self.carbon, &self.light] { put(&mut out, cells)? }
        put(&mut out, &self.patches)?;
        put(&mut out, &self.patch)?;
        out.finish().map_err(io::Error::other)?.flush()?;
        std::fs::rename(temporary, path)
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mut file = io::BufReader::new(std::fs::File::open(path)?);
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        if &header != HEADER { return Err(damaged()) }
        let mut from = FrameDecoder::new(file);
        let env: Env = take(&mut from, 1)?[0];
        let mut room = [0; 8];
        from.read_exact(&mut room)?;
        let room = u64::from_le_bytes(room) as usize;
        let sane = (8..=512).contains(&env.nx) && (8..=256).contains(&env.ny) && (8..=512).contains(&env.nz);
        if !sane || room > 4_000_000 || env.node_count as usize > room { return Err(damaged()) }
        let columns = (env.nx * env.nz) as usize;
        let cells = columns * env.ny as usize;

        let plants = take(&mut from, crate::PLANT_SLOTS)?;
        let mut nodes: Vec<crate::Node> = take(&mut from, env.node_count as usize)?;
        let known = |i: u32, n: usize| i == crate::NONE || (i as usize) < n;
        if !nodes.iter().enumerate().all(|(i, n)| (n.plant as usize) < crate::PLANT_SLOTS && known(n.parent, i.max(1))) {
            return Err(damaged());
        }
        nodes.resize(room, bytemuck::Zeroable::zeroed());
        Ok(Self {
            env,
            species: crate::species().iter().map(|s| s.traits).collect(),
            plants,
            nodes,
            events: vec![bytemuck::Zeroable::zeroed(); 512],
            height: take(&mut from, columns)?,
            table: take(&mut from, columns)?,
            rock: take(&mut from, columns)?,
            zone: take(&mut from, columns)?,
            kind: take(&mut from, cells)?,
            water: take(&mut from, cells)?,
            nitrogen: take(&mut from, cells)?,
            phosphorus: take(&mut from, cells)?,
            potassium: take(&mut from, cells)?,
            carbon: take(&mut from, cells)?,
            light: take(&mut from, cells)?,
            patches: take(&mut from, crate::PATCHES)?,
            patch: take(&mut from, cells)?,
            shade: vec![0.0; cells],
        })
    }
}
