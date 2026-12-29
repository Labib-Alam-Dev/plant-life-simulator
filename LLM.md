# LLM.md

Context for AI agents working on this project, and a log of every change. The owner asked for both:
read this first, and add a line to the log with each change you make.

## The game

A realistic 3D game in which every plant starts as a seed in its natural habitat. The player grows one
seed among rival seeds, saplings and mature trees. The winning strategy is to grow the way the mature trees
of the same species already grow. Spreading enough seed wins; dying first loses. The owner wants Blood and
Rust, and subagents for different kinds of work.

The owner's rules for the design, from 2026-12-28:

- The world is a 3D grid of points, each one material: air, loam, sand, peat, clay, gravel, rock, water or a mineral.
  They are placed procedurally above and below ground. Above ground varies little, below ground a lot.
- A tree is connected nodes and branches. A seed starts with one branch node on top and one root node below. The
  player extends, splits and upgrades nodes, and clicks the points of the grid that new growth goes to.
- A seed doesn't sprout alone. Its first root must find enough water, nitrogen, phosphorus and potassium before the
  shoot may grow, and the player buys the first leaf with an upgrade. Later leaves come by themselves.
- Now and then a node extends, splits or upgrades by itself. Relying on that alone must do badly, or kill the plant.
- Underground is one flat cut through the plant's core, which the player can turn. Never a box dug out around it.
  The soil is see-through, with 2 to 4 more layers visible behind the cut. The player's roots show as an X-ray wherever
  soil hides them, and everyone else's roots around flash the same way every 5 seconds. Bare roots look like themselves.
- A day lasts 5 minutes at normal speed. The fastest speed is 50x.
- There is a complete weather system and a season cycle. A year is 40 days, 10 to a season, starting in spring. Oak and
  birch drop their leaves in autumn and live on saved sunlight until spring. Pine keeps its needles.
- An Auto switch in the top bar plays the best known moves for the player's kind of tree.
- Sunlight, carbon dioxide, water, nitrogen, phosphorus and potassium are the currency.
- Minerals and springs lie in patches, at the depth where the habitat's own trees root. Pointing at one highlights it
  and shows how much of each it holds.
- Minerals show as the soil's own texture and colour, by how much of each a point holds. Never as crystals or shapes.
- Other plants' roots have natural root colours. Roots start like strings and thicken with age, most near the trunk.

The plan is at https://claude.ai/artifact/YVgibG2PYUjLdvNUbNXJKY. The owner approved building it on 2026-12-27.

## Languages

- **Blood** here means [anomalyco/blood](https://github.com/anomalyco/blood) (blood-lang.org), first
  released in December 2026. It is not `jkindrix/blood`, an unrelated language with the same name.
- It is pre-alpha and changes between releases, so `sim/package.blood` pins the version (`toolchain`).
  Upgrade on purpose, in its own change.
- Run `blood guide`, `blood guide traps` and `blood guide ffi` for the language as installed. Don't
  write it from memory.
- Blood has no 3D engine. It owns the simulation (`sim/`); Rust owns the window, rendering and input.
- Rust loads the simulation as a shared library at run time, because Blood can't build static libraries
  for Windows. Change `ABI_VERSION` in Rust and `c_abi_version` in Blood together.
- Blood's Windows support is experimental, and its ownership checker still accepts some unsafe programs.

## Layout

- `sim/`: the Blood simulation: terrain, weather, soil, light, growth, seeds and storms. `types.blood` holds the
  structs shared with Rust, mirrored in `crates/world/src/types.rs`. Change both, and raise both version numbers.
- `data/species.toml`: species traits, and the evolved genes the wild trees grow by
- `crates/world/`: owns the memory, builds and calls the Blood library, new games, saving, the player's moves and their
  costs (`player.rs`), computer players (`trial.rs`)
- `crates/session/`: the game in progress, time and player commands. The scene and the interface both use it.
- `crates/scene/`: 3D drawing and the camera. All textures and meshes are made in code.
- `crates/hud/`: menus, currencies, node panel, patch details, inspection, guide and sound
- `crates/game/`: the program itself

## Git

This repository uses Git's SHA-256 object format. Tools need to support it: `actions/checkout` must be v7 or
later, and `git init` needs `--object-format=sha256` before fetching from it.

## Commands

- `cargo run --release -p plant-life-simulator` plays the game
- `powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1` makes a folder to double-click or share
- `cargo test` runs every Rust test, and `cd sim && blood check && blood test` the Blood ones
- `cargo run --release -p world --example watch` prints how a forest develops
- `cargo run --release -p world --example year` prints a year of weather, day by day
- `cargo run --release -p world --example contest` checks that copying mature trees wins and other patterns lose
- `cargo run --release -p world --example pace` measures the days, and real time, to a first leaf, maturity and a win
- `cargo run --release -p world --example takeover` checks how often auto mode wins, from the seed and partway through
- `cargo run --release -p world --example evolve` searches for better genes and rewrites `data/species.toml`
- `cargo run --release -p plant-life-simulator --example tour` measures the frame rate in several views
- `cargo run --release -p hud --example film -- game.mp4` films a whole winning game, played by a computer player. It needs ffmpeg
- `cargo run -p scene --example shot` and `-p hud --example shot` make pictures without a window

After any change to `sim/` or species traits, run `evolve` and then `contest`.

## Change log

- 2026-12-27: Set up the Blood and Rust workspace, with one soil-spreading function in Blood called and
  tested from Rust, setup scripts for Windows and Linux, and CI for both.
- 2026-12-27: Linked the plan from this file and moved CI to checkout v7, which this repository needs.
- 2026-12-27: Made the setup scripts retry the Blood installer download, after a Windows CI run hit a GitHub 503.
- 2026-12-27: Set up the owner's Windows 11 PC (Blood 0.0.25, LLVM 23.1.7, Visual Studio Build Tools 2022, and the
  Rust 1.100.1 already there).
