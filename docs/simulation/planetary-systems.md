# Planetary system generation

Systems are generated as a whole from stable star IDs, with planets around
component stars or close pairs as their stability zones allow. A single star
has from one to 14 planets, usually 3 to 8, as its disc allows; multiple
systems can have more, fewer or none.
See [stars](stars.md) for companion stability zones, [orbits](orbits.md) for
motion, and [the information overlay](../shared/information-overlay.md) for
how optional tasks attach to planets.

## Bodies, composition and spacing

Generation uses the [inventory and structure model](planet-composition.md).
Mass and composition drive radius and inertia; descriptive labels are derived
afterwards. Atmospheric supply and condensates share the conserved material budget.

- Water acquisition rises smoothly across the formation snow line. Heavy-core
  growth, feeding mass and host mass control gas acquisition, without class draws.
  Radii range from sub-Pluto metal-rich bodies to roughly Jupiter-sized envelopes.
- Neighbours stay Hill-stable without crossing orbits; some pairs have
  resonant period ratios (2:1, 3:2, 4:3, 5:4, 5:3, 3:1).
- Planet mass is capped at 0.4% of the star's, or Hill spacing cannot converge.
- Spins have independent seeds and tilted axes. Tides lock or slow planets by
  age, distance and the planet's own rigidity, density and envelope; eccentric
  ones hold 3:2 or 2:1 resonances. Spin does not move an orbit, but tides
  circularise close-in orbits.
