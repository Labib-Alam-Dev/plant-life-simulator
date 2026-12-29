# plant-life-simulator
fun simulation and game on plants and trees of all kind

The simulation is written in [Blood](https://github.com/anomalyco/blood) and the rest of the game in Rust.

## Set up

- **Windows 10 or 11:** `powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1`
- **Ubuntu or Debian:** `sh scripts/setup-linux.sh`, with Rust from [rustup.rs](https://rustup.rs)

## Play

Run `cargo run --release -p plant-life-simulator`. The first build takes a while. On Windows,
`scripts\package-windows.ps1` makes a folder with a program you can double-click.

Choose oak, pine or birch and grow it from a seed, node by node: extend, split or upgrade a branch or root, and
click the glowing points that it should grow to. The seed needs you from the start: send its first root to water and
minerals, then grow the shoot and upgrade it for its first leaf. Every move costs sunlight, carbon dioxide, water or minerals. Minerals stain the soil, so go
underground, point at a coloured patch to see what it holds, and send a root there.

You win when 10 of your seedlings become saplings, and lose if your plant dies first. Mature trees of your kind show
what works in their soil, so look at their roots and copy them. A year is 40 days: oak and birch lose their leaves in
autumn and live on the sunlight they saved until spring, so watch the season bar and the forecast. Auto in the top bar (or T) makes the moves for you.

[LLM.md](LLM.md) explains the code and logs every change.
