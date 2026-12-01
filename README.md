# Violet City for VioletOS

Native 64-bit 2.5D isometric city builder built for **VioletOS** (720x1600, 60 FPS). Zone neighborhoods, wire power and water grids, manage budgets, and watch your city come alive with traffic and milestones.

## Highlights
- **Fast scanline 2.5D isometric renderer** with cached map layers, pan, zoom, and day/night mode
- **RCI demand & BFS utility networks** for power, water, live traffic cars, fires, and milestones
- **Multiple map presets** (Bay, River, Isles) with persistent city saves in `/data/violetcity`

## Building for VioletOS
Place this folder at `build/agent-workspace/apps/violetcity` inside your VioletOS checkout and run:

```sh
./build violetcity
```
