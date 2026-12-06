# Stars and multiple systems

Stellar properties come from a birth mass and age, while companion generation
builds a stable hierarchy of stars and barycentres. See [the galaxy model](galaxy.md)
for regional populations and [planetary systems](planetary-systems.md) for planets
inside the hierarchy's stable zones.

## Reading a star's type

A spectral class describes temperature, not age. The main-sequence order is
**O, B, A, F, G, K, M**, hottest to coolest. Night Sky uses these approximate
temperature bands to assign labels:

| Class | Temperature | Typical description |
| --- | --- | --- |
| O | 30,000 to 60,000 K | Blue, very hot and short-lived |
| B | 10,000 to 30,000 K | Blue-white |
| A | 7,500 to 10,000 K | White |
| F | 6,000 to 7,500 K | Yellow-white |
| G | 5,200 to 6,000 K | Sun-like, traditionally called yellow |
| K | 3,700 to 5,200 K | Orange |
| M | 2,600 to 3,700 K | Red dwarf, orange in realistic rendering |

Within a class, a digit runs from 0 at the hot end to 9 at the cool end.
The trailing luminosity class separates **V** (main sequence, and young stars
still contracting onto it), **IV** (subgiant), **III** (giant) and **I**
(supergiant). For example, `G2 V` means a relatively hot G-class
main-sequence star, not a giant. These are temperature-based approximations,
not classifications computed from simulated absorption spectra.

White dwarfs use a different label, `DA` plus a temperature index. In the model
the index is roughly `50,400 / temperature_K`, rounded and limited to 1 to 9.
This is a simplified designation, not an atmosphere or spectral-line simulation.
A white dwarf can be hot but faint because its emitting surface is small;
a cool giant can be bright because its surface is enormous.

## From birth mass and age to a star

Galactic generation follows this chain:

```text
galactic component -> birth mass and age -> evolutionary stage
                   -> present mass, radius, temperature and luminosity
                   -> companion hierarchy and planet-forming conditions
```

The Kroupa initial mass function makes low-mass births much more frequent than
high-mass ones: the number per mass interval scales as $M^{-1.3}$ below
0.5 solar masses and $M^{-2.3}$ above it, continuously joined. The sampled
range is 0.08 to 100 solar masses. A region's formation history supplies the
age, which is why old halo populations and young arms look different.

