# Development

Run commands from the repository root. Native Linux on Vulkan is the only
client target. The client provides graphical smoke tests and
screenshot-based bug reports.

## Prerequisites

- Rust via rustup; `rust-toolchain.toml` pins the toolchain and components.
- Linux native builds: Clang, LLD, pkg-config and Wayland/X11 development libraries,
  plus a Vulkan-capable driver and desktop session to launch the client.
- Scripts: Bash, curl and Python 3.

See [the README](../README.md) for launch commands.
`./scripts/run.sh` builds and starts both processes, cleaning up the server
shell on client exit. It enables the [developer API](client/developer-api.md)
by default; `NIGHT_SKY_API=0 ./scripts/run.sh` disables it for that run.

## Project structure

```text
crates/client/       Bevy client and egui interface
  src/main.rs        Entry point and system scheduling
  src/navigation/    Destination, visits, picking, camera flights, presentation and identities
  src/input/         Named bindings, input capture and ship piloting
  src/format.rs      Shared text formatting
  src/window.rs      Primary window mode: fullscreen toggle
  src/search/        Object search requests, settings and the shared store
  src/scene/         Camera, controls, location, placement and wireframes
  src/stars/         Galactic star streaming, batching, drawing and shaders
    starfield/       Budgeted batches, precise sprites, multiple-system resolution and culling
    stream/          Loader thread backend and streaming metrics
  src/render/        Bodies, exposure, glow, black hole and shaders
    atmosphere/      Generated optics adapter, scattering tables, surface lighting, tests and shell shader
  src/ui/            HUD, breadcrumbs, inspector and the debug console's skin
  src/ui/kit/        Shared themes, controls, windows, scrolling, animation and halo text
  src/ui/browser/    Object browser: query chips, filter picker, results
  src/devtools/      Debug window, typed commands, tests, benchmarks and diagnostics
    http/            Main-thread bridge, commands, searches and cached snapshot reads
    tabs/            One module per debug tab
crates/server/       Health-only server shell for future multiplayer
crates/shared/       Serializable models
crates/simulation/   Orbital mechanics, clock, galaxy and deterministic generation
  resources/         Embedded structure and stellar track tables (prepared offline, committed)
  src/lib.rs         Module map and explicit exports of common operations and types
  src/fixtures.rs    Pinned real systems near home for tests, chosen by property
  src/galaxy/        Density model, populations, cells, streaming, neighbours and glow
    stream/index.rs  Compact star cells and Morton-grid spatial queries
  src/star/          Stellar evolution, the track table reader and companion hierarchies
  src/system/        Planet generation, wire systems, shape and surface
    atmosphere.rs    Physical air states, validation and isothermal columns
    atmosphere/      Seeded generation, visible optics and validated wire conversion
    clearance.rs     Navigation clearance: bulge, maintenance-free air height and margins
    composition.rs   Conserved material inventories, gas adapters and reservoir budgets
    materials.rs     Shared identities and bounded refractory/water/H/He/molecular density models
    structure.rs     Labelled fallback and headless dry/water/coupled/envelope solvers
    structure/table.rs Embedded table of layered radii the fallback reads; table/build.rs prepares it
    physical.rs      Validated composition/structure wire conversion for both system paths
    generation.rs    Natural planetary formation
    generated.rs     Wire systems from cell stars, for the client and loaders
  src/orbit/         Analytic orbits, states and nested barycentric motion
  src/clock.rs       Accumulated simulation time
  src/background.rs  Shared active-work budget for stars and search
  src/units.rs       Shared physical constants
  src/seed.rs        Stable hashing, random draws and seeded placement
  src/light.rs       Star and planet photometry
  src/objects.rs     ObjectRef: stable identities for inspection and search
  src/search/        Object registry, query model, search engine, runner and thread
docs/               Explanations grouped by simulation, client, shared and server
  simulation/        Galaxy, stars, planetary systems, orbits and search
  client/            Navigation, streaming, rendering and developer tooling
    ui/              Scene interface, object browser and shared UI kit
  server/            Server shell for future multiplayer
  plans/             Implementation history and future proposals
scripts/            Launch, build and verification commands
prototypes/         Tracked HTML mockups and design experiments
assets/             Reserved project assets
data/               Local logs, fixtures and screenshots (ignored)
  prototypes/       Generated prototype screenshots (ignored)
target/             Compiled output (ignored)
tools/              The TUI's Python environment (ignored)
vendor/             Documented Bevy renderer patch
```

