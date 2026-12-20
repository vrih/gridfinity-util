# Gridfinity Planner

A browser tool for making [Gridfinity](https://gridfinity.xyz/) baseplates and bins sized to your drawer and your printer.

- Enter your drawer size and print bed size. The tool fits as many 42 mm grid units as it can, then splits the baseplate into pieces that fit on the bed. It uses as few pieces as it can and keeps them close to the same size.
- Leftover space can become solid **padding strips** joined to the edge pieces, so the baseplate fills the drawer and can't slide around. You choose where the grid sits (left, centre or right; front, centre or back), and the padding goes on the other sides. You can also fill gaps of 21 mm or more with **half-size cells**, and skip strips too thin to print.
- Add bins: width × depth × height in units, stacking lip, divider split, magnet holes and quantity.
- Everything is packed onto print plates. Download one 3MF per plate, or all of them as a zip, and open them in Bambu Studio (or Orca or PrusaSlicer).

All geometry is built in the browser with [manifold-3d](https://github.com/elalish/manifold), so every mesh is watertight.

## Run it

```bash
npm install
```

```bash
npm run dev
```

Then open the URL it prints. To build a static site in `dist/` (it works from any folder or from GitHub Pages):

```bash
npm run build
```

Run the tests:

```bash
npm test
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

- `src/layout.js`: grid fitting, padding, half cells and splitting into pieces (no geometry, easy to test)
- `src/pack.js`: packs objects onto print plates (MaxRects, can rotate parts 90°)
- `src/geometry.js`: builds the baseplate and bin solids with manifold-3d
- `src/threemf.js`: writes 3MF files
- `src/plan.js`: turns the settings into pieces, bins and plates
- `src/main.js`, `src/preview.js`: the UI and the three.js preview