- Every planet and star is flattened by its spin into an oblate spheroid
  ([shape](#shape-flattening-by-spin)).

## Generation, from the inside out

The model generates plausible final systems; it does not simulate a gas disc
accreting into planets. For each permitted host (a star or close pair):

1. Establish the inner boundary, snow line and companion-imposed outer limit.
2. Draw the host's [disc](#the-disc): its solids inside
   and beyond the snow line, a typical core mass for each, orbit spacing,
   extent and lifetime. Propose orbits inside-out, jumping to the snow line
   when the inner solids run out, until the outer solids, the disc's extent,
   the stable room or 14 planets run out.
3. Draw heavy-material mass/fractions and gas acquisition at the proposed orbit
   ([formation priors](#formation-priors-and-retained-structure)); small cores
   that finish growing after the gas disc has gone gather none.
   Scale all allocations together to respect the host-mass cap.
4. Draw eccentricity, inclination, orbital orientation and phase.
5. Solve the two neighbour-spacing inequalities using formation masses;
   optionally place it at an allowed resonant period ratio.
6. Stop if the orbit's farthest point exceeds the host's stable zone. Otherwise
    store its formation inventory and continue outward.
    Provisional structure is a validated fallback result, not a legacy solve.
7. Once the entire hierarchy and final orbits exist, share all-star heating
   samples with the atmosphere model. Account for accessible secondary volatile
    escape, then [H/He loss](#hhe-loss) (boil-off, then
    photoevaporation stepped over the hosts' XUV history), then assign independently
    seeded spin and descriptions. Partition retained gas and condensates.
    Retention trials use fast fallback facts and independent forcing inputs.
    The converged fallback then takes the one
    [surface decision](planet-composition.md#synchronous-surface-decision)
    (greenhouse temperature, gas and frost, blow-off, layered route) and becomes the
    planet's result (`Planet::initial_result`); mass, radius, inertia,
    atmosphere and spin are all installed from it together.
7a. Before that, [giants reshape the system](#dynamics-after-the-disc):
   some migrate inward, some scatter, and neighbours left too close lose the
   lighter planet.
8. Recheck stability using final retained masses. Escape only reduces masses,
   so the formation-mass spacing remains conservative.

The count is an outcome, not a target: a poor disc makes one or two small
planets, a rich one fills its room, and a companion may leave fewer or none.
Different hosts in one multiple system each contribute planets. Nothing is
placed beyond 1,000 AU; there is no compact retry.

### Dynamics after the disc

Once a host's planets are placed (`generation::evolve`, seeded `{host}:dynamics`):

- **Migration:** with a 10% chance, the innermost giant formed beyond the
  snow line moves in through the disc to an orbit of 2.5 to 200 days
  (log-uniform), near-circular (Rayleigh 0.02). Planets between 0.7 times
  its new orbit and its old one are swept away. Its `formation_distance_au`
  keeps where it formed. About 0.5% of single Sun-like stars get a hot
  giant (under 10 days) and 0.8% a warm one, near the observed rates.
- **Giant scattering:** with two or more giants, a 70% chance that the
  lightest is ejected; a lone giant has a 60% chance of having ejected its
  nearest neighbour. Survivors move in by up to 30% and take Rayleigh 0.3
  eccentricities, which stir small planets within a factor of three of
  their orbit (Rayleigh 0.1). About a third of giants beyond 10 days end
  above 0.3 (Jurić and Tremaine 2008).
- **Dynamically hot systems:** a system without giants has a 30% chance of
  a late instability: eccentricities Rayleigh 0.25, inclinations Rayleigh
  0.08 rad (Johansen et al. 2012).
- **Clearing:** neighbours that now fail the spacing test lose the lighter
  planet, so mean eccentricity falls with planet count (0.37 for one,
  0.05 for eight or more, round Sun-like stars) and sparse systems exist.
  Where the heavier planet's escape speed is under its orbital speed (a
  Safronov number under one; Ford and Rasio 2008), the pair collides and
  merges: budgets add, the orbit is the heavier planet's and eccentricity
  is the mass-weighted mean. Farther out the lighter planet is ejected.
  About 8% of planets are merger products, mostly close in. A merger above
  the host's mass cap is an ejection instead.
- The client receives `History` (formation distance and merger count). The
  inspector shows "Formed at" for a planet that formed at least 1.5 times
  farther out (placement alone shifts orbits by less), and "Collisions"
  for a merger product.
- Eccentricities stay within the host's inner edge and stable zone.
  Resonances hold only while the planet's inner neighbour is unchanged and
  neither has moved.

### The formation snow line

The snow line is the approximate distance where water could freeze in the
planet-forming disc. Ice beyond it provides additional solid material, helping
cores grow large enough to retain substantial gas. For a main-sequence host,
the model uses:

$$
a_{\mathrm{snow}} = 2.7\sqrt{L/L_\odot}\;\mathrm{AU}
$$

A Sun-like host has a 2.7 AU snow line; one at 0.01 solar luminosities has a
0.27 AU line. Giants and white dwarfs retain progenitor-based formation scales;
see [evolved stars](stars.md#how-an-evolved-star-changes-its-planets).

The water fraction varies smoothly with proposed orbit divided by the snow line.
Additional feeding material near/beyond it favours heavier cores, while distant
feeding tapers away. Compact retries reduce feeding mass rather than switching
to rock/dwarf class templates. Composition is chosen before spacing adjustments;
moving an orbit outward never redraws its formation material. Formation and
current irradiation are deliberately different inputs.

### Mass and radius are linked

Radius is derived from the retained constituent inventory by the labelled
fallback structure, which reads it from a table of the layered solver's own
answers: mass, metal and water shares and temperature for a condensed body,
plus gas share and heating for an H/He envelope. A visit solves the layers
inside that radius and does not change it. Any H/He envelope that holds one bar
gives a one-bar reference radius. There is no independent radius scatter or class-based radius lookup.
Escaped H/He and secondary volatiles are tracked separately and excluded from gravitational mass.
See the [composition guide](planet-composition.md) for exact formation priors,
retention convergence bounds, reservoir partition, radius conventions and limitations.

### Hill spacing and resonances

The mutual Hill radius estimates the scale over which two neighbouring planets'
gravity competes with their host. For masses $m_1,m_2$, host mass $M_\star$,
and semi-major axes $a_1,a_2$:

$$
R_H = \left(\frac{m_1+m_2}{3M_\star}\right)^{1/3}\frac{a_1+a_2}{2}
$$

All masses must use the same units. The generator requires both
$a_2-a_1 \ge 10R_H$ and a gap of at least $2\sqrt{3}R_H$ between the inner
planet's apoapsis and outer planet's periapsis. Heavier planets therefore
need more space; eccentric orbits need clearance at their closest approach,
not just a difference between average orbital sizes.

A **mean-motion resonance** is a simple ratio of orbital periods. A 2:1 pair
has its outer planet complete one orbit for every two inner orbits. From
Kepler's law, that means a semi-major-axis ratio of $2^{2/3}$, about 1.59,
not 2. The generator selects resonances only when they meet its spacing
conditions and sets phases to keep conjunctions at the outer planet's apoapsis.
Some systems receive resonant chains.

This is imposed commensurability and phase alignment, not simulated capture,
migration or libration. The spacing conditions are conservative generation
checks, not a guarantee established by evolving an interacting N-body system.

### Rotation and tidal locking

Spin is distinct from orbital motion. Each planet has a **despin reach**:
the distance inside which tides have fully despun it by the system's age.
The despin time grows as a⁶ α ρ Q / (M★² k₂) (Gladman et al. 1996), so the
reach is 0.3 AU for an Earth around the Sun at 4.5 Gyr, scaled by the sixth
root of the rest: M★^⅓, (age / 4.5 Gyr)^⅙, and the planet's own k₂/Q over
its inertia factor and density. k₂ is a uniform elastic body's (Love 1911,
rigidity 10¹¹ Pa), so small rigid bodies hardly respond; Q is 100 for rock
and blends in log to a gas giant's 10⁵ (k₂ 0.4) with the envelope's share.

- **Inside the reach,** rocky planets lock 1:1 when e is under 0.1, hold a
  3:2 resonance (Mercury) to 0.25 and 2:1 beyond. Planets of 10% H/He or
  more have no permanent bulge: they turn pseudo-synchronously (Hut 1981),
  locked only when e is under 0.05.
- **Beyond it,** spin has slowed from the birth spin towards the orbital
  rate by (reach / a)⁶, the share of the despin time that has passed.
- **Thick air** (1 bar or more at the surface, no envelope) between half and
  three times the reach: atmospheric thermal tides hold the planet off
  synchronous rotation (Leconte et al. 2015), so it turns slowly, 1,000 to
  6,000 hours either way, like Venus.
- **Free planets** keep birth spins and tilts drawn continuously by mass and
  envelope, including occasional large tilts.

Tides also **circularise** close-in orbits: eccentricity e-folds over
(4/63) Q′ m a^(13/2) / (√(G M★³) R⁵), with Q′ = 3Q / (2k₂) (Goldreich and
Soter 1966; Jackson et al. 2008), from the provisional structure at
assembly, then by the system's age before heating. Planets on orbits under
3 days end circular, 3 to 10 days near it (mean e 0.02). The spin-orbit
resonance is published in `Spin::resonance` and shown in the inspector.

These outcomes are assigned in closed form during generation, not obtained by
integrating tidal torques. System planes have isotropically distributed poles; planets
within a system generally have small inclinations, with a broader distribution
for bodies below 0.02 Earth masses. Obliquity is the spin-axis tilt, not orbital inclination.
Free spins are slowed where needed so no planet is flatter than
`MAX_FLATTENING` (below). Spins use per-body `{host}/{index}:spin:v3` seeds.

### Shape: flattening by spin

A body round under its own gravity and spinning settles into an oblate
spheroid, its equatorial radius $a$ longer than its polar radius $c$; the
flattening is $f = (a - c)/a$. Its surface is one of equal gravity plus spin
potential, so it is also sea level: water at height zero lies flat on it, and
later heights are measured from it along its normal: `space_simulation::system::surface`
gives the ground as the spheroid plus `height(planet, direction)`, zero until
there is terrain, for drawing and collision alike. `space_simulation::system::shape`
computes the spheroid from mass, radius, inertia factor and spin period (`planet_shape`,
`star_shape`), deterministically, for every crate that needs it.

- **Planets, Darwin-Radau.** With spin parameter $m = \omega^2 a^3 / GM$
  (centrifugal over gravitational acceleration at the equator) and moment of
  inertia factor $k = C/Ma^2$ (0.4 for uniform density, less the more mass
  gathers at the centre):

$$
f = \frac{\tfrac{5}{2}m}{1 + \tfrac{25}{4}\left(1 - \tfrac{3}{2}k\right)^2}
$$

  Generated $k$ comes from the active result's layer integration,
  [documented here](planet-composition.md#inertia).
  It is carried on wire records so clients and spin limits agree. Missing or
  malformed factors use a neutral response of 0.33, never a display-class heuristic.
- **Stars, Roche model** (mass at the centre). The equator sits where
  $GM/R_e + \omega^2 R_e^2/2 = GM/R_p$, up to $1.5R_p$ at break-up. With the
  mean radius kept, $R_e/R_p = 1/(1 - W)$ for $W = \omega^2 R^3 / 2GM$, so
  $f = W$. The Sun comes out at about $10^{-5}$, Altair at 0.18 (0.20).
- **Mean radius kept.** `radius_km` and `radius_solar` stay the radius of the
  sphere of equal volume, so densities are unchanged: $a = R(1-f)^{-1/3}$,
  $c = a(1-f)$. For planets $f(1 - f) = K\omega^2R^3/GM$ then solves in
  closed form, $K$ being Darwin-Radau's factor.
- **Limit.** `MAX_FLATTENING` is 0.2: a star that flat spins at about 0.93
  of its break-up speed, and a fluid planet much flatter stops being a
  spheroid (Haumea is a three-axis ellipsoid). Generation slows faster spins
  to it (`fastest_planet_hours`, `fastest_star_hours`); a tidally locked
  planet keeps its orbit's period, and its shape is capped instead.

Not modelled: three-axis shapes of very fast or tidally stretched bodies,
non-hydrostatic shape (Mars's is partly held up by Tharsis), and the bulge's
pull on orbits ($J_2$).

## Formation priors and retained structure

`system/generation/materials.rs` isolates tunable population heuristics. These are not
observationally fitted disc-accretion models. For proposed formation distance
`x=a/snow`, ice availability is `I=x⁴/(1+x⁴)`. The local typical core
blends the disc's inner and outer typical cores as `inner^(1−I) × outer^I`,
times `max(x,1)^0.75/(1+(x/5)²)`: beyond the snow line the mass a core reaches
before it stops drawing in solids grows with distance, until the disc thins.
Heavy mass is that typical core times a log-uniform 0.25–4, capped by what is
left of the budget on its side of the snow line (see [the disc](#the-disc)). Water is `I × uniform(0.05,0.6)` of heavy mass.

Secondary molecules follow ice lines like water's, at 3, 10 and 15 snow-line
distances for CO₂, CH₄ and N₂ (about 70, 30 and 22 K; Öberg, Murray-Clay and
Bergin 2011), each condensing as `I_i=(x/x_i)⁴/(1+(x/x_i)⁴)`:

- **Share of heavy mass:** log-uniform 1e-7–0.003 from rock, times
  `1 + 10 × mean(I_i)`, capped at 0.003, the structure model's trace
  allowance. The median rises about elevenfold from inside the CO₂ line to
  beyond the N₂ line; the cap stops the top of the range rising.
- **Mix by weight:** CO₂ `c + 2 I_CO₂`, N₂ `(1−c) + 2 I_N₂`, CH₄
  `0.01 + I_CH₄`, Ar 1% of the total, with `c` uniform 0.05–0.9 for gas
  outgassed from rock.
- NH₃ and CO are not separate materials: CO goes with N₂, which freezes at
  nearly the same temperature, and ammonia is not drawn. The remainder is metal
and silicate. Metal's share of rock (the core mass fraction) is the disc's own
share plus a normal spread of 0.03, clamped to 0.1–0.5, except for rare
outliers: a stripped mantle like Mercury's (metal 0.5–0.8) with a chance of 2%,
rising to 10% close in as `0.02 + 0.08/(1+(x/0.2)²)`, and an iron-poor body like
the Moon (metal 0.02–0.15) with a chance of 2%. No free O₂ is drawn.

Heavy material starts in interior (rock/metal) or unresolved condensed volatiles
(water/secondary molecules). This is an initial accounting allocation, not a
solved phase state.

### The disc

Each host (a star or close pair) draws one disc from its own `{host}:disc`
seed (`materials::Disc`). Everything its planets share comes from it, so
neighbours resemble each other and the planet count is an outcome.

| Quantity | Draw |
| --- | --- |
| Metallicity [Fe/H] | Normal about the birth component's mean, minus 0.03 dex per Gyr of age beyond 4.5: nucleus and nuclear disc +0.15 ± 0.3, arms +0.05 ± 0.15, thin disc 0 ± 0.2, bulge 0 ± 0.4, thick disc −0.6 ± 0.3, halo −1.5 ± 0.5. Clamped to −2.5…+0.5 |
| Base | `30 M⊕ × 10^(0.3 N)`, `N` standard normal |
| Inner share | Uniform 0.02–0.7: the solids that drift inside the snow line before an outer core dams them |
| Outer solids | Base × (1 − share) × `min(M_host, 2)` × `10^[Fe/H]` |
| Inner solids | Base × share × `min(M_host, 2)^0.3` × `10^(0.5 [Fe/H])` |
| Typical cores | Each side's solids × its own log-uniform 0.05–0.25: many small planets or a few large. One planet then sits within a factor of four of its local typical core, so a system mixes sizes |
| Metal share | Core mass fraction of rock: 0.31 ± 0.04 from the host's iron against magnesium and silicon, 0.06 lower for the alpha-enhanced thick disc and halo |
| Spacing | Typical ratio of neighbouring orbits, log-uniform 1.25–2.8, with ±17% per pair |
| Extent | Snow line × log-uniform 4–60 |
| Lifetime | Log-uniform 1–10 Myr, divided by the host's mass above one solar mass (gas accretion) |

The two budgets give systems their shape:

- **Inner and outer differ.** A small inner share leaves a few Mercury- to
  Earth-mass planets inside the snow line and giant cores beyond, as in the
  Solar System; a large one makes a chain of super-Earths or sub-Neptunes
  (Lambrechts et al. 2019). Cores beyond the snow line are typically several
  times heavier than inside it.
- **Host mass and metallicity act mostly on the outer disc.** Close-in
  planets carry about the same heavy mass round M dwarfs as round Sun-like
  stars and are still found round metal-poor stars (Mulders, Pascucci and
  Apai 2015; Petigura et al. 2018), while giants need massive, metal-rich
  discs. Heavier stars' discs disperse sooner, which limits their giants.

Planets are proposed outward. Each takes its heavy mass from what is left of
the budget on its side of the snow line. When the inner budget runs out, the
next planet is placed just beyond the snow line (a gap like the asteroid
belt's) and draws from the outer budget. Placement stops when under a Pluto
mass (0.0022 Earth masses) of the outer budget remains or would be drawn,
when the next orbit lies beyond the disc's extent, the companion limit or
1,000 AU, or at 14 planets. Hill spacing can still push an orbit
outward from where it was proposed. Systems with spacing under 1.45 are
dynamically cold (low eccentricity and inclination) and half of them are
resonant chains.

Not modelled: pebble or planetesimal accretion and giant impacts as processes
(their outcome is drawn as [late assembly](#formation-priors-and-retained-structure)).
Migration is applied afterwards ([dynamics](#dynamics-after-the-disc)).
The metallicity is not yet stored on the star or shown in the inspector.

**Gas accretion.** A core gathers gas only as fast as its envelope can cool, so
the gas/heavy mass ratio follows a cooling-limited law (`materials::gas_ratio`):

`0.06 × L × (M_heavy/5)^p × τ^0.4 × clamp(x^0.4, 0.3, 3) × scatter`

- `τ` is the gas disc's lifetime in Myr, log-uniform 1 to 10, drawn once per
  host (`{host}:disc`) so neighbours share it.
- The distance term gives colder, more distant gas a larger envelope.
- `scatter` is log-uniform from a third to three, standing for opacity and
  when the core formed.
- `p` is 1.7 from 5 Earth masses up, the cooling law's steep rise towards
  runaway, and 0.6 below. What a lighter core keeps once the disc has gone
  depends only weakly on its mass: a few percent, not a trace. A steep fall
  there forms envelopes of 0.1% to 1%, which sit at 1.5 to 2 Earth radii and
  fill the radius valley.
- `L = min(1, M_heavy/1.5)⁴` leaves a core under 1.5 Earth masses, whose pull
  barely reaches past its surface, next to no gas.
- `onset=clamp((M_protected-0.1)/0.1,0,1)` still excludes unsupported
  small-envelope bodies. `M_protected` subtracts all accessible
  water/secondary material from heavy mass, so subsequent escape cannot move a
  trace envelope below the 0.1 Earth-mass domain.

**Late assembly.** Small cores mostly finish growing by giant impacts over
tens of millions of years, after the gas disc has gone (as Earth, Venus and
Mars did), so they gather no primordial H/He at all. Each planet finishes
late with chance `1/(1+(M_heavy/M_half)⁴)`
(`materials::late_assembly_chance`), and then its gas ratio is zero:

- `M_half` is 1.5 Earth masses inside the snow line and 1 far beyond it,
  blended by ice availability `I`: pebbles grow cores faster past the snow line.
- It is scaled by `sqrt(3 Myr / τ)`: a longer-lived disc lets more cores
  finish inside the gas.
- An Earth-mass core inside the snow line finishes late 84% of the time with
  a 3 Myr disc, a 2 Earth-mass core 24%, a 4 Earth-mass core 2%. Sub-Neptune
  cores therefore keep their envelopes and the radius valley's population.

Late-assembled planets keep their outgassed secondary volatiles, which is what
gives Earth-mass worlds N₂, CO₂ or steam air instead of a thin H₂ envelope.

When the ratio reaches 0.5 the envelope contracts under its own weight and
accretion **runs away**. The core mass at which that happens is the critical
core mass: about 13 Earth masses at the snow line for a 3 Myr disc with no
scatter, about 27 close in and 7 far out, lower for long-lived discs. A runaway
planet's ratio is set by the disc instead:
`max(0.5, log_uniform(1,100) × min(M_host,1) × τ/3)`, from a Neptune caught as
the gas left to a giant of several Jupiter masses. Lighter hosts have lighter
discs. Nothing is drawn between a contracting envelope and a runaway.

These are formation priors, not a disc-accretion simulation: no gap opening, no competition between neighbours for gas, and the disc lifetime
does not yet set the 3 Myr dispersal age used by [H/He loss](#hhe-loss).
Gas is 75% H₂ and
25% He by mass, limited to 3,900 minus heavy mass in
Earth units, within the structure domain. All allocations are scaled together if formation
mass exceeds 0.4% of current host mass. The recomputed sum is the source budget.

The formation mass sets conservative Hill spacing. Two algebraic inequality
solutions replace unbounded outward stepping; the host-mass cap keeps both
denominators positive. Resonances and companion bounds still constrain final
placement, and nothing is placed beyond 1,000 AU. The proposed formation location
is retained even when spacing moves the final orbit outward. Evolved hosts keep
their existing progenitor snow/inner scales rather than using present luminosity.

Retention shares the cached 32-phase all-star heating and activity/history-weighted
loss forcing. `system/forcing.rs` holds validated thermal/loss inputs, prepared
before retention or atmosphere partition: flux, loss forcing, age, the original
per-body seeded albedo and the hosts' XUV history. Its atmosphere-free
environment adapter cannot import previous pressure, partition or boundary
geometry into a trial. Derived atmosphere output is built separately from the
same inputs.

### H/He loss

H/He is lost in two stages, both on `fallback::initial` structures (never
`structure::derive` or a layered/EOS solve). Accessible secondary loss is applied
first, using the fixed pre-loss source structure (see below), and is not
iterated inside the H/He solve. All remaining heavy material enters every trial.

**Boil-off.** Once the gas disc is gone, an envelope whose top is too weakly
bound flows away. The measure is hydrogen's binding in units of thermal energy,
`Λ = G M μ_H2 / (R k T_eq)`, with `T_eq` from the forcing (floored at 20 K) and
`M`, `R` the trial structure's own. The floor is `Λ = 20`, equivalent to the
planet reaching a tenth of its Bondi radius.

- If the **bare** body (no H/He) is under the floor, it keeps nothing
  (`RetentionSolve::BoiledOff`).
- Otherwise, if the full envelope at disc dispersal (3 Myr, or the system's age
  if younger) is under the floor, the kept share is bisected (20 steps, one
  part in 10⁶) down to where the planet just meets it. The bare end is bound
  and the full end is not, so a crossing is bracketed without a monotone
  radius law.

**Photoevaporation.** From disc dispersal to the system's age, energy-limited
loss is stepped over 24 log-spaced intervals. Each step removes

`Δm = ε π R³ Φ / (G M)`

where `ε = 0.1`, `M` and `R` come from the fallback at the step's (geometric
mean) age and current envelope, and `Φ` is the XUV energy per square metre
received in the step. Because radius is re-read every step, a young inflated
envelope loses fastest, and a thinning envelope can run away to a bare core:
when the envelope is exhausted the planet is exactly bare, not asymptotically
thin (`RetentionSolve::Integrated { steps }` with fewer than 24 steps).

`Φ` integrates the hosts' XUV flux: `3.16×10⁻⁴` of each star's bolometric flux
while its activity is saturated, then falling as the inverse of age. The
saturation age is `0.1 Gyr / M*²`, clamped to 0.05 to 3 Gyr, so low-mass stars
stay active longer. This is the same activity law as the secondary loss proxy,
without its hot-star factor. With several stars the saturated fluxes add and
one flux-weighted saturation age is used.

Named approximations:

- Present bolometric flux stands in for the whole history: no pre-main-sequence
  brightening, and an evolved host's present luminosity is applied to its past.
- XUV is absorbed at the reference radius, with no Roche-lobe correction and no
  recombination or photon-limited regimes. Fixed efficiency.
- H₂ and He share one retained fraction (no fractionation). Rock, metal and
  protected volatiles are untouched.
- The orbit is the final one; no migration history.
- Finer stepping (192 steps) changes a surviving envelope by under 2% of the
  original gas in the tested cases. Bodies near the stripping threshold are
  sensitive to step count, as they are to every input.

Re-evaluation always starts from immutable source H/He, so loss is not
compounded. Mass, radius, inertia and descriptive classification are updated
together; neighbour stability is checked again with retained masses, without
moving any orbits. Work is bounded by 47 fallback evaluations per planet (one
bare, at most 21 for boil-off, 24 steps and the final structure), each using
fits and fixed profile quadrature, plus one pre-loss secondary reference.
No-envelope inputs bypass all of it. Valid zero irradiation reaches the fit's
documented low-flux bound rather than being replaced with Earth flux.

Formation starts with a validated fallback result; final retention replaces it
and installs every live field from it together (see
[live projection](planet-composition.md#live-projection)). Neither stage runs `structure::derive`.
Retained population values changed at this cutover; archived P2 census evidence
belongs to its original inputs.

## Stable identities

- Generation is keyed by star ID. `space_simulation::star(id)`,
  `planetary_system(id)`, `planet_count(id)` and `plane_tilt(id)` take any
  star ID. Changing a key moves every body it seeds.
- A `Planet` has a stable ID made from its host's ID and orbit index:
  `key/n` around a single star, `key#B/n` around one member of a multiple,
  `key#AB/n` around a close pair (`Planet::host`).
- Body properties and orbital elements are determined by generation, not by
  optional information attached to a body. Overlay-specific identity and slot
  rules belong in [the information-overlay guide](../shared/information-overlay.md).
- Each system has its own orbital-plane tilt (`plane_tilt`), including pages
  belonging to one constellation.

## Atmospheric foundation

The [composition calibration census](planet-composition.md#calibration-census-and-regression-scope)
records reproducible reference structures, population distributions and known
artefacts, including the approximate giant turnover.
It is not an observational occurrence fit or proof of resolved interior physics.

After the full stellar hierarchy and stable planetary orbits are known,
the [physical atmosphere model](atmospheres.md) assigns each planet an approximate
environment: all-star mean heating, atmospheric retention, gas mixtures,
reference pressure and isothermal column estimates. Separate seeds preserve
orbital generation. Atmospheric supply and cold condensates use the same conserved
material budget as bulk structure, never a class prior. The inspector
shows generated air, and per-planet optical conversion supplies rendering.
Selected-planet debug air remains an optional override.

## Presentation and limitations

Planets retain physical radii in every presentation mode. Table layout is
presentation-only; leaving it restores current simulated positions. Constellation
view never moves stars. Rendering and camera flights are explained in the
[client guides](../README.md#client).

There is no N-body simulation and no moons. Collisions and scattering are drawn
once at generation ([dynamics](#dynamics-after-the-disc)); orbital motion is
analytical, not the result of integrating forces between generated bodies.

## Scientific basis and approximations

Composition-based radii and retention are documented with their sources in the
[composition guide](planet-composition.md). Host-mass acquisition loosely preserves
the trend in Johnson et al. (2010); neighbour-spacing choices are inspired by
Chambers et al. (1996) and Pu & Wu (2015). Tidal-spin prescriptions draw on
Solar System examples and the trends discussed by Gladman et al. (1996).
These are simplified fits/heuristics implemented under simulation `system/generation`,
not exact reproductions of the cited models.

The model does not solve atmospheric chemistry, surface climate, habitability,
tidal torques step by step, or secular orbital perturbations.
A class such as "rocky" describes the generated model, not a prediction that
the world is Earth-like or habitable.