Project-owned modules use `name.rs` with a sibling `name/` directory for
submodules, rather than `name/mod.rs`. Vendored code retains its upstream layout.
Large test blocks live in the owning module's directory as `tests.rs`. Shaders
stay in their feature directories; internal asset paths are relative to the
loading `.rs` file, so moving a module entry point requires checking those paths.

Simulation modules are grouped by domain, not by technical layer. `galaxy/`
owns spatial populations and their loading, `star/` owns stellar properties and
companions, and `system/` owns planets and natural-body geometry (including
stellar spheroids). Shared deterministic primitives live in `seed.rs`, rather
than making every generator depend on planetary generation for its RNG.
Photometry stays separate because it covers both emitted and reflected light.
Within `galaxy/stream.rs`, the loader owns incremental work and scheduling;
`galaxy/stream/index.rs` owns compact storage and spatial queries. The existing
`galaxy::stream` API re-exports its index types. Likewise, `system` keeps a
public facade over its separate generation, physics and wire-conversion
modules.
The crate root is a facade with explicit exports for common operations and
types, not an implementation file; specialist APIs use their domain paths.

Client `navigation/` owns destinations and selection plus star picking, camera
flight paths, presentation layouts and inspection identity helpers. `scene/`
owns the displayed camera, physical location and drawing. Named key bindings
and piloting live in `input/`; `scene/controls.rs` applies those named actions
to the free camera. Typed command parsing lives in `devtools/command_line.rs`
and still sends the same `UiCommand` messages as panels.

`stars/starfield.rs` keeps the single render-sync system and its frame order.
Its submodules own batch upload lifetime, nearby precise sprites, adaptive
multiple-system resolution and conservative view tests. Splitting these
operations does not add scheduling boundaries or change their frame budgets.
`devtools/http.rs` keeps listener lifecycle, request security and transport
limits central; its submodules own queued main-thread jobs and feature routes.

The [UI kit guide](client/ui/kit.md) describes module ownership, shared interaction
rules and how to add controls without duplicating theme or animation logic.
The [object browser notes](client/ui/browser.md) cover query controls, filters,
range editors and responsive results. The debug console uses a thin
`ui/terminal.rs` adapter over the same kit, not a second widget implementation.

Runtime files and build output stay in the project. Rust toolchains and Cargo's
dependency cache use their normal user-level locations. Set
`CARGO_HOME="$PWD/.cargo-home"` to isolate future dependency downloads if needed.

Bevy, big_space and bevy_egui are pinned as a compatible set; check
compatibility before upgrading any one. No global desktop or Cargo
configuration changes are needed.

## Backend

See [the server shell](server/backend.md): a health-only placeholder for future
multiplayer, separate from the client's developer API.

## Logs and bug reports

- Backend output: `data/server.log`.
- Client events: `data/logs/client.log`; previous session: `client.previous.log`.
- Panics: `data/logs/crash-*.log`, with backtraces.
- Debug window, `tools` tab, **save bug report**: matching `bug-*.log` and `.png`
  files with camera state, recent events and a screenshot. Share both when reporting
  visual bugs, after checking them for anything you do not want to publish.
- Smoke test log: `data/logs/smoke-client.log`.

Recoverable surface timeouts skip a frame and log a rate-limited warning. The
local Bevy renderer patch is documented in [vendor/README.md](../vendor/README.md).
Keep it in step with Bevy upgrades.

## Checks

```sh
./scripts/check.sh
```