- 2026-12-28: Built the whole game: the forest simulation in Blood, evolved growth patterns, the 3D scene, the
  interface, sound and saving. On 16 fresh full-size worlds, copying mature trees won 88% of games (oak 15 of 16,
  pine 11 of 16, birch 16 of 16) and other patterns won 5%.
- 2026-12-28: Added the speed tour, crash reports and a packaging script.
- 2026-12-28: Redrew pine sprays as bristly shoots, because round puffs looked like broad leaves from afar. Cancelling
  a new game now stops the forest growing in the background (`World::new_game` returns `None` when told to stop).
- 2026-12-28: Measured 81 to 110 frames per second at 1920x1080 on the owner's PC (Ryzen 7 5700X, RTX 3050). Fixed what
  that run showed: the forest now grows until each species has 3 adults (50 to 90 days), advice compares growth settings
  instead of measured shapes, nights are brighter, and the guide moves on when the seed sprouts. Pine fruit costs less
  and its seeds drift further, because copying mature pines won too rarely.
- 2026-12-28: Replayed the contest with the new pine, on the same 16 worlds as before: copying won 92% of 48 games (oak
  16 of 16, pine 12 of 16, birch 16 of 16) and other patterns won 2% of 144. Shorter, finer pine needles.
- 2026-12-28: The Linux setup script tries the Blood install up to 5 times, after a CI run got a 403 from GitHub.
- 2026-12-28: Rebuilt the game around a grid of materials and hand-grown nodes, as the owner asked. Patches of nitrogen,
  phosphorus, potassium and springs, lenses of clay and gravel, ponds and boulders. Six currencies. The player extends,
  splits and upgrades nodes, in place of growth sliders and steering. Computer players make the same moves. Saves
  from before don't load.
- 2026-12-28: On the owner's feedback, minerals stain and texture the soil by how much is at each point (they were
  crystals for an hour), other plants' roots have natural colours, and roots thicken with age towards the trunk.
- 2026-12-28: Rebalanced for hand-grown plants: minerals under loam lie above the water table, under sand on the ledge,
  and in the bog at the surface. Loam and sand have poorer topsoil. Leaves wait while something they need is missing, so
  a young plant can always afford to dig. Evolved the oak again. On 6 fresh small worlds, copying won 17 of 18 games,
  growing like another species 5 of 36, and random growth 10 of 18. Pine forgives most: middling growth wins there too.
- 2026-12-28: Measured 75 to 113 frames per second on the owner's PC with the new underground. Mineral stains are now
  muted and take the soil's own grain, because the first ones looked like paint. Main roots start as wide as the trunk.
- 2026-12-28: Root thickness no longer costs sunlight, a seedling's first roots are cheap so that a wrong guess about water
  can be mended, and oaks need less nitrogen. On 12 small worlds, copying won 83% of 36 games (oak 10, pine 11 and birch
  9 of 12), growing like another species 28% of 72. This replaces the smaller count above, which was a lucky set. Middling
  growth still wins often for oak (8 of 12) and pine (10 of 12).
