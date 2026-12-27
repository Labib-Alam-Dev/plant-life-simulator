# plant-life-simulator
fun simulation and game on plants and trees of all kind

The simulation is written in [Blood](https://github.com/anomalyco/blood) and the rest of the game in Rust.

## Set up

- **Windows 10 or 11:** `powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1`
- **Ubuntu or Debian:** `sh scripts/setup-linux.sh`, with Rust from [rustup.rs](https://rustup.rs)

## Play

Run `cargo run --release -p plant-life-simulator`. The first build takes a while. On Windows,
`scripts\package-windows.ps1` makes a folder with a program you can double-click.

Choose oak, pine or birch and grow it from a seed. You win when 10 of your seedlings become saplings, and lose if your
plant dies first. Mature trees of your kind show what works in their soil, so look at their roots and copy them.

[LLM.md](LLM.md) explains the code and logs every change.
