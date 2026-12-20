# Gridfinity Planner

A desktop app for making [Gridfinity](https://gridfinity.xyz/) baseplates and bins sized to your drawer and your printer. It's written in Rust with an [egui](https://github.com/emilk/egui) interface and runs on macOS, Windows and Linux.

- Enter your drawer size and print bed size. The app fits as many 42 mm grid units as it can, then splits the baseplate into pieces that fit on the bed. It uses as few pieces as it can and keeps them close to the same size.
- Leftover space can become solid **padding strips** joined to the edge pieces, so the baseplate fills the drawer and can't slide around. You choose where the grid sits (left, centre or right; front, centre or back), and the padding goes on the other sides. You can also fill gaps of 21 mm or more with **half-size cells**, and skip strips too thin to print.
- Add bins: width × depth × height in units, a divider split, stacking lip, magnet holes and quantity.
- Everything is packed onto print plates and shown in a drawer plan, a plate view and a 3D preview. Export one 3MF per plate and open them in Bambu Studio (or Orca or PrusaSlicer) with File > Import.

Geometry is built with [Manifold](https://github.com/elalish/manifold), so every mesh is watertight. Your settings are saved between runs.

## Build and run

You need [Rust](https://rustup.rs/), CMake and a C++ compiler. On a Mac, Xcode's command line tools give you the compiler; CMake comes from Homebrew.

```bash
xcode-select --install
```

```bash
brew install cmake
```

Then, from this folder:

```bash
cargo run --release -p gridfinity-app
```

The first build takes a few minutes because it compiles Manifold from source. After that the app is at `target/release/gridfinity-app`.

Run the tests:

```bash
cargo test
```

## Geometry notes

| Part | Dimensions |
| --- | --- |
| Grid | 42 mm; 7 mm height units |
| Baseplate | Standard profile (0.7 / 1.8 / 2.15 mm), 4.65 mm tall, open frame. Can add a solid 1 or 2 mm floor. Outer corners have a 4 mm radius. |
| Bins | 41.5 mm per unit (0.25 mm clearance on each side), standard foot profile, 1.2 mm walls, floor at 5.75 mm |
| Stacking lip | Standard profile, trimmed 0.65 mm so the top edge is about 0.4 mm wide instead of a knife edge |
| Magnets | 6.5 × 2.4 mm holes, 4 per cell |

## Code layout

- `crates/gridfinity-core`: the library, with no UI code
  - `layout.rs`: grid fitting, padding, half cells and splitting into pieces
  - `pack.rs`: packs objects onto print plates (MaxRects, can rotate parts 90°)
  - `geometry.rs`: builds the baseplate and bin solids with Manifold
  - `threemf.rs`: writes 3MF files
  - `plan.rs`: turns the settings into pieces, bins and plates
- `crates/gridfinity-app`: the egui app
  - `main.rs`: settings panel, tabs and export
  - `view2d.rs`: drawer plan and plate drawings
  - `view3d.rs`: OpenGL 3D preview

Setting `GRIDFINITY_SCREENSHOTS=<folder>` makes the app step through each view, save a PNG of each and export every plate into that folder, then quit. This is used to check the app without clicking through it.