- 2026-12-28: The colour key underground uses the same muted colours as the soil stains. 67 to 112 frames per second on
  the owner's PC.
- 2026-12-28: On the owner's feedback, Extend and Split light up every point of the grid that the node can grow to, in
  the colour of what lies there. Clicking one grows to it, and a split takes one point for each free fork (`Move::Reach`,
  `World::reachable`). This replaced the angle and turn sliders. Computer players still aim by angle.
- 2026-12-28: On the owner's feedback from playing: the underground view is a flat cut through the plant's core that
  turns with the camera (right-drag, Turn left and right, or [ and ]), coming back above ground frames the plant again,
  and the field of view is 65 degrees (it was 47). A day lasts 5 minutes, and 50x is new. Seeds wait for help
  (`World::germination`), the first leaf is an upgrade, and nodes sometimes grow by themselves (`grow_by_itself`).
  On 12 small worlds, copying won 92% of 36 games (oak 11, pine 12 and birch 10 of 12), growing like another species
  18% of 72, and random growth 16 of 36. Middling growth still wins often for oak (9 of 12) and pine (12 of 12).
  On 24 worlds, copying plants matured around day 42 (oak), 22 (pine) and 20 (birch). Seeds left alone died in all 72
  games, around day 22. Plants left alone after their first leaf won 7 of 72.
- 2026-12-28: On the owner's feedback, the soil at the cut is see-through, with 3 more layers 1.5 m apart behind it
  (`LAYERS` in `under.rs`; one mesh holds the see-through ones, drawn from back to front). `xray.wesl` draws hidden roots:
  the player's always in blue, everyone else's in pink for 1.7 of every 5 seconds, within about 10 m of the view.
- 2026-12-28: Underground, the panel about an inspected tree leaves out its crown and height, because the long version pushed
  the soil's colour key off the screen. 65 frames per second underground and 76 to 90 above on the owner's PC.
- 2026-12-28: A plant grown from its seed never showed its leaves: an entity that lost its mesh while the plant had no
  leaves was not drawn when it got one again. It now hides instead (`forest.rs`). Added the `film` recorder, for the
  owner's request to see the game won. `session::Conducted` stops time so that the recorder can move the world itself.
- 2026-12-28: On the owner's request, an Auto switch in the top bar (or T) lets a computer player make the moves. It is the
  `Bot` of the trials with the species' evolved genes (`session::Auto`, `Bot::take_over`), is off in every new or loaded
  game, and the player can still make moves beside it. Only in auto mode it also grows roots before a storm could topple the
  plant: that took birch from 33 to 40 wins of 40, and changed nothing for oak and pine. On 20 other small worlds each, over
  150 days, auto from the seed won 16 (oak), 18 (pine) and 18 (birch). Taking over a randomly grown plant after 1, 10 or
  20 days, it won 144 of 180. The oaks that didn't win were still alive.
- 2026-12-28: On the owner's request for a new video, `film` plays in auto mode: it presses the Auto switch on camera, with a
  ring around it, and the same player as in the game makes every move. The birch of world 6 wins on day 67.
- 2026-12-29: On the owner's request, a complete weather system and season cycle (`sim/weather.blood`). The weather is worked
  out from the seed and the hour alone, so the forecast is exact. A year is 40 days. Cold slows everything, dormant trees
  hardly use anything, snow covers and later waters the ground, hail and late frost tear leaves, snow breaks branches and
  lightning kills or scars tall trees. Oak and birch save sunlight from midsummer (`World::winter_store` says how much).
  The top of the screen shows the season, the temperature and three days ahead. Thunder and hail have sounds. Forests now
  grow for 2 or 3 whole years, so a game starts in spring, and saves from before (PLANTS06) don't load. The genes were
  evolved again. On 16 new small worlds, copying won 85% of 48 games (oak 14, pine 13, birch 14 of 16) and growing like
  another species or at random 20% of 144 (12 of the 96 like another species). Middling growth wins as often as copying for oak (15 of 16) and nearly so for
  pine (12), but only once for birch. From the seed, auto mode won 10 (oak), 11 (pine) and 10 (birch) of 12. A win now
  takes 90 to 130 days, because new saplings mostly come up in spring. Some small worlds lose their oaks or birches; all 12
  full-size worlds tried had at least 3 mature trees of each kind.
- Drawing in a cloud container can crash with SIGILL from a shader cache made on another processor. Set
  `MESA_SHADER_CACHE_DISABLE=true`.