It runs the `ns` CLI tests, offline ice-VI/H-He/secondary-fluid reference-audit
regressions and synthetic envelope-prescription checks, then
checks formatting, workspace unit tests and strict Clippy.
Python checks disable bytecode writes, keeping generated caches out of `scripts/`.
The optional reference-only `scripts/audit-revised-aqua.py` checks a separately
downloaded, pinned water dataset; provenance and reproduction are in the
[water guide](simulation/water-physics.md#revised-aqua-2026-distributable-candidate-not-interface-ready).
The separate `scripts/audit-ice-vi-reference.py` checks pinned, separately
downloaded crystallographic supplements without importing an EOS. Its source
metadata and limitations are also in the
[water guide](simulation/water-physics.md#independent-ice-vi-density-reference-isotope-metadata-must-be-audited).
It is not part of runtime generation or the standard check's dependencies.
The reference-only `scripts/audit-hhe-reference.py` checks separately downloaded,
pinned original CMS19/CD21 and HG23 tables. It reports numerical hazards and
unit/reference comparisons, not a physical validity mask or a runtime EOS. See
the [H/He reference audit](simulation/planet-composition-reference.md#independent-hhe-reference-audit)
for reproduction, hashes and limits. Its small synthetic parser/math regressions
run offline in the standard check without those downloads.
The separate `scripts/probe-envelope-prescription.py` uses those pinned files
to evaluate P2 density/thermal prescription candidates, not hydrostatic planet
solutions. Its [equations and reproduction](simulation/planet-composition.md#p2-envelope-prescription-decision-probe)
are in the composition guide; its synthetic checks require no source downloads.
`scripts/prepare-hhe-density.py` separately converts the same pinned, locally
held sources into the optional runtime envelope-density resource. No dataset is
downloaded or bundled. Missing data leaves envelope routes explicitly
unsupported; normal project tests still run without it. See the
[local resource setup](simulation/planet-composition.md#local-data-not-a-redistributed-table).
`scripts/prepare-structure-table.sh` rebuilds
`crates/simulation/resources/structure-table.bin`, the embedded table of layered
radii that generation reads, and then reports its interpolation error. It needs
that local H/He resource and several minutes on half the machine's threads, and
is not part of the standard check: rerun it when structure physics or a table
grid changes and commit the resource with the change. A stale resource stops
generation with a message naming the script. See the
[structure table](simulation/planet-composition.md#structure-table).
`scripts/prepare-stellar-tracks.py` rebuilds
`crates/simulation/resources/stellar-tracks.bin` from the MIST tracks (the
Starlord `mist1Tracks.npz`), the MIST white-dwarf cooling archive and the
Sonora Bobcat archive, each pinned by SHA-256 and kept locally (for example
in `data/sources/`); it needs NumPy. See
[evolutionary tracks](simulation/stars.md#evolutionary-tracks). It runs in a
few seconds; commit the resource with any change to the grid or sources.
Likewise `scripts/audit-secondary-reference.py` checks pinned secondary-fluid
coefficient files at supplied density/temperature states, independently checking
pressure and same-temperature Gibbs equality without installing CoolProp. It is
not a structure/phase solver or a caloric validation. See the
[secondary reference audit](simulation/planet-composition-reference.md#independent-secondary-fluid-reference-audit)
for primary domains, source discrepancies and reproduction; its synthetic
regressions also run offline without downloaded files.
The same suite checks mixture/lever-rule algebra with synthetic
states, including H/He block normalisation and liquid pressure-work units. These
checks do not implement a runtime mixture or phase-equilibrium solver.
Tests cover orbital and clock invariants, deterministic generation, multiple
systems, streaming, presentation layout and camera flights. Tests use the
real systems in `space_simulation::fixtures`, each chosen by a property (a
single star with several planets, a multiple with planets round more than one
host, an airless planet with room for a ship's orbit) and pinned by ID. When
generation changes and a pin no longer fits, the fixture finds the nearest star
that does and says so; `cargo test -p space-simulation --release
find_fixture_pins -- --ignored --nocapture` prints new pins.
UI regressions cover long presses, window movement/resizing, docking by drag and
dock tabs, title alignment, selection-driven rows, responsive result panes and reset placement, numeric
precision/validation, dropdown geometry, themed tooltips and scrollbar easing.

Additional graphical check:

```sh
./scripts/run.sh --smoke-test
```

The smoke test requires a desktop session and saves thirteen screenshots
under `data/`, flying between the single and multiple fixture systems: the
system, a followed planet, the galaxy around it, a system-to-system jump and
the same jump mid-flight, the table and restored orbits, and six realistic
captures: the system at 100% and 0% compression, a lit planet, the star at
both compression settings, then corona structure at -16 stops.

The user runs performance benchmarks in their own focused window. Agents read
results rather than launching benchmarks. Routes, baselines and output files are
documented in [Performance benchmarks](client/benchmarks.md).