A star on its track (contracting onto the main sequence, on it, or a subgiant)
takes its luminosity and radius from published evolutionary tracks by birth
mass and age (see [evolutionary tracks](#evolutionary-tracks)); temperature
follows from the Stefan–Boltzmann relation, $T = 5772\,\mathrm{K}\,(L/R^2)^{1/4}$,
and the spectral type, its label and its spin are read off the temperature.
A one-solar-mass star at 4.57 billion years has 1.08 solar luminosities, 1.02
solar radii and 5,840 K; at half a solar mass and the same age, 0.038 solar
luminosities, 0.48 solar radii and 3,690 K.

A star leaves its track at the track's end: about 11.5 billion years for one
solar mass, 5.0 for 1.25, and never for red dwarfs, whose tracks outlast the
galaxy. The next 10% of that lifetime is assigned a giant/supergiant phase.
Older births below 8 solar masses leave white dwarfs. More massive expired births
would leave neutron stars or black holes and are redrawn rather than represented.
Giant radii/temperatures are drawn from simplified branch ranges; white dwarfs
use an approximate remnant mass, mass-dependent radius and cooling law.

**This is evolution evaluated during generation, not evolution driven by the
simulation clock.** Advancing time moves orbits and spins; it does not age stars,
turn them into giants, trigger supernovae or cool white dwarfs during a session.

## Evolutionary tracks

The table (`crates/simulation/resources/stellar-tracks.bin`, read by
`star/tracks.rs`) is a regular grid of log luminosity and log radius over
log birth mass (0.0005 to 1.25 solar masses, 341 steps) and log age (1 million
to 15 billion years, 210 steps), with each node's phase and each mass's track
end. `scripts/prepare-stellar-tracks.py` builds it from two published sets,
both at solar metallicity and both under CC BY 4.0:

| Masses | Source |
| --- | --- |
| 0.0005 to 0.08 solar (about 0.5 to 84 Jupiter masses) | Sonora Bobcat evolution tables, Marley et al. 2021, ApJ 920, 85, [doi:10.5281/zenodo.5063476](https://doi.org/10.5281/zenodo.5063476) |
| 0.10 to 1.25 solar | Spada et al. 2013, ApJ 776, 87, YREC tracks with PHOENIX surface conditions, solar-calibrated mixing length, as redistributed in [doi:10.5281/zenodo.15729101](https://doi.org/10.5281/zenodo.15729101) |

The Spada copy is a redistribution by third parties (Soucasse & Nicholls),
who labelled it CC BY 4.0; the original tracks are on the authors' Yale
pages without a stated licence.

How the table is read, and its approximations:

- Between two source tracks, values are interpolated at fixed age, linearly in
  log mass, and the same bridges Bobcat's 0.08 to Spada's 0.10 solar masses.
  The table is resampled once, when it is built, so a lookup is one bilinear
  interpolation in log mass and log age.
- Phases: Spada's tracks are on the pre-main sequence while gravitational
  contraction gives over 1% of the light, and past the main sequence once
  core hydrogen falls below a mass fraction of 0.001.
- Above 1.25 solar masses, the old power laws continue the table
  homologously: a star at a share of its life is the 1.25 solar mass track at
  the same share, scaled by $L \propto M^4$ ($\sqrt{2} M^{3.5}$ above 2),
  $R \propto M^{0.8}$ and lifetime $\propto M^{-2.5}$. Every property is
  continuous across the edge at every age. A full grid for every mass and
  phase (MIST) is planned; see the
  [galaxy population plan](../plans/galaxy-population.md).
- Ages under 1 million years read the first age.
- Brightness tiers draw stars on their track from the plane of birth mass and
  age; see [cells and brightness tiers](galaxy.md#cells-and-brightness-tiers).
- A star's disc formed as it reached the main sequence, so snow lines and
  inner edges follow `zams_luminosity`, the light at the first node on the main
  sequence, not today's.

Each star also carries its system's age (`Star::age_gyr`), its stage
(`Star::stage`: pre-main sequence, main sequence, subgiant, giant,
supergiant or white dwarf) and its system's metallicity (`Star::metallicity`,
[Fe/H]). Metallicity does not yet change a star's light or size: the table is
at solar metallicity.

## How an evolved star changes its planets

Planet-forming conditions remember the progenitor, not just the star's current
brightness. A giant's inner boundary excludes planets within three current
stellar radii, approximating engulfment. Its formation snow line still comes
from the zero-age main-sequence luminosity of its birth mass.

For a white dwarf, the model widens surviving orbital scales by the ratio of
progenitor mass to remnant mass. It also removes the inner region associated
with the giant phase. Thus a now-faint white dwarf need not have planets packed
near the snow line implied by its current light. These are generation rules,
not time-integrated mass loss or a replay of actual planet formation.

## Stellar populations

- Galactic stars (`galactic_star(id, component)`, `GalaxyModel::star(id, p)`)
  draw a Kroupa birth mass and an age from the component's formation history,
  then evolve (main sequence, giant or supergiant, white dwarf). Neutron stars
  and stellar black holes are redrawn: `stars` counts star systems only. Their
  systems come from `galactic_bodies(id, component)`.
- Host mass sets orbital periods (`StarSystem::host_mass`); radius and
  temperature determine the drawn size and `spectral_colour`, and stellar
  properties shape planet formation.
- Stars and planets carry a `Spin`. Their spins draw from their own seeds,
  so changing spin does not move an orbit. Spin flattens a star (the Roche
  model, see [shape](planetary-systems.md#shape-flattening-by-spin)); no star
  is generated spinning so fast it would be flatter than 0.2, a few fast hot
  stars are slowed to that.

## Companions and hierarchy

- Multiple stars (`crates/simulation/src/star/multiple.rs`): every drawn star is a
  system's primary, its brightest star, and draws its companions from the same
  sequence (no separate seed): `{id}:star` for galactic stars, and
  for tiered stars `{id}:tier` for what sets their light, `{id}:star` for
  the rest.
- Multiplicity rises with mass (about 26% of red dwarfs, 46% of Sun-like stars,
  most B stars), a quarter of multiples have three or four stars, and about a
  quarter of white dwarfs have companions (all tested).
- Companions share the primary's age, so some born heavier are white dwarfs;
  ones a giant phase would have engulfed are gone.
- Pairs nest hierarchically (`Barycentre`, innermost first, the last holding
  the system), each a two-body orbit widened to stay stable (Mardling & Aarseth).
  Stars are lettered down the hierarchy (a close pair AB, its distant third C).
- Initial separations are drawn up to 20,000 AU, but mass loss and stability
  adjustments can widen them further. A post-widening hierarchy with maximum
  stellar separation over 100,000 AU is rejected, retaining only its primary.
  This is an explicit alpha approximation for disrupted ultra-wide systems,
  not an integration of galactic tides. Compact light/extent generation and
  full body generation apply the same rule. Besides avoiding unbounded bound
  hierarchies, it bounds how far craft look for systems to enter (see
  [frames and arrival](craft.md#frames-and-arrival)); planets add at
  most 1,000 AU apoapsis around their host. This generation bound does not impose
  a travel boundary or collision protection on unsafe manual warp.
- Planets orbit one star inside its stable zone, or a pair closer than 1 AU
  from outside it (Holman & Wiegert); pairs under 50 AU keep planets a third
  of the time.
- `bodies(key)`/`cell_bodies(id)` build a whole system; `member_position` and
  `planet_position` place stars and planets from the outermost barycentre.
  `galaxy_nav::generated` builds from `Bodies`. The IMF describes primaries;
  companions add about a third more stars, mostly red dwarfs.

## Understanding the companion hierarchy

A barycentre is a centre of mass, not an additional luminous object. In a
binary, both stars orbit it; in a triple, an inner pair's barycentre can orbit
with a distant third star. A quadruple can be two pairs orbiting each other or
a nested chain. The primary is the brightest star, not necessarily the most
massive object at birth.

Companion masses are sampled as fractions of the birth primary's mass, with a
small excess of near-twins. Separations are broadly log-normal: typically
tighter for red dwarfs than Sun-like stars. Close companions can eliminate
planets or truncate their allowed orbits. An **S-type** planet orbits one star
inside a companion-imposed outer boundary; a **P-type** planet orbits both stars
outside a close pair's inner exclusion zone. Stability boundaries depend on
separation, mass ratio and eccentricity, not distance alone.

See [orbits](orbits.md#nested-barycentres) for how these centres of mass move,
and [planetary systems](planetary-systems.md) for generation within their zones.

## Scientific basis and approximations

The source model draws on Kroupa (2001) for birth masses, the evolutionary
tracks of Spada et al. (2013) and Sonora Bobcat (Marley et al. 2021) for stars
on their track, and a Mestel-inspired white-dwarf cooling fit. Multiplicity follows observational trends discussed by Raghavan
et al. (2010), Winters et al. (2019) and Moe & Di Stefano (2017).
Hierarchy spacing uses a Mardling & Aarseth (2001)-inspired criterion;
planet stability zones use Holman & Wiegert (1999) fits, with close-binary
planet suppression inspired by Kraus et al. (2016).

These are simplified prescriptions, not full stellar structure/evolution
calculations or dynamical stability proofs. Metallicity's effect on stars,
interacting binaries, mass transfer, brown dwarfs as stars and stellar
neutron-star/black-hole populations are not modelled here. The rendered central black hole is a separate galactic object.
The authoritative fits and sampling assumptions live in
`crates/simulation/src/star/`; cited models are inspirations,
not claims that every detail of those studies is reproduced.
