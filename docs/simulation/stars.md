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
(supergiant), set by the star's stage. For example, `G2 V` means a relatively hot G-class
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
galactic component -> birth mass, age and metallicity -> evolutionary track
                   -> stage, present mass, radius, temperature and luminosity
                   -> companion hierarchy and planet-forming conditions
```

The Kroupa initial mass function makes low-mass births much more frequent than
high-mass ones: the number per mass interval scales as $M^{-1.3}$ below
0.5 solar masses and $M^{-2.3}$ above it, continuously joined. The sampled
range is 0.08 to 100 solar masses. A region's formation history supplies the
age, which is why old halo populations and young arms look different, and
age and region together give the metallicity ([Fe/H]; see
[planetary systems](planetary-systems.md#the-disc)).

Every star then reads what it is today from published evolutionary tracks
(see [evolutionary tracks](#evolutionary-tracks)): its luminosity, radius,
present mass and phase. Temperature follows from the Stefan–Boltzmann relation,
$T = 5772\,\mathrm{K}\,(L/R^2)^{1/4}$; the spectral type, the plain name, the
luminosity class and the spin are read off the stage and temperature. Nothing
is drawn from a label.

| Example, [Fe/H] = 0 | Today |
| --- | --- |
| 1 solar mass at 4.58 billion years | 1.11 solar luminosities, 1.03 solar radii, 5,850 K (MIST's rotating tracks run slightly bright) |
| 0.5 solar masses at 4.58 billion years | 0.040 solar luminosities, 0.47 solar radii, 3,790 K |
| Lifetimes | 1 solar mass: 11.5 billion years; 2: 1.34; 5: 0.12; red dwarfs outlive the tracks |
| White dwarfs left | 1 solar mass: 0.54 solar masses; 2: 0.59; 5: 0.89 |
| Metallicity | 1 solar mass lives 6.4 billion years at [Fe/H] −1 and 15.3 at +0.5: metal-poor stars are hotter and brighter, and die sooner |

A star's life runs young (contracting onto the main sequence), main
sequence, subgiant, then up the red giant branch, burning helium (the red
clump, horizontal branch or a massive star's blue loop), up the asymptotic
giant branch, and a short-lived pre-white dwarf (`PG1159`). Stars that end
their tracks below about 6.5 solar masses at [Fe/H] = 0 become white dwarfs
and cool on their own tracks; heavier ones collapse into neutron stars or
black holes, which are not stars and are redrawn. Evolved stars from 8 solar
masses up are supergiants.

**This is evolution evaluated during generation, not evolution driven by the
simulation clock.** Advancing time moves orbits and spins; it does not age stars,
turn them into giants, trigger supernovae or cool white dwarfs during a session.

## Evolutionary tracks

The table (`crates/simulation/resources/stellar-tracks.bin`, 8.1 MB, read by
`star/tracks.rs`) is built by `scripts/prepare-stellar-tracks.py` from three
published sets, all under CC BY 4.0:

| Part | Source |
| --- | --- |
| Stars, 0.1 to 300 solar masses, [Fe/H] −1 to +0.5 in 7 steps, from the pre-main sequence to white-dwarf cooling or carbon burning | MIST v1.2 (Choi et al. 2016; Dotter 2016), rotating (v/v<sub>crit</sub> = 0.4), by equivalent evolutionary point, as shared in the Starlord standard grids (Thorngren & Schlaufman, [doi:10.5281/zenodo.24692788](https://doi.org/10.5281/zenodo.24692788)) "with the permission of their creators" |
| White dwarf cooling, by white dwarf mass, [Fe/H] = 0 | MIST white dwarf cooling tracks (Bauer & Dotter 2025, [doi:10.5281/zenodo.15242047](https://doi.org/10.5281/zenodo.15242047)) |
| Brown dwarfs and planetary masses, 0.0005 to 0.08 solar masses, [Fe/H] = 0 | Sonora Bobcat (Marley et al. 2021, ApJ 920, 85, [doi:10.5281/zenodo.5063476](https://doi.org/10.5281/zenodo.5063476)) |

How it is read, and its approximations:

- **By evolutionary point, not age.** MIST marks the same stage on every track
  with the same equivalent evolutionary point (zero-age main sequence,
  turnoff, red giant tip, helium burning, and so on). A lookup blends the four
  tracks around the star in log mass and [Fe/H] at each point, then searches
  the points for the star's age, so short phases stay sharp instead of
  smearing between tracks of different lifetimes. Every third point is kept,
  and every primary one.
- **Repairs at build time.** Tracks that stop before their star's end (some
  low masses stop at the main sequence, many intermediate masses at the
  post-AGB point) are completed from the nearest complete masses on either
  side at the same metallicity. Ages are made strictly increasing along each
  track.
- **Ends.** A track ends by time (it outlives the table, as red dwarfs do), as
  a white dwarf (it reaches the cooling sequence; its present mass there is
  the white dwarf's), or by collapse (it ends at carbon burning, from 6.5
  solar masses).
- **Metallicity** outside −1 to +0.5 reads the nearest edge: halo stars, at
  about −1.5, are read at −1. White dwarf cooling is at [Fe/H] = 0 for all.
- **Below 0.1 solar masses** Bobcat takes over at 0.08, bridged in log mass to
  MIST's 0.1 solar mass track, both at solar metallicity.
- **Discs** formed as the star reached the main sequence, so snow lines and
  inner edges follow `zams_luminosity`, the light at the zero-age main
  sequence for the star's birth mass and metallicity.
- **Tiers** draw stars from a plane of birth mass by evolutionary point; see
  [cells and brightness tiers](galaxy.md#cells-and-brightness-tiers).

Each star carries its system's age (`Star::age_gyr`), its stage
(`Star::stage`: pre-main sequence, main sequence, subgiant, giant,
supergiant or white dwarf) and its system's metallicity (`Star::metallicity`).

## How an evolved star changes its planets

Planet-forming conditions remember the progenitor, not just the star's current
brightness. The snow line comes from the zero-age main-sequence luminosity of
its birth mass and metallicity. Mass the star has lost since widened every
surviving orbit by the ratio of birth to present mass, and an evolved star
(giant, supergiant or white dwarf) has swallowed what came within three of the
widest radii it has reached, approximating engulfment. Thus a now-faint white
dwarf need not have planets packed near the snow line implied by its current
light. These are generation rules, not time-integrated mass loss or a replay
of actual planet formation.

## Stellar populations

- Galactic stars (`galactic_star(id, component)`, `GalaxyModel::star(id, p)`)
  draw a Kroupa birth mass, an age from the component's formation history and
  a metallicity, then evolve on the tracks. Neutron stars and stellar black
  holes are redrawn: `stars` counts star systems only. Their systems come from
  `galactic_bodies(id, component)`.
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

The source model draws on Kroupa (2001) for birth masses, the MIST
evolutionary and white-dwarf cooling tracks (Choi et al. 2016; Dotter 2016;
Bauer & Dotter 2025) for every star, and Sonora Bobcat (Marley et al. 2021)
below the hydrogen-burning limit. Multiplicity follows observational trends discussed by Raghavan
et al. (2010), Winters et al. (2019) and Moe & Di Stefano (2017).
Hierarchy spacing uses a Mardling & Aarseth (2001)-inspired criterion;
planet stability zones use Holman & Wiegert (1999) fits, with close-binary
planet suppression inspired by Kraus et al. (2016).

These are simplified prescriptions, not full stellar structure/evolution
calculations or dynamical stability proofs. Interacting binaries, mass
transfer, brown dwarfs as stars and stellar neutron-star/black-hole
populations are not modelled here. The rendered central black hole is a separate galactic object.
The authoritative fits and sampling assumptions live in
`crates/simulation/src/star/`; cited models are inspirations,
not claims that every detail of those studies is reproduced.
