# Planet generation: one model and a varied population

## Status and goal

**Complete, 3 December 2026.** G1 and G2 complete 14 November 2026. G3
steps 1 to 3 and 4.1 to 4.3 complete 16 November 2026; steps 4.4 and 4.5 were
replaced by "Layers from the table" (decision of 16 November 2026),
implemented 17 November 2026 with the swap deleted and checked in the game.
G4 items 1 to 8 implemented 2 December 2026, with a radius-valley tuning pass,
two discs per host, steam drying, collision mergers and planet history in the
inspector. Item 9 (late assembly) followed on 3 December 2026 after a look in
the game found Earth-mass planets mostly buried under thin H₂ envelopes.
What is left is listed under [deferred](#deferred).**
Current behaviour
is described in [planetary systems](../simulation/planetary-systems.md) and the
[composition guide](../simulation/planet-composition.md).

Two goals, in this order:

1. **One source of truth.** A planet's mass, radius, surface pressure, surface
   temperature, surface type and escaped material are decided once by one
   physical model. The layered solve may add detail to that answer; it may not
   change it.
   - **A visit shows the final planet** (goal extended 16 November 2026).
     Nothing drawn or simulated changes after generation: not shape,
     atmosphere, surface or mass field. Anything that arrives later is
     interior detail for the inspector only, so the client's swap of one
     result for another, and every rule guarding it, can be deleted.
2. **A realistic and highly varied population.** Formation priors follow
   physical causes (disc mass, metallicity, snow and ice lines, core mass,
   stellar activity), and every change is judged on whether it keeps or widens
   the range of worlds a player can find.

This is still a simulator, not a research code: prefer the simplest plausible
model, with named and bounded approximations.

| Document | Owns |
| --- | --- |
| This plan | Delivery order, decisions and acceptance for G1 to G4 |
| [Planetary systems](../simulation/planetary-systems.md) | Implemented generation behaviour |
| [Composition guide](../simulation/planet-composition.md) | Implemented structure, retention and adoption |
| [Composition plan](planet-composition.md) | History of the layered solver and fallback (P1 to P4) |

## Evidence: where the two passes disagree

From the coverage report of 13 November 2026 (399 systems, 4,367 planets,
`data/tmp/composition-coverage.{md,tsv}`). "Fast" is the synchronous fallback
with its reference partition; "detailed" is the layered result.

| Measure | Result |
| --- | --- |
| Planets with a detailed result | 3,663 (83.9%); 704 stay on the fast model |
| Radius difference, rock and water route | 1.5% median, 9.7% p95, 15.3% maximum |
| Radius difference, envelope route | 2.4% median, 22.8% p95, 70% maximum |
| Sub-Neptune radius, detailed against fast | 3.7% smaller at the median, 27% smaller at p5 |
| Surface pressure differing by more than 100x | 338 of 2,221 comparable rock and water planets |
| Greenhouse warming above 300 K, absent from the fast pass | 330 planets |
| Extra gas lost in the detailed pass | 457 planets, up to 3.7% of mass |
| Labelled rocky, metal-rich or water-rich with a one-bar envelope surface | 303 planets |
| Detailed cost per planet | 304 ms mean; envelopes 755 ms median; 6.2 s maximum |

Causes, none of them numerical precision:

- **Different rules.** The fast partition exposes 0.001% of water; the layered
  solve exchanges all of it. The fast pass has no greenhouse and no blow-off.
  The fast radius uses published fits; the layered radius uses the project's
  own equations of state.
- **Order of decisions.** H/He survival is solved on the fast radius. The
  layered pass then changes the radius, so the survival equation no longer
  holds for the planet that is shown.
- **Two answers per planet.** Adopted results are session-only and search reads
  fast facts, so a planet depends on visit order and restarts.

Why the detailed pass is slow:

- The radial integration runs at 1e-10 relative tolerance, and `dry::Controls`
  rejects anything looser. Coupling closes pressure to 0.01 Pa and temperature
  to 1e-9, on a model that is a few percent accurate.
- The whole interior is solved again on each of up to 32 coupling iterations,
  although a few bar of gas barely moves the condensed radius.
- Greenhouse warming scans upward from equilibrium in 0.5% steps, each a
  column partition.

## Design rules

- **Decisions and elaboration are separate.** The synchronous stage owns every
  bulk fact listed in goal 1. The layered stage is a deterministic elaboration:
  layers, phases and profiles inside the decided mass and radius.
- **The fast path evaluates the detailed model.** It reads a table computed
  from the project's own solver, not an independent fit. Agreement is then a
  property of the design, checked by a test, instead of a hope.
- **Agreement is tested.** A census test asserts, for every planet with a
  layered result: radius within 1%, the same surface type, the same escaped
  inventory, surface pressure within 5% and surface temperature within 1 K.
  The exact bounds are set in G1 once measured.
- **Variety is a requirement, not a side effect.** No change may empty a
  region of the population that is physically plausible. See
  [variety targets](#variety-targets).
- Existing rules still hold: deterministic generation, stable identities,
  conserved inventories, labels never drive physics, and alpha status allows
  regenerating every body.

## G1: speed the layered solve and measure

Purpose: find out how fast the detailed model can be before designing around
its cost. No population change.

1. Add a per-stage timing and work breakdown to the coverage report: radial
   integration, coupling iterations, greenhouse scan, column partition, EOS.
2. Allow looser radial tolerance in `dry::Controls` and add a "survey"
   control set (target about 1e-5 relative, pressure closure scaled to the
   load, temperature to 0.01 K). Keep the current set as "reference".
3. Solve the interior once per planet where the gas load is negligible, then
   couple the column on fixed mass and radius with one correction pass.
4. Replace the 0.5% greenhouse scan with a bracketed root find that keeps its
   "coolest stable balance" meaning.
5. Report survey against reference on the 399-system probe: outcome and
   surface labels, radius, pressure, temperature and escaped fraction.

Acceptance: identical outcome and surface labels; radius within 0.1%,
temperature within 0.1 K and pressure within 1% of reference; median and p95
solve time reported. Decision recorded here: whether the speed-up makes the
G3 table optional for visits (it stays needed for search either way).

### G1 result

Same 399 systems and 4,367 planets, 20 threads, same tolerances as before.
Evidence: `data/tmp/g1/{reference,after}.{md,tsv}`, compared with
`data/tmp/g1/compare.py`.

| Measure | Before | After |
| --- | ---: | ---: |
| Total solve CPU time | 1,329 s | 385 s |
| Report wall time | 74.4 s | 21.1 s |
| Rock and water solve, median / p95 | 103 / 701 ms | 29 / 79 ms |
| Envelope solve, median / p95 | 748 / 1,534 ms | 194 / 570 ms |
| Slowest planet | 6.2 s | 2.6 s |
| Layered results | 3,663 | 3,681 |

What changed:

- **Greenhouse search.** Steps of half the excess replace the fixed 0.5% scan,
  and Illinois false position replaces what was in practice bisection.
- **Shooting.** A secant through high-side trials replaces bisection in the
  dry, water and envelope solvers: 70 trials per rock and water planet became 21.
- **Stage profile** in the coverage report, compiled into test builds only.

Agreement with the reference:

- **Rock and water route:** every outcome, surface and escape label matches.
  Largest differences: radius 3e-7 relative, temperature 1e-6 K.
- **Envelope route:** 26 of 1,325 planets change outcome. 21 that failed at
  the floating-point limit of the boundary now solve; 3 that solved now run
  out of work budget; 2 fail for a different reason. Solved radii agree to
  3e-7. The acceptance rule of identical labels is therefore missed by
  0.6% of planets, all at an existing numerical edge.

Findings that change later steps:

- **`f` is not monotone.** The guide said greenhouse warming never falls with
  temperature. It does, once all supply has evaporated. A full-excess step
  skipped the coolest balance on 6 planets, so the step is halved.
- **Looser tolerance is not adopted.** At 1e-6 the rock and water route keeps
  every label and agrees to 2e-7 in radius, but saves only a further third.
  The envelope route loses over half its solutions, because shooting from the
  centre to a 10 mbar boundary amplifies integration error past the 1 Pa
  acceptance band. One tolerance set stays; no survey mode was added.
- **Solving the interior once was not attempted.** Evaporating water changes
  the condensed inventory between coupling iterations, so it is not a pure
  load change.
- **Remaining cost** is radial integration: 57% of the rock and water route
  and 96% of the envelope route.

Decision: a median visit now costs about 35 ms per planet and 2.6 s at worst,
on one thread. That is fast enough for a visited system but not for search
across many systems, and 16% of planets still have no layered result. The G3
table stays required. Two follow-ups are added to G3: condition the envelope's
outer boundary so it does not need 1e-10 integration, and tabulate the EOS
calls that dominate each trial.

### Envelope boundary follow-up, 15 November 2026

The first follow-up is done, ahead of the G3 table. The gas is now integrated
inward from its outer boundary in log pressure and matched to a core integrated
outward ([mechanics](../simulation/planet-composition.md#mechanics-allocations-and-thermal-coupling)).
Same 399 systems, 20 threads, default tolerance. Evidence:
`data/tmp/g3-inward/{baseline,after,fine}.{md,tsv}`, compared with
`data/tmp/g3-inward/compare.py`.

| Measure | Before | After |
| --- | ---: | ---: |
| Solved envelope, median / p95 / max | 190 / 593 / 1,590 ms | 22 / 47 / 102 ms |
| Refused envelope attempt, median / p95 | 43 / 284 ms | 25 / 52 ms |
| Envelope route CPU time | 208 s | 31 s |
| Report wall time | 14.7 s | 5.6 s |
| Envelope-route planets solved | 616 of 1,353 | 638 of 1,353 |

- **Where the time went.** Each solve repeated the whole shoot 4 to 5 times to
  settle reference gravity, about 17 trials each, and the gas took about 14
  steps per H/He table cell because the table is only continuous at its knots.
  Gravity is now settled on the outer part of the shell alone, and steps end on
  the knots: about 3 per cell.
- **Agreement.** All 616 earlier solutions remain, with identical surface
  labels. Radius differs by 1.7e-10 at the median and 8e-7 at most; the new
  solve agrees with itself at a five-times tighter tolerance to 3e-12, so the
  larger differences are the old 0.01 mbar endpoint band. Rock and water rows
  are unchanged.
- **22 more solve**: 12 that ran out of work budget, 2 at the old floating-point
  limit, the rest at domain edges the old shooting path could not reach.
- **Default tolerance is now 1e-8** (was 1e-10), for every route. Against a
  2e-11 run no solution is lost and radii stay within 1.5e-10 (envelope) and
  7e-11 (rock and water). G1 lost over half the envelope solutions at 1e-6.

  | 399 systems, 20 threads | 1e-10 | 1e-8 |
  | --- | --- | --- |
  | Solved envelope, median / p95 | 22 / 48 ms | 9 / 20 ms |
  | Rock and water, median / p95 | 8 / 24 ms | 4 / 14 ms |
  | Refused envelope attempt, median | 25 ms | 11 ms |
  | Total solver CPU | 91 s | 52 s |
  | Report wall time | 5.6 s | 3.5 s |

  - **Cost.** The tests' independent quadrature of stored profiles closes region
    mass and inertia to 8e-8 at worst, not 1e-8, so those bounds are now 1e-7.
    Suspended trace condensate mass moves by 0.2% against the refined run (bound
    now 0.5%); it is a few millionths of the gas.
  - **One planet changes outcome**: `Bulge:52#B/4` solves at 1e-8 and 1e-6 but is
    refused (near-critical suspended range) at 1e-10 and tighter. Its radius
    agrees between 1e-8 and 1e-6 to 3e-9.

Still open from G1: tabulating the EOS calls. Whether visits still need the
envelope table at these costs is for G3 to decide; search does.

## G2: one place decides the bulk facts

1. Move greenhouse temperature, full water exchange and unbound-column
   blow-off into the synchronous stage, on the stage's own mass and radius.
   The layered solve receives the final inventory and adds no escape.
2. Use one water exposure rule in both stages.
3. Solve retention against the same radius the planet will finally have
   (the table in G3; until then, the fast radius with the G2 corrections).
4. Derive descriptions from the decided surface: a body whose surface is a
   one-bar envelope is not labelled rocky.
5. Add the agreement census test from the design rules to `check.sh` at a
   size that stays within its time budget, with the full probe opt-in.

Acceptance: the agreement test passes; no layered result reports blow-off;
the 303 mislabelled planets are gone. **Met**, with radius and
supply-limited pressure left to G3 as planned.

### G2 result

4,367 planets (57 systems per component), layered solve run on every planet
with generation's decision (`data/tmp/g2/`).

| Measure | Before G2 | After G2 |
| --- | ---: | ---: |
| Extra gas lost in the detailed pass | 457 planets | 0 |
| Greenhouse warming above 300 K missing from the fast pass | 330 planets | 0 |
| Surface temperature moved by the detailed pass, rock and water | up to 1,237 K | 0 |
| One-bar temperature moved, envelopes, p95 / max | 5 K / 82 K | 1.3 K / 11 K |
| Surface pressure differing by more than 100x | 338 planets | 0 (largest factor 1.6) |
| Surface kind decided by the fast pass | never (unresolved) | always; 1 planet changes |
| Bulk label on an H/He envelope surface | 303 planets | 0 |
| Radius difference, rock and water, p95 / max | 9.7% / 15.3% | 8.8% / 11.3% |
| Radius difference, envelopes, p95 / max | 22.8% / 70% | 31% / 53% |
| Synchronous generation, per planet | 0.09 ms | 0.20 ms |
| Layered solve, total CPU | 385 s | 274 s |
| Layered solve, median per planet | 36 ms | 12 ms |
| Planets with a layered result | 84.3% | 81.6% |

"Before" is the evidence table above and the G1 result; the two temperature
rows are from a 1,544-planet sample taken just before the change.

What changed:

- **One decision.** `structure::fallback::decide` runs after long-term escape:
  surface state, blow-off, then a `Decision` (thin surface with its
  temperature, envelope, or refused). The layered solve takes it as input,
  attempts only that route and removes nothing. See the
  [composition guide](../simulation/planet-composition.md#synchronous-surface-decision).
- **One exposure rule.** All water and every unprotected secondary exchange
  with the column in both stages. The `1e-5` water fraction now only limits
  long-term escape.
- **Protected secondaries sit in the rock** in the fast stack too, so the
  fast surface is rock, water or frost, as the layered one is.
- **Labels.** H/He that alone holds a one-bar level is a Sub-Neptune however
  little of the mass it is: 495 planets (11%) moved from rocky, water-rich or
  metal-rich. A thick secondary atmosphere keeps its bulk class.
- **Gas giants and envelopes** report the one-bar temperature of the same
  intrinsic-heat profile the layered envelope uses.
- **Column maths 20x cheaper** (series and Gauss quadrature, bracketed root),
  which is what makes the decision affordable synchronously. It also removed
  the greenhouse stage from the layered solve.

Findings:

- **Dense columns were the hidden disagreement.** 174 planets (4%) balance
  their greenhouse on a column denser than the layered mask (median 348 bar
  and 1,160 K: Venus-like and steam worlds). A trace of H/He used to send
  them to the envelope solver, which returned a cold one-bar envelope; with
  no H/He they were refused and shown cold with no greenhouse. They now keep
  the decided hot surface, and the layered solve refuses them. That is the
  2.7 point drop in layered coverage.
- **Greenhouse matters widely.** 1,491 of 3,125 decided surfaces warm by more
  than 1 K, 476 by more than 300 K. 452 planets lose gas to blow-off.
- **Radius is now the only bulk fact the stages disagree on:** up to 11% on
  rock and water worlds, up to 53% on envelopes. Supply-limited pressure
  follows it (up to a factor 1.6), and so does 1 frost case in 4,367.
- **Navigation exclusions grew.** Planets whose drag clearance exceeds their
  radius rose from 13% to 21% (ten radii: 4% to 10%), because warm, light
  columns are now present from the start instead of after adoption. A close-in
  planet of that kind can refuse a ship standoff.
- Retention still solves H/He survival on the fitted radius (step 3). That
  moves to the table in G3.

Not done, moved to G3 with the table: water phase (ocean or ice) in the
synchronous record, and the envelope solver's 1e-5 water exposure at one bar.

Candidate follow-up, not scheduled: a stricter blow-off criterion than the
static sonic-radius guard, so marginal hot columns escape instead of staying
as very extended trace atmospheres.

## G3: the fast path reads the detailed model

1. Add an offline preparation step, in the style of
   `scripts/prepare-hhe-density.py`, that runs the reference solver over a
   grid and writes a checksummed table:
   - condensed bodies: radius and inertia over mass, metal share and water
     share, with a temperature axis only if G1 shows it matters;
   - envelopes: radius over core mass, envelope share, equilibrium
     temperature and age.
2. Replace `structure/fallback/fits.rs` with interpolation in that table.
   Cells the solver refuses are filled from a smooth labelled surrogate and
   flagged, so the result stays total.
3. Retention and search use the table. Their answers match the layered model
   to interpolation error.
4. **Remove the swap** (replaces persistence, decision of 16 November 2026).
   Originally: persist layered results to `data/` so a restart does not
   revert adopted planets. Dropped: a re-solve costs milliseconds and once
   nothing visible changes there is nothing to revert. Instead, in order:
   1. Inventory every field adoption replaces and who reads it (drawing,
      shape, atmosphere, gravity, navigation clearance, inspector).
   2. Tabulate envelope inertia, so flattening is final at generation.
   3. The layered solve receives the atmosphere, it does not solve one
      (decision of 16 November 2026). Generation's pressure, temperature,
      gas mix, frost and sea are its boundary conditions, as the surface
      temperature, escape and surface kind already are since G2. Discarding
      a second, slightly different answer would hide the disagreement; this
       removes it. Detail under "Step 4.3" below.
   4. Superseded, 16 November 2026: the inspector-only attachment is not
      built. See "Layers from the table".
   5. Delete the adoption machinery: now the last task of "Layers from the
      table".
5. Superseded: the refusal label becomes the cell's reason code, see "Layers
   from the table".
6. **Decided, 16 November 2026: the client does not run the layered
   solver.** Layers are read from the table at generation, and the solver
   becomes the offline table builder and the tests' reference. See "Layers
   from the table".

Acceptance: agreement test passes with the table in place; search and the
inspector report the same bulk facts before and after a visit and across a
restart; fallback fit code is removed; no drawn or simulated value changes
after generation and the adoption machinery is gone. **Met for condensed
surfaces up to the swap. Envelopes miss the 1% radius target** (see the
result).

### G3 result, 16 November 2026

Steps 1 to 3 are done. Current behaviour is in the
[composition guide](../simulation/planet-composition.md#structure-table). Same
399 systems and 4,367 planets; evidence in `data/tmp/g3-table/`.

| Measure | After G2 | After G3 |
| --- | ---: | ---: |
| Radius difference, rock and water, p50 / p95 / max | 1.4% / 8.8% / 11.3% | 0.03% / 0.11% / 0.26% |
| Radius difference, envelopes, p50 / p95 / max | 3.5% / 31% / 53% | 0.36% / 2.3% / 11% |
| Envelopes within 1% / 2% | not measured | 79% / 93% |
| Surface pressure, rock and water, largest factor | 1.6 | 1.01 |
| Surface kind changed by the layered solve | 1 | 0 |
| Inertia factor difference, rock and water, max | not measured | 0.8% |
| Planets whose radius changes on a visit | most | 0 of 3,599 |
| Synchronous generation, per planet | 0.20 ms | 0.22 ms |

What changed:

- **One embedded table** (`structure/table.rs`, 2.6 MB then, built in ten minutes by
  `scripts/prepare-structure-table.sh`): condensed bodies, cores under an
  envelope, and envelopes. It is compiled in, not a local resource, so
  generation does not depend on who has the H/He data.
- **The fits are gone from generation.** `fallback/fits.rs`, the Seager
  coefficients and their parameters are removed. The envelope closed form
  survives only in the table build, as the surrogate for refused cells.
- **Retention** solves H/He survival on the tabulated radius, through the same
  fallback.
- **A visit keeps the radius.** The layered profile is stretched onto
  generation's radius at refinement. Decision of 16 November: rescale, do not
  leave the profile short or long of the displayed radius.
- **Cores under envelopes are simplified**, by decision of the same day: no
  core-composition axis. The table holds gas thickness over one reference
  core, and the body's own core radius is added.

Findings:

- **Rock and water needed a temperature axis for water only.** Dry bodies
  already agreed with the fit to 0.4%; water was the whole 11%.
- **Inverse radius is the quantity to tabulate for envelopes.** It is linear
  in temperature and in the logarithm of gas mass. Tabulating the logarithm of
  the radius on the same grid left three times the error.
- **Core composition is not a small effect.** Ignoring it, or scaling by the
  bare core radius, left envelope radii up to 20% out. Adding the core's own
  radius to a tabulated thickness is what reaches 0.36%. The remaining error is
  wet cores above 20 Earth masses and traces of H/He under heavier gas.
- **The layered model inflates hot young giants**, and the fit had hidden it:
  one 200 Earth-mass planet at 1,100 K and 14 Myr is 27 Earth radii (11 by the
  fit). Two population bounds in the tests were raised for this. Farther out
  the solver stops where such gas is unbound. G4 item 1 should remove those
  envelopes instead of leaving them large.
- **Only a third of envelope cells solve**, most of the rest in corners no
  planet occupies. The real gaps are gas giants (melting screen) and anything
  colder than about 100 K. Those planets read the anchored surrogate, and
  nothing checks it. (Since widened: see solver coverage below.)

### Solver coverage, 16 November 2026

The envelope solver now reaches gas giants and cold envelopes, so the table is
solved there instead of filled. Evidence in `data/tmp/g3-coverage/`.

| Measure | Before | After |
| --- | ---: | ---: |
| Census planets with a layered solve | 3,599 (82%) | 3,846 (88%) |
| Refused: cold H/He | 265 | 33 |
| Refused: helium melting screen, core pressure ceiling | 63 | 0 |
| Refused: ion-quantum limit | 0 | 13 |
| Envelope table cells solved | 32.5% | 65.1% |
| Jupiter and Saturn analogues | refused | 11.4 and 9.8 Earth radii (real 11.2, 9.4) |
| Envelope radius difference, p50 / p95 / max | 0.36% / 2.3% / 11% | 0.49% / 3.4% / 6.6% |

What changed:

- **Cold gas** below 100 K is solved from 40 K with a hydrogen virial term,
  where only near-vacuum was accepted.
- **Helium** below its pure melting curve is treated as dissolved in fluid
  hydrogen. The pure curve had refused nearly every cold giant.
- **The ion-quantum limit** applies only to the dense plasma it describes.
- **Pressure ceilings**: the H/He resource now spans 10,000 Mbar and
  1,000,000 K (`NSHHE002`, regenerate with `scripts/prepare-hhe-density.py`),
  and cores under an envelope use the rock and metal fits' full range.
- **Four more gas-share knots** above 0.9: giants were 5 to 7% out between
  the old ones.

The median and 95th percentile rose because the census now counts 247 planets
it could not check before. Still refused: the secondary-gas condensate limits
(253), which are now the largest envelope gap, and gas under 40 K.

Still open in G3:

In this order, towards deleting the swap (step 4):

- **Layers from the table** (replaces steps 4.4, 4.5, 5 and 6), see the
  section of that name below.
- Carried from G1 and G2: EOS tabulation, water phase in the synchronous
  record, and the envelope solver's 1e-5 water exposure at one bar.

### Swap inventory, envelope inertia and cores under load, 16 November 2026

Steps 4.1 and 4.2, and the giant accuracy item. Evidence in
`data/tmp/g3-inertia/`.

| Measure (envelope route, census) | Before | After |
| --- | ---: | ---: |
| Radius difference, p50 / p95 / max | 0.49% / 3.4% / 6.6% | 0.24% / 2.3% / 6.5% |
| Within 1% / 2% | 70% / 85% | 79% / 92% |
| Inertia factor difference, p50 / p95 / max | 6.2% / 14% / 58% | 0.37% / 4.0% / 11% |
| Over 25 Earth masses, radius, p50 / max | 1.8% / 5.8% | 0.9% / 3.4% |
| Under 100 K, radius, p50 / max | 1.3% / 5.8% | 0.9% / 6.5% |
| Table resource | 2.6 MB | 6.3 MB |

What changed:

- **Cores are tabulated under load**, to 1,200 Earth masses, with their
  inertia factor. Envelope cells keep the pressure at the base of the gas and
  the gas's own inertia factor.
- **A body's own core replaces the reference core at that pressure**, moved
  for the core's size. Two fitted exponents; see the composition guide.
- **Envelope inertia is composed** from the tabulated core and gas, so an
  enveloped planet's flattening is the layered solver's at generation.

Tried and rejected: conserving the gas's volume, or its depth in inverse
radius, around the body's own core. Both were several times worse than
adding the core difference.

Still loose: cores of more than a twentieth water under deep gas come out
1.5 to 3% large, since the gas thickness is the reference core's. A water
axis on the envelope grid would fix it at about three times the table.

**What the swap still changes** (step 4.1; `Refinement::project` replaces
mass, radius, inertia factor, the physical record, the result and the
atmosphere):

| Value | Thin route | Envelope route | Read by |
| --- | --- | --- | --- |
| Radius, mass, density, class, material totals | same | same | everything |
| Inertia factor | 0.2% | 0.4% (11% at worst) | flattening: drawing, clearance |
| Reference gravity | same | differs: enclosed mass at one bar | atmosphere column, clearance |
| Condensed radius and layer radii | differs | differs | ground shape, descent, clearance |
| Surface pressure | up to 1% | same | atmosphere, optics |
| Surface temperature | same | about 1 K | atmosphere scale height |
| Gas reservoir split and mole fractions | differs | differs | atmosphere, optics |
| Surface knowledge, layers, models, notes | differs | differs | inspector only |
| Provenance and sequence | always | always | inspector, ground chunk key |

- Nothing shown is a continuous profile: each layer has radii, pressures,
  one temperature and masses. Step 6 would lose nothing the inspector shows.
- The sequence bump rebuilds ground chunks even when nothing visible moved.
- The machinery to delete is about 830 lines of client code and 1,000 of
  tests, plus `refinement.rs`, `rescale` and the replay in the voyage cache.

### Step 4.3, the layered solve receives the atmosphere

Complete, 16 November 2026. Steps 4.4 and 4.5 remain for interactive client
checking with the user. Implementation and approximation boundaries are in the
[surface decision guide](../simulation/planet-composition.md#synchronous-surface-decision).

**Why.** Generation decides the atmosphere with the layered solver's own
rules on the tabulated radius. The layered solve then reruns those rules on
its solved radius, a fraction of a percent different, so pressure, gas split
and gravity come out slightly different, and `prepare_refinement` rebuilds
`environment.atmosphere` from them. Two calculations of one thing cannot
agree exactly. One must decide and the other receive.

**Where the routes split** (`fallback/decide.rs`, `prototype::Decision`).
Thin is tried first. It becomes `Envelope` when the thin column refuses and
any H/He is present:

- H/He, or all gas together, above 1% of the planet's mass
  (`coupled::MAX_GAS_MASS_FRACTION`);
- a column beyond the ideal-gas density mask whose H/He alone holds one bar
  (`light_gas_holds_one_bar`); without that it stays a thin, dense column;
- condensed mass outside 0.0001 to 20 Earth masses.

The optional threshold probe below now demonstrates a discontinuity across the
1% line for some synthetic pre-retention inputs. It is not fixed here.

**Work completed, in order.**

1. **Measured first**, without solver changes. Census now distinguishes raw
   solves from installed records, with gas fractions, condensed radius,
   gravity, scale height and extent per route. Baseline was reported before
   implementation. Evidence: `data/tmp/g3-atmosphere-before.{log,md,tsv}`.
2. **Thin route receives the boundary.** Generated jobs pass their initial
   record to `prototype::resolve_generated`; `coupled::prescribed` integrates
   the host once under its fixed pressure and frost load. No repartition or
   greenhouse iteration runs. Standalone coupled APIs still solve both.
3. **Envelope route receives the gas and thermal gravity.** It integrates the
   fixed gas inventory with generation's thermal `GM_total/R²`, while the
   mechanical shell retains local enclosed-mass self-gravity. Deep phase
   suballocations do not redefine the visible atmospheric reservoir.
   Generation's reference mix is retained: the baseline's largest difference
   came from treating integrated deep condensate as the optical column's mix,
   which is not a better local atmospheric rule.
4. **No atmospheric reconstruction.** Refinement rejects different solved gas,
   pressure, temperature, source or escape, carries the exact environment and decided facts forward,
   and fits detail between the fixed condensed and reference radii. Validation
   requires exact boundary/allocation equality. The census also checks full
   live projection and optical-column equality. All five formerly unsupported
   cloud columns pass a dedicated source-backed regression.
   The adapter now explicitly preserves tabulated inertia too; it had still
   been installing the raw solved value despite the intended invariant.
5. **Ground keys omit sequence**, retaining generation input/model identity
   and the actual shape. The adoption barrier and client lifecycle remain.

**Acceptance met on the census:** 4,367 planets, **3,863 layered results**
(2,960 thin, 903 envelope), **zero installation failures**. Atmosphere records,
gravity, condensed radius and reservoir split are identical on both routes;
the agreement test asserts this. The generation key is `layered_adoption_v5`.

Installed differences below are p50 / p95 / maximum. Gas fractions are absolute
differences in mole fraction; all other rows are relative percentages.

| Quantity | Route | Before | After |
| --- | --- | --- | --- |
| Gas mole fraction | Thin | 1.11e-16 / 1.13e-4 / 1.06e-3 | 0 / 0 / 0 |
| Gas mole fraction | Envelope | 2.13e-8 / 3.88e-5 / 1.46e-3 | 0 / 0 / 0 |
| Condensed radius | Thin | 0 / 0.00000627% / 0.000167% | 0 / 0 / 0 |
| Condensed radius | Envelope | 0.282% / 2.15% / 6.86% | 0 / 0 / 0 |
| Reference gravity | Thin | floating-point rounding (max 6.66e-14%) | 0 / 0 / 0 |
| Reference gravity | Envelope | 0.0000941% / 0.000877% / 0.00534% | 0 / 0 / 0 |
| Atmosphere scale height | Thin | 3.39e-9% / 0.0109% / 0.114% | 0 / 0 / 0 |
| Atmosphere scale height | Envelope | 0.00355% / 0.509% / 1.91% | 0 / 0 / 0 |
| Atmosphere extent | Thin | 0.0000960% / 0.0259% / 0.119% | 0 / 0 / 0 |
| Atmosphere extent | Envelope | 0.00387% / 0.522% / 1.93% | 0 / 0 / 0 |

- Before installation, the envelope mix differed by up to **0.05136**. The
  five unsupported columns were excluded from installed baseline statistics.
  Raw gas fractions and surface pressure/temperature now agree exactly too.
- Raw envelope radius difference is **0.231% / 2.12% / 6.32%**, previously
  **0.244% / 2.29% / 6.51%**. Thin radius remains **0.030% / 0.110% / 0.261%**.
  These are different solved cohorts, not a matched-pair accuracy improvement.
- This baseline has **3,845** solves, not the earlier documented 3,846. It
  contains three `InvalidClosure(Water)` refusals, which remain unchanged.
- **23 gained, 5 lost:** 16 near-critical, five condensate-domain, one region
  mass-resolution and one density-inversion refusal now solve. Four earlier
  solutions now exceed the water-vapour trace bound and one hits density
  inversion. Lost IDs: `Arms:28/2`, `Bulge:0/2`, `NuclearDisc:53#A/7`,
  `Nucleus:12/3` (water trace), `Bulge:37/8` (density inversion), all under
  `composition-calibration:`. They retain the same generated planets.
- **Named additional approximation:** prescribed water vapour up to **0.301%**
  of envelope mass shares the other carrier's specific volume. Larger amounts
  refuse rather than silently moving water back below the gas. The molecular
  mixture still has no water EOS; this is not a phase-equilibrium claim.
- Layered pipeline CPU time per census planet fell from about **8.0 to 3.2 ms**;
  synchronous generation remained about **0.22 ms**. These are census timings,
  not GPU benchmarks. The after run also performs live/optical validation.

After evidence: `data/tmp/g3-atmosphere-after.{log,md,tsv}` and
`data/tmp/generation-agreement-boundaries.jsonl`. The five-column regression
is in `data/tmp/g3-atmosphere-cloud-regression.log`; optional headless comparison
is in `data/tmp/g3-atmosphere-comparison.log`.

Validation: `./scripts/check.sh` passes formatting, workspace tests and strict
Clippy (`data/tmp/g3-atmosphere-check.log`: 441 client, 481 simulation and one
server test passed). Optional source-backed checks and the threshold probe were
run separately as above. GPU/interactive client checks were not run; they belong
to steps 4.4 and 4.5. No commit or table rebuild was made.

**1% threshold diagnostic, not a fix:** 126 synthetic pairs at H/He shares
`0.01 ± 1e-8`, seven masses (0.0001 to 20 Earth masses), three water shares
(0, 0.3, 0.8) and six temperatures (20 to 1,000 K), at 4.57 Gyr. Twenty switch
from thin to envelope. Radius jumps have p50 / p95 / maximum
**0.0000410% / 209% / 396%**. The worst is 0.001 Earth masses, 80% water in
the heavy inventory, 100 K: **385 to 1,907 km**, **airless to 1 bar**. Below the
guard, blow-off strips the gas (and potentially water); above it, routing goes
straight to the envelope before that decision. These inputs bypass long-term
retention, so no population frequency is claimed. Evidence:
`data/tmp/g3-atmosphere-threshold.{log,tsv}`. This remains an open generation
issue alongside the wet-core radius limitation.

**Working notes.**

- Run `./scripts/check.sh` after code changes. Cap CPU use at 16 threads:
  `CARGO_BUILD_JOBS=16 RUST_TEST_THREADS=16`, and `NS_TABLE_THREADS=16` for
  a table build.
- No table rebuild was needed: the standalone reference physics and cell
  values are unchanged; generated elaboration now imposes its own boundary.
- The table build and the envelope tests need the local, git-ignored
  `data/composition-sources/hhe-density.bin` (`NSHHE002`), from
  `scripts/prepare-hhe-density.py`.
- Client behaviour (steps 4.4 and 4.5) is checked with the user, in the
  running game.

### Layers from the table (replaces steps 4.4, 4.5, 5 and 6)

Decision of 16 November 2026. Tasks 1 to 6 complete, 17 November 2026:
generation builds its layers from the table and the swap is deleted, checked
in the running game by the user.

**Why.** After step 4.3 the background solve changes only the layer list,
the model notes and the provenance. Its layers are still a second answer:
solved on the solver's own radius, then fitted to generation's (thin route
0.03% / 0.11% / 0.26%, envelope route 0.23% / 2.1% / 6.3%, p50 / p95 / max).
Reading the layers from the same cells as the radius removes that, shows
them at generation, gives refused planets layers too, and leaves nothing for
the client to solve. So the inspector-only attachment (old step 4.4) is not
built: it would be deleted again by old step 6.

**What changes.**

| | Now | After |
| --- | --- | --- |
| Layers | Background solve, fitted to generation's radii | Built at generation from table values |
| Refused planets (about 12%) | No layers | Layers from filled cells, labelled |
| Client solver, workers, candidate cache | Run per visited system | Removed from the client |
| Solver | Client and offline | Offline only: builds the table, reference for tests |
| Local H/He resource | Needed by the client | Needed by the table build only |
| Refusal reason | Per planet, at run time | Per cell, recorded at build |

**Order of work.**

1. **Inventory the inspector.** List every layer and interior field it shows
   (`client/src/ui/inspector/layered.rs`, `window.rs`) and which of them the
   table must carry. This decides the cell contents.
2. **Extend the cells**, one format bump and one rebuild (about nine minutes,
   `NS_TABLE_THREADS=16`). Expected per condensed and per core cell: the
   metal and rock boundary, the rock and water boundary, central pressure
   and central temperature. Each value costs about 0.6 MB per grid; the table
   goes from 6.3 MB to roughly 9 to 11 MB.
   - Water phase layers appear and vanish between cells, so they are not
     stored. Generation derives them from the tabulated pressure and
     temperature at the water boundaries.
   - Envelope planets take core layers from the core-under-load grid, which
     already has the body's own metal and water axes.
3. **Reason codes.** Replace each cell's `filled` bit with a one-byte reason
   (the build already knows it and only counts it in the report). A lookup
   reports the reasons of the corners it used and the share of approximate
   corners, for example 3 of 16. The build report charts reasons over the
   axes, which shows where the model is weak. This settles old step 5: the
   label is the cell's reason, not a separate refusal state.
4. **Outside the table.** Today every axis clamps to its edge and flags the
   result. In order of preference:
   - Below the mass range: scale from the edge cell of the same metal share,
     water share and temperature at constant density, radius as mass^(1/3).
     Composition is kept, so an ice body stays about 1.5 times the radius of
     a rock body of equal mass. Label it. Not modelled: porosity and
     irregular shape, which matter below roughly 200 to 400 km radius.
   - Elsewhere, widen the axis where the solver works (log-spaced knots are
     cheap), guided by the reason chart.
   - Above a few Jupiter masses the solver is the wrong model: brown dwarfs
     and stars come from published tracks in their own grid. Not planned
     here.
   - Clamp and flag only where none of the above applies.
5. **Generation builds the layer list** from the table and labels it. The
   agreement census compares it with the solver: boundary radii, central
   pressure and temperature, per route.
6. **Delete**, in one change, checked with the user in the running game:
   the swap (`Refinement::project`, the barrier, deferral rules and replay
   in `planet_loading.rs`, `planet_loading/adoption.rs`, `craft/travel.rs`,
   `craft/voyage/atlas.rs`), the client's background solve and its slot in
   the shared CPU budget, `layered::rescale` and `receive_boundary`, and
   `validate_refinement`. The solver stays in the simulation crate for the
   table build and the tests.

**Tasks 1 to 4, result, 17 November 2026.**

- **Inventory.** The inspector shows, per layer: kind and material, mass,
  thickness, pressure from top to base, temperature, and model text. Mass
  and kind come from generation's inventory, temperature from the decided
  surface (water is one temperature; rock and metal show none), model text
  is fixed per kind. Only boundary radii and pressures need the table.
- **Generation already builds a layer list**, from a simple split. Against
  the solver on the census (3,863 planets, p50 / p95 / max):

  | Quantity | Thin route | Envelope route |
  | --- | --- | --- |
  | Core radius | 0.85% / 2.4% / 4.4% | 2.9% / 5.9% / 22% |
  | Rock top radius | 0.36% / 1.5% / 2.8% | 0.42% / 4.0% / 14% |
  | Central pressure | 5.1% / 13% / 26% | 17% / 28% / 46% |
  | Water thickness | 4.2% / 31% / 46% | 22% / 56% / 92% |
  | Water phases | none | none |

  Task 5 replaces these numbers, it does not add a record. Evidence:
  `data/tmp/g3-layers-inventory.txt`; the census now writes both layer
  lists to `generation-agreement-boundaries.jsonl`.
- **Cells** (`NSSTR003`, `layered_structure_table_v4`, 10,297,650 bytes,
  was 6,300,111). Condensed and core cells gain five values in 12 bytes:
  volume inside the top of the metal and of the rock, logarithm of the
  central pressure, and the pressure at each top as a share of it. The
  envelope grid gains nothing: gas splits at one bar, which generation
  knows. No central temperature: the solver has none to show.
- **Table accuracy**, cells all solved (p50 / p95 / p99 / max):

  | Boundary | Condensed | Core under an envelope |
  | --- | --- | --- |
  | Top of the metal, over R | 0.11% / 0.27% / 0.38% / 0.74% | 0.09% / 0.30% / 0.97% / 3.9% |
  | Top of the rock, over R | 0.04% / 0.19% / 0.32% / 0.44% | 0.07% / 0.33% / 0.54% / 1.8% |
  | Central pressure | 0.27% / 4.3% / 17% / 35% | 0.33% / 3.2% / 9.5% / 23% |
  | Pressure, top of the metal | 0.20% / 2.2% / 5.1% / 16% | 0.43% / 2.6% / 4.5% / 24% |
  | Pressure, top of the rock | 0.17% / 2.0% / 6.8% / 20% | 0.58% / 2.9% / 4.9% / 7.0% |

  These are on a uniform sample, not the census: generation does not read
  them yet, so the census comparison belongs to task 5.
- **Two things tried and changed.** Pressures stored as shares of the total
  central pressure broke where the surface load jumps between knots (rock
  top p95 21%, and 16,000% on loaded cores): they are now stored above the
  load. Linear interpolation left a central-pressure p95 of 11% where a
  layer almost vanishes: the lookup now bends that interval as the share to
  the two thirds. What is left is bodies of over nine tenths water around a
  small dense centre.
- **Reason codes.** One byte a cell on all three grids, in place of the
  filled bit (which cost 0.5 MB, not nothing as first estimated). Lookups
  return `Quality`: knots read, knots filled, reasons, outside. The build
  report tabulates reasons against the axes (`data/tmp/structure-table.md`).
  Largest: envelopes outside the thermal model 17.1%, cores out of
  integration budget 16.7% (loads of 1,000 bar and up on small cores),
  cold dense gas 5.4%, non-convergence 5.5% and 4.0%.
- **Outside the table.** Radius below the mass range already scaled as mass
  to the one third. Layers now keep their volume shares there and pressures
  scale as mass to the two thirds, tested from 10⁻⁴ down to 10⁻⁷ Earth
  masses. No axis was widened.
- **Unchanged:** the census is identical to step 4.3's, since radius and
  inertia cells are the same solves. Generation key: `structure_table_v4`.
- **Dropped or deferred to task 5:** the third gas layer on 74 of 903 gas
  planets is a model handoff at 100 to 300 bar, not a boundary, and is
  dropped. The suspended cloud split (136 layers) depends on the trace gas
  mix, not a table axis: compute it at one bar in generation, or drop it.
- Evidence: `data/tmp/g3-layers-{build,accuracy,check,census}.log`,
  `data/tmp/structure-table.md` (and `-v3`, `-first-try` for comparison).
  `./scripts/check.sh` passes (441 client, 481 simulation tests).

**Task 5, result, 17 November 2026.** Generation's layer list is now built
from the table and the solver's water models. Census: 4,367 planets, 3,863
solved; evidence `data/tmp/g3-task5-{agreement.md,census.log,check.log,boundaries.jsonl}`,
before in `g3-layers-boundaries-before.jsonl`.

| Against the solver (p50 / p95 / max) | Thin, before | Thin, now | Envelope, before | Envelope, now |
| --- | --- | --- | --- | --- |
| Top of the metal, over R | 0.85% / 2.4% / 4.4% (radius) | 0.07% / 0.16% / 0.29% | 2.9% / 5.9% / 22% (radius) | 0.09% / 0.18% / 3.3% |
| Top of the rock, over R | 0.36% / 1.5% / 2.8% | 0.03% / 0.18% / 0.39% | 0.42% / 4.0% / 14% | 0.05% / 0.27% / 4.9% |
| Central pressure | 5.1% / 13% / 26% | 0.24% / 1.1% / 1.2% | 17% / 28% / 46% | 0.25% / 1.2% / 30% |
| Water thickness | 4.2% / 31% / 46% | 0.08% / 0.28% / 0.65% | 22% / 56% / 92% | 0.73% / 6.2% / 23% |
| Surface text equal | no phases | 2,960 of 2,960 | | 903 of 903 |
| Layer kinds equal | | 2,957 of 2,960 | | 730 of 903 |

- **Water phases** come from one inward walk of the solver's own water models
  on the decided isotherm (`fallback/phases.rs`, `water::Isotherm`). Ice and
  ocean thickness within 0.27% and 0.22% at p95. Three planets show a thin
  `deep_ice` sliver the solver does not have.
- **Gas splits at one bar**: the atmosphere record's column above, the
  envelope below. The third solver gas region (a model handoff) is not
  reproduced, as decided.
- **Base of thin gas.** The table knows H/He alone; below 1% gas the base
  pressure blends to the gas's own shell weight (secondaries included). Gas
  base pressure p95 went from 24% to 13%.
- **Clouds** computed at generation, as decided: the local saturation split
  averaged over each gas layer. 6 of 6 solver cloud planets, condensate mass
  within 2%.
- **Labels.** 260 planets stand on filled or out-of-range knots and say so in
  one `Structure table:` line with the reasons; refused planets get layers.
- **Still different:** 173 enveloped planets keep a separate condensed
  `volatiles` layer where the solver mixes those secondaries into rock and
  water; rock-top pressure there is up to 79% out. Envelope worst cases are
  the reference-core simplification already listed below.
- Generation key `surface_decision_v2`. Synchronous cost unchanged at 0.22 ms
  per planet. `./scripts/check.sh` passes (441 client, 484 simulation tests).

**Task 6, result, 17 November 2026.** The swap is deleted in one change:
about 3,400 lines removed (2,350 client, 1,130 simulation and shared).

- **Client:** `planet_loading.rs` and `adoption.rs` (queue, workers,
  candidate cache, camera/craft/route barrier, replay), the session
  refinement registry in the craft charts, the inspector's "Background
  refinement" section, the devtools planet tab, `set_layered_planets` and
  `ns planets`. The planet slot is gone from the shared CPU budget.
- **Simulation:** `Refinement`, `prepare_refinement`, `validate_refinement`,
  `layered::rescale` and `receive_boundary`, the voyage cache's
  `refine_planets`, `Mode::PrepareRefinement` and `PlanetJob`. The prescribed
  boundary solve (`resolve_generated`) is now test-only: the census hands it
  generation's boundary and checks it comes back unchanged.
- **Shared:** `RefinementStatus`, `PlanetResult::refinement` and
  `PhysicalRevision::sequence`. Generation key now
  `generation_physics_v4:structure_table_v4:surface_decision_v2`.
- **Inspector:** generation's record shows the surface, layers, greenhouse
  depth, blow-off and models directly under Composition and Model details.
- **Census:** unchanged figures (4,367 planets, 3,863 solved), all 3,863
  keep generation's boundary, 0.22 ms per planet. `./scripts/check.sh`
  passes (421 client, 479 simulation tests; the drops are deleted swap
  tests). Evidence `data/tmp/g3-task6-{check,census}.log`, `g3-task6-agreement.md`.

**Acceptance.** A visited planet's inspector shows its layers immediately and
they never change. No planet record is written after generation. The census
reports table layers against the solver per route, with the figures recorded
here. Every planet carries either solved-cell layers or a reason. The client
starts no layered solve. `./scripts/check.sh` passes.

**Costs accepted.** A planet between solved and filled cells gets a blended
answer and a partial label, not a clean yes or no. Per-planet solver
diagnostics are gone from the client. No continuous profile is lost, since
none exists today.

**Still open beside this:** the radius jump across the 1% H/He route line
(above), and wet cores under deep gas 1.5 to 3% large.

## G4: formation priors and variety

Each item is a separate change with a before and after census. The table
from G3 depends only on structure physics, so none of these needs it rebuilt.

1. **Gas loss.** Replace the smooth survival curve, which never reaches zero,
   with energy-limited loss integrated over the host's activity history, and
   complete stripping below a boil-off floor. Expected: bare inner rocky
   worlds, a radius valley, and surviving envelopes farther out.
2. **Gas accretion.** Replace the 5.5-decade log-uniform ratio with a critical
   core mass that falls with distance. Below it: envelopes of a fraction of a
   percent to tens of percent, scaling with core mass and disc lifetime.
   Above it: runaway to a giant, limited by the disc.
3. **Disc budget.** Give each host a solid and gas budget scaling with host
   mass and a new metallicity input by galactic component and age, with wide
   scatter. Planet masses are drawn from the budget, which correlates
   neighbours and removes the reversed host-mass trend (median 0.146 Earth
   masses under 0.5 solar masses against 0.082 for Sun-like hosts).
4. **Planet count and architecture.** Replace the uniform 7 to 14 with a count
   that follows the budget and spacing. Draw an architecture per system
   (for example compact chain, mixed with outer giants, giant-dominated,
   sparse and wide, debris-poor remnant) as a continuous prior, not a class
   template. Remove the mass-floor pile-up from the compact retry.
5. **Refractory mix.** Centre the metal share on a per-system value from host
   abundance, with rare stripped-mantle and iron-poor outliers kept.
6. **Volatile mix by distance.** Use ice lines for CO2, NH3, CH4, CO and N2,
   with the volatile share rising outward.
7. **Dynamics.** Tie eccentricity to multiplicity and neighbouring giants;
   make close-in giants rare and migration-labelled; let giants clear gaps.
8. **Spin.** Make tidal locking depend on age and planet properties.

### Item 1 result, gas loss, 2 December 2026

Implemented as described in [H/He loss](../simulation/planetary-systems.md#hhe-loss):
a boil-off floor (hydrogen binding of 20 kT, complete for a bare body under
it, partial for a puffy envelope), then energy-limited XUV loss stepped over
24 log-spaced intervals from disc dispersal to the system's age. The Jeans-like
survival curve and its bisection are gone. Generation key now
`generation_physics_v5:structure_table_v4:surface_decision_v2`.

Census before and after (`deterministic_population_census`, 1,792 systems,
19,440 planets, `data/tmp/g4-1-{before,after}-census.log`). "Formed with an
envelope" means source H/He of at least 0.1% of mass.

| Flux, Earth = 1 | Formed with an envelope | Bare, before | Bare, after | Kept over half, before | Kept over half, after |
| --- | --- | --- | --- | --- | --- |
| Under 1 | 2,566 | 0% | 1.6% | 67% | 96% |
| 1 to 10 | 886 | 0% | 25% | 25% | 60% |
| 10 to 100 | 597 | 0% | 54% | 11% | 28% |
| 100 to 1,000 | 151 | 0% | 82% | 2.6% | 7.3% |
| Over 1,000 | 1 | 0% | 100% | 0% | 0% |

- **Bare inner worlds: yes.** Planets holding any H/He at all fell from
  10,273 to 5,015. Before, no envelope ever reached zero.
- **Surviving envelopes farther out: yes.** Cold envelopes are now almost
  untouched, where the old curve halved a third of them.
- **Radius valley: not yet.** Close-in radii fall steadily from 1 to 4 Earth
  radii with no second peak. The loss model can carve a valley only out of a
  population that has a sub-Neptune peak to begin with, and the log-uniform
  gas ratio does not make one. That is item 2.
- **Classes:** sub-Neptunes 4,331 to 3,253, rocky 7,257 to 7,837, metal-rich
  3,319 to 3,606, envelope worlds 520 to 643, gas giants 491 to 647,
  water-rich 3,522 to 3,454. Giants and envelope worlds rose because the old
  curve also thinned well-bound envelopes.
- **Side effects:** more hot giants survive (item 7 makes them rare), and
  hot gas-rich Neptunes can be very puffy (lowest density 18 kg/m³, largest
  radius 27.6 Earth radii in a 17 Myr system). Suspended clouds in thin H/He
  columns are now rare, since most of those columns are gone.
- **Cost:** unchanged (census 4.8 s against 4.9 s).
- Three test fixtures that named planets whose envelopes changed now name
  others. `./scripts/check.sh` passes (421 client, 484 simulation tests).

### Item 2 result, gas accretion, 2 December 2026

Implemented as described in
[formation priors](../simulation/planetary-systems.md#formation-priors-and-retained-structure):
a cooling-limited gas ratio rising with core mass, disc lifetime and distance,
running away to a disc-limited giant at a ratio of 0.5. The 5.5-decade
log-uniform ratio is gone. One disc lifetime is drawn per host.

Census after item 1 and after item 2 (19,440 and 19,443 planets,
`data/tmp/g4-1-after-census.log`, `g4-2-after-census.log`). Orbits shift a
little because spacing uses formation mass.

| Class | After item 1 | After item 2 |
| --- | --- | --- |
| Rocky | 7,837 | 7,289 |
| Metal-rich | 3,606 | 3,434 |
| Water-rich | 3,454 | 3,169 |
| Sub-Neptune | 3,253 | 3,845 |
| Envelope world | 643 | 1,328 |
| Gas giant | 647 | 378 |

Planets per radius bin, in Earth radii, at 1 to 10 Earth fluxes:

| Radius | 1 to 1.25 | 1.25 to 1.5 | 1.5 to 1.75 | 1.75 to 2 | 2 to 2.5 | 2.5 to 3 | 3 to 4 | 4 to 6 | Over 6 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| After item 1 | 212 | 149 | 118 | 116 | 103 | 59 | 82 | 44 | 161 |
| After item 2 | 155 | 94 | 86 | 99 | 188 | 137 | 200 | 109 | 11 |

- **Sub-Neptune peak: yes.** Planets of 2 to 4 Earth radii in that band rose
  from 244 to 525, with a dip at 1.25 to 1.75 between them and the bare
  super-Earths.
- **Radius valley: shallow.** Per unit of log radius the dip is about a
  quarter below the super-Earth side and a third below the sub-Neptune peak.
  At 10 to 100 Earth fluxes it is weaker still (52 and 46 planets at 1.5 to 2
  against 72 and 72 at 2 to 3). Core masses are still log-uniform, so there is
  no pile of similar cores to split cleanly. Item 3 changes core masses.
- **Giants:** fewer and better placed. Planets over 6 Earth radii above 10
  Earth fluxes fell from 82 to 4, because the critical mass is high close in.
  The heaviest is 1,377 Earth masses.
- **Neptunes:** envelope worlds doubled, median 9.9 Earth masses.
- **Lost variety:** suspended clouds in thin H/He columns, already rare after
  item 1, are down to 7 planets in the census. Thin H/He over rock now mostly
  either never forms or is stripped.
- **Cost:** unchanged (census 4.8 s).
- Test fixtures that named changed planets name others, and the voyage test
  that climbs round a planet now reads that planet's own clearance.
  `./scripts/check.sh` passes (421 client, 486 simulation tests).

### Items 3 and 4 result, disc budget and planet count, 2 December 2026

Done together, since with a budget "how many" and "how massive" are one
question. Implemented as described in
[the disc](../simulation/planetary-systems.md#the-disc): each host draws a
metallicity from its galactic component and age, a budget of solids scaling
with host mass and metallicity, a typical core mass, an orbit spacing and an
extent. Planets are placed until one of them runs out. The uniform 7 to 14
count, `MIN_PLANETS`, the independent log-uniform core mass, the mass floor
and the compact retry are gone. Architecture is the three continuous draws
(budget, core share, spacing), not a class template.

Census after item 2 and after items 3 and 4 (1,792 systems,
`data/tmp/g4-3-{before,after}-census.log`):

| Measure | After item 2 | After items 3 and 4 |
| --- | --- | --- |
| Planets | 19,443 | 11,459 |
| Planets per host with any | 7 to 14, uniform | 1 to 14, median 6 |
| Planets at the mass floor | 1,100 | 0 |
| Median planet mass, hosts under 0.5 solar masses | 0.148 | 0.41 |
| Median planet mass, hosts of 0.5 to 1.5 | 0.081 | 1.76 |
| Hosts with a gas giant, under 0.5 solar masses | not measured | 3.1% |
| Hosts with a gas giant, 0.5 to 1.5 | not measured | 19% |
| Hosts with a gas giant, over 1.5 (22 hosts) | not measured | 73% |

- **Host-mass trend: fixed.** Heavier stars now have heavier planets.
- **Metallicity shows.** The halo has no gas giants or envelope worlds and
  only 23 sub-Neptunes in 1,276 planets; the thick disc has 5 giants; the
  arms and nucleus have the most.
- **Counts:** hosts with 1 or 2 planets 7%, 3 to 8 planets 73%, 9 or more
  20%. 68 of 1,860 hosts stop at the cap of 14, a small pile-up.
- **Classes:** rocky 4,289, sub-Neptune 3,061, metal-rich 2,153, water-rich
  1,124, envelope world 578, gas giant 254.
- **Radius valley: not resolved, and weaker than after item 2.** Close-in
  radii now fall steadily from 1 Earth radius to a plateau at 2 to 4, with
  no dip between (at 1 to 10 Earth fluxes: 196, 98, 91, 76 planets per bin
  from 1 to 2 Earth radii, then 120, 78, 93 from 2 to 4). Typical core masses
  span two decades between discs, which smears the valley across the whole
  population. A narrower core-mass prior, or a look at one disc family at a
  time, is the next thing to try.
- **Too many giants round heavy stars.** The 73% rests on 22 hosts, but the
  budget probably still grows too fast with host mass above the Sun's.
- **Lost variety:** fewer cold outer small bodies, since discs now end. Cold
  planets (under one Earth flux) fell from 63% to 53% of all planets, and
  water-rich worlds from 16% to 10%.
- **Cost:** generation is faster, as there are fewer planets (census 3.1 s
  against 4.8 s).
- **Tests:** many named a generated planet or system that no longer exists
  as it was, and now name another or choose by property. Three were changed
  in substance: the arrival-velocity test allows one step of the star's
  gravity; one route test starts from the keep-clear distance and runs
  longer; the tidal-locking share may reach two thirds.
  `./scripts/check.sh` passes (421 client, 487 simulation tests).

### Radius valley tuning, 2 December 2026

Why items 1 to 4 showed no valley, from a per-planet dump of the census:

- **Stripping works.** Planets that lose their envelope land at 1.0 to 1.45
  Earth radii.
- **Thin envelopes at birth.** Cores of 1 to 4 Earth masses formed with 0.1%
  to 2% gas, which is 1.5 to 2.1 Earth radii, and at 3 to 40 Earth fluxes
  nothing removes it: 221 planets in the gap.
- **The gap moves with flux,** from about 1.3 Earth radii at low flux to
  about 1.8 at high, so one histogram over all planets blurs it.
- **Uniform systems.** Planets in one system differed by 0.26 dex in heavy
  mass and systems from each other by 0.83 dex, so a system was all small or
  all large (also seen in the game), and at high flux few cores were heavy
  enough to keep gas.

Changes: the gas ratio rises as mass to the 0.6 below 5 Earth masses (1.7
above, as before) and is cut as the fourth power below 1.5 Earth masses
(was squared below 2); core share 0.05 to 0.25 (was 0.03 to 0.4); solids
scatter 0.3 dex (was 0.4); a planet within a factor of 4 of its disc's
typical core (was 2.5).

Census before and after (`data/tmp/g4-3-after-census.log`,
`g4-4b-after-census.log`; planets per bin of near-equal log radius, edges
1.0, 1.2, 1.45, 1.75, 2.1, 2.5, 3.0 Earth radii):

| Flux band (Earth fluxes) | Before | After |
| --- | --- | --- |
| 1 to 10 | steady fall, no dip | 120, 86, 111, 157, 124, 116 |
| 10 to 100 | steady fall, no dip | 197, 95, 56, 55, 73, 66 |
| 100 to 1,000 | steady fall | 63, 48, 25, 5, 7, 5 |

- **Valley:** a dip at 1.2 to 1.45 Earth radii at low flux and a shallow one
  at 1.45 to 2.1 at middle flux. At high flux there is a cliff and almost no
  sub-Neptunes: too few cores of 5 Earth masses or more that close in.
  Shallower than observed, and not yet a clear second peak.
- **Systems:** spread within a host 0.33 dex, between hosts 0.77 dex (the
  rest is metallicity and host mass). Sun-like hosts where half or more of
  the planets are giants: 31 to 25.
- **Counts:** 10,708 planets (was 11,459); hosts at the cap of 14: 68 to 12.
- **Giants:** hosts with one 3.0% / 22% / 73% by host-mass band (was 3.1% /
  19% / 73%). The excess round heavy stars is untouched.
- **Classes:** rocky 3,879, sub-Neptune 3,112, metal-rich 1,998, water-rich
  739, envelope world 727, gas giant 253.
- **Still open:** halo systems average 0.03 Earth masses per planet, since
  solids scale directly with metallicity; red dwarfs 0.6 to 1.0.
- **Tests:** fixtures that named a planet now choose by property (ice
  surface, suspended clouds, deep envelope). Changed in substance: the size
  bound is 130,000 km (a Neptune at the boil-off floor round a luminous
  star); the thin layer-list tolerance is one planet when fewer than 100 are
  compared; the cross-system route test starts four times farther from its
  planet and runs 60 s, because a route starting near a deep column and
  pointing across it stalled in the align stage. That stall is a route
  weakness, fixed in the two-disc change below.
  `./scripts/check.sh` passes (421 client, 487 simulation tests).

### Two discs: variety within a system, 2 December 2026

Why: in the game, small stars showed only tiny planets and large stars
several Jupiters, with little difference inside a system. A per-planet dump
of the census (`planet_dump`, an ignored test) confirmed it:

- **Systems were one size.** Planet masses in a host spread by 0.34 dex
  (median), against differences of two decades between hosts.
- **No Solar System analogues.** Of 430 Sun-like hosts, none had only
  sub-2-Earth-mass planets inside the snow line plus a giant beyond. One
  typical core served the whole disc, and the snow line raised it by at
  most three.
- **Heavy hosts were giant factories.** 59% of hosts over 1.5 solar masses
  had two or more giants, 32% three or more.

Changes (described in [the disc](../simulation/planetary-systems.md#the-disc)):

- Each disc has an inner and an outer budget. The inner share is uniform
  0.02 to 0.7, standing for when an outer core dammed the solids drifting
  in. Each side draws its own typical core.
- The inner budget follows host mass to the 0.3 and metallicity to the half;
  the outer one linearly, as before.
- Beyond the snow line, typical cores grow as distance to the 3/4 before the
  disc thins.
- When the inner budget runs out, placement jumps to just beyond the snow
  line rather than stopping.
- Disc lifetime is divided by host mass above one solar mass.

Census before and after (`data/tmp/g4-review-census.log`,
`g4-4c-after-census.log`; dumps `g4-review-planets.tsv`, `g4-4c4-planets.tsv`).
Inner planets are those over a twelfth of Earth's flux; a super-Earth system
has an inner planet of at least 2 Earth masses.

| Hosts of 0.5 to 1.5 solar masses | Before | After |
| --- | --- | --- |
| Terrestrial inside, giant outside | 0% | 4% |
| Terrestrial only | 18% | 30% |
| Super-Earths and a giant | 16% | 12% |
| Super-Earths only | 34% | 22% |
| No inner planets (cleared or evolved hosts) | 32% | 32% |
| Mass spread within a host, p10 / p50 / p90 (dex) | 0.18 / 0.35 / 0.74 | 0.22 / 0.40 / 0.83 |

- **Within a system:** spread up in every host band; under 0.5 solar masses
  0.34 to 0.39 dex (p90 0.50 to 0.61). Inner planets still resemble each
  other, which is what Kepler sees ("peas in a pod"); the difference now
  comes across the snow line.
- **Red dwarfs:** super-Earth systems 34% to 30%, systems where every planet
  is under 0.1 Earth masses 11% to 7%. Median planet mass 0.43 to 0.33 Earth
  masses, as more small outer bodies form.
- **Giants:** hosts with one 3.1% / 22% / 73% to 3.5% / 20% / 36% by host
  band; heavy hosts with two or more 59% to 23%.
- **Radius valley:** kept. At 1 to 10 Earth fluxes, 105, 92, 122 planets in
  the bins from 1.2 to 2.1 Earth radii, then 136, 118, 127 to 3.6 (was 86,
  111, 157 at the dip).
- **Counts:** 10,708 to 14,627 planets, median 7 per host. Hosts at the cap
  of 14: 12 to 118 (6%), a pile-up to watch.
- **Lost variety:** single stars with 1 or 2 planets, since a spent inner
  disc no longer ends a system. Item 7's giant clearing is the physical
  source of sparse systems; until then the count test asks for 3 or fewer.
- **Classes:** rocky 4,903, sub-Neptune 4,269, metal-rich 2,424, water-rich
  1,951, envelope world 871, gas giant 209.
- **Route fix:** the route pilot braked for the sphere it was rounding
  against its keep-clear radius, which its lagging nose grazes, so a ship
  could crawl round a planet at a few km/s indefinitely. It now brakes for
  that sphere against its hard exclusion. The two route tests are back to
  their original start altitude and timing.
- **Tests:** fixtures that named planets choose by property (thick air on
  ground, a pair host with planets); the disc test checks inner and outer
  budgets separately; one corruption check now sets an impossible
  equilibrium temperature rather than adding 50 K.
  `./scripts/check.sh` passes (421 client, 487 simulation tests).

### Item 5 result, refractory mix, 2 December 2026

Implemented as described in
[formation priors](../simulation/planetary-systems.md#formation-priors-and-retained-structure):
each disc draws a core mass fraction of 0.31 ± 0.04 (0.06 lower in the
alpha-enhanced thick disc and halo), and its planets sit within ± 0.03 of
it, except Mercury-like stripped mantles (2%, up to 10% close in) and
Moon-like iron-poor bodies (2%). The uniform 15% to 70% metal share is gone.

Census after the two-disc change and after item 5
(`data/tmp/g4-4c-after-census.log`, `g4-5a-census.log`):

| Measure | Before | After |
| --- | --- | --- |
| Metal-rich planets (metal at least half the mass) | 2,424 (17%) | 391 (2.8%) |
| Rocky planets | 4,903 | 6,726 |
| Median metal share, rocky planets | not measured | 0.27 |
| Median density, metal-rich planets (kg/m³) | not measured | 7,060 |

- **Outliers kept:** metal-rich bodies are now Mercury analogues (metal
  0.5 to 0.8, median 0.65); iron-poor rocky bodies reach 2% metal.
- **Radius valley** slightly clearer, as dry cores now share one density:
  at 1 to 10 Earth fluxes 147, 85, 94 planets in the bins from 1.2 to 2.1
  Earth radii, then 154, 130, 115.
- **Sampling noise:** the extra draws per planet re-roll every system. With
  430 Sun-like hosts, shares of a few percent move by about two points
  (hosts with a giant 20% to 14%, terrestrial-and-giant systems 4% to 1%)
  without any change to giant formation.
- Not done: no link from the host's metallicity itself to the metal share,
  only from its alpha enhancement; no "Super-Venus" carbon-rich chemistry.
  `./scripts/check.sh` passes (421 client, 488 simulation tests).

### Item 6 result, volatile mix by distance, 2 December 2026

Implemented as described in
[formation priors](../simulation/planetary-systems.md#formation-priors-and-retained-structure):
ice lines at 3, 10 and 15 snow-line distances for CO₂, CH₄ and N₂ raise the
secondary share outward (median about elevenfold) and shift the mix from
rock-outgassed CO₂ and N₂ to CO₂ ice, then CH₄, then N₂. Argon keeps about
1%. NH₃ and CO are not added as materials: CO freezes with N₂, ammonia is
left out.

Variety shares from the planet dump, after item 5 and after item 6
(`data/tmp/g4-5-planets.tsv`, `g4-6c-planets.tsv`; 14,180 planets):

| Outcome | After item 5 | After item 6 |
| --- | --- | --- |
| Thick CO₂ or N₂ air, over 10 bar | 257 | 270 |
| Thin CO₂ or N₂ air on rock, under 0.1 bar | 191 | 192 |
| CO₂-dominated air | 662 | 693 |
| Frost surface | 2,681 | 2,690 |
| Ice surface | 1,662 | 1,619 |
| Ocean surface | 419 | 451 |
| CH₄-dominated air | 0 | 2 |

- **Small visible change.** The 0.3% trace bound limits how much more
  volatile an outer body can hold, and cold air is set by each gas's
  vapour-pressure cap, where N₂ wins at Pluto's temperatures. The change is
  mostly in what the frost is made of.
- **Methane worlds stay rare** because methane physics is parked: methane
  is an ordinary gas and frost here, with no liquids. A Titan needs that
  branch.
- **Lowering the rock range** to 1e-3 (tried first) cut thick CO₂/N₂ air
  from 257 to 100 planets, so the rock range stays 1e-7 to 0.003.
- **Noted, not changed:** 25% of planets have air of at least 0.1 bar led
  by water vapour, mostly water-rich bodies. Worth a look against the steam
  and frost rules.
  `./scripts/check.sh` passes (421 client, 489 simulation tests).

### Item 7 result, dynamics, 2 December 2026

Implemented as described in
[dynamics after the disc](../simulation/planetary-systems.md#dynamics-after-the-disc):
giant migration (10%), giant scattering (70% with two giants, 60% for a
lone one), a dynamically hot phase for 30% of giant-free systems, then a
clearing pass. Gap clearing is that pass: a giant's widened orbit removes
the lighter neighbour.

Measured on a larger dump (1,024 systems per component,
`data/tmp/g4-7d-big.tsv`; 1,067 single Sun-like hosts):

| Measure | After item 6 | After item 7 | Observed |
| --- | --- | --- | --- |
| Hot giants (under 10 days), single Sun-like hosts | 0.4% | 0.5% | about 0.5 to 1% |
| Warm giants (10 to 200 days) | 0.4% | 0.8% | about 1% |
| Giants beyond 10 days with e over 0.3 | almost none (e capped near 0.1 by placement) | 34% | about a third |
| Mean e, hosts with 1 / 2 / 3 / 5 / 8+ planets | not measured | 0.37 / 0.27 / 0.20 / 0.13 / 0.05 | falls with count |
| Hosts with 1 or 2 planets, Sun-like / red dwarf | about 1% / 0.6% | 3.8% / 2.3% | |

- **Counts:** 14,180 to 12,351 planets in the census; hosts at the cap of 14
  down to 3 to 5%.
- **Classes:** rocky 5,769, sub-Neptune 3,699, water-rich 1,649, envelope
  world 737, metal-rich 347, gas giant 150.
- **Radius valley** kept: 131, 80, 82 then 142, 117, 102 at 1 to 10 Earth
  fluxes.
- **Not done:** lost planets are removed, not merged; migration is not
  shown in the inspector (only `formation_distance_au` records it); no
  Kozai cycles from companions.
- Provisional results are recomputed for any planet moved or renumbered.
  The count test asks for single stars with 1 or 2 planets again.
  `./scripts/check.sh` passes (421 client, 490 simulation tests).

### Steam atmospheres dry out, 2 December 2026

After item 7, 24% of all planets had air of 0.1 bar or more led by water
vapour: hot rocky planets (median Teq 450 K, median age 9 Gyr, mostly
around red dwarfs). Only 1e-5 of a planet's water could escape, so a runaway
greenhouse kept its steam for ever. Venus shows the opposite: the steam is
split by XUV and the hydrogen escapes.

A bare planet whose own surface decision leaves no ocean, ice or frost now
loses water to energy-limited hydrogen escape over its whole XUV history
(nine kilograms of water per kilogram of hydrogen; the oxygen is assumed to
oxidise the crust). An H/He envelope shields the water until it has gone.
The physics revision key is now `generation_physics_v6`.

| Measure (census, 12,351 planets) | Before | After |
| --- | --- | --- |
| Thick air (0.1 bar or more) led by H2O | 2,986 (24.2%) | 48 (0.4%) |
| Led by N2 / CO2 | 1,046 / 216 | 1,594 / 515 |
| Rocky planets with an ocean surface | 337 | 337 |
| Hot (over 600 K) rocky worlds with 10 bar or more | not measured | 156 (N2 71, CO2 53, H2O 29) |

- The remaining steam worlds are young (median 0.14 Gyr) or water-rich
  (median 0.2% water), as expected, so steam stays in the variety targets.
- A flat runaway limit of 282 W/m² was tried first; it dried 80 temperate
  oceans the surface decision keeps, so the decision is the test instead.
- Not done: abiotic oxygen atmospheres. The budgets allow no reactions, so
  the oxygen left behind is not made into O2.

### Collisions and history in the inspector, 2 December 2026

Unstable neighbours used to lose the lighter planet outright. Now a close
pair whose heavier planet's escape speed is under its orbital speed
collides and merges (budgets add, eccentricity mass-weighted, clamped to
the stable zone); farther out the lighter one is still ejected.

| Measure (census) | Before | After |
| --- | --- | --- |
| Planets | 12,351 | 12,345 |
| Merger products | 0 | 963 (7.8%), 1 to 5 mergers each |
| Mean e, red dwarf hosts with 1 planet | 0.19 | 0.17 |
| Giants beyond 10 days with e over 0.3, Sun-like | 42% | 42% |

- A first try halved the merged eccentricity as impact damping. That
  circularised single red-dwarf planets (mean e 0.035, against about 0.3
  observed for single-planet systems), so it was dropped.
- The shared `Planet` gains `history` (formation distance, merger count).
  The inspector shows "Formed at ... (migrated inward)" when a planet formed
  at least 1.5 times farther out, and "Collisions" for merger products.
  Placement already shifts about 2% of planets by more than 25% from their
  proposed formation distance, so smaller moves are not shown.
- Not done: impacts do not strip mantles or envelopes; giants do not
  swallow the planets they sweep up while migrating (those are removed).

### Item 8 result, spin, 2 December 2026

Implemented as described in
[rotation and tidal locking](../simulation/planetary-systems.md#rotation-and-tidal-locking):
a despin reach scaling with host mass, age and the planet's k₂/Q, inertia
and density; 1:1, 3:2 and 2:1 states by eccentricity for rocky planets,
pseudo-synchronous spin for gaseous ones; partial slowing beyond the reach;
Venus-like slow spin under thick air; and tidal circularisation of close-in
orbits, which the old model lacked.

| Measure (census, 12,345 planets) | Result | Expected |
| --- | --- | --- |
| Temperate (Teq 200 to 320 K) solid planets, red dwarfs: 1:1 / 3:2 / 2:1 / free | 75% / 7% / 4% / 14% | mostly locked; eccentric ones in resonances |
| Same, Sun-like hosts | 5% locked, 95% free | Earth-like spins |
| Hot giants (under 10 days) locked | 7 of 9 | most |
| 1:1 share, systems under 0.5 Gyr / over 5 Gyr | 30% / 42% | rises with age |
| Mean e, orbits under 3 / 3 to 10 / 10 to 30 days | 0.001 / 0.02 / 0.07 | circular under a few days |
| 2:1 spins, before and after circularisation | 616 to 198 | |

- The census planet count, classes and radius valley are unchanged by
  item 8 (spin changes no structure; circularisation changes flux slightly).
- `Body` keeps `free_eccentricity` and `circularisation_gyr` (from the
  provisional structure), so repopulating at another age does not
  compound damping and is repeatable.
- Spin seeds are now `spin:v3`. The dump gains `spin_h`, `spin` and
  `period_h` columns.
- Not done: obliquity tides (Cassini states), spin of moons, and stellar
  tides on the star.

### Item 9 result, late assembly, 3 December 2026

Found in the game: in `TS 1e01000002-2-286`, most planets, even near Earth's
mass, were sub-Neptunes under hydrogen. The census agreed. Every core of 0.5
to 2 Earth masses was born with 0.2 to 0.6% H/He, and nothing removed it
beyond about 1 AU, so 62% of them were H₂-dominated and only 125 Venus-like
worlds existed in 12,345 planets.

The cause was a missing process: small cores mostly finish growing by giant
impacts after the gas disc has gone, so they never gather an envelope. Now
each core finishes late with a chance falling steeply with core mass, from
84% at one Earth mass to 2% at four (inside the snow line, 3 Myr disc), and a
late core gathers no H/He
([formation priors](../simulation/planetary-systems.md#formation-priors-and-retained-structure)).

| Measure (census) | Before | After |
| --- | --- | --- |
| Planets of 0.5 to 2 Earth masses, main gas H₂ / N₂ / CO₂ | 62% / 25% / 12% | 25% / 52% / 17% |
| Same, 2 to 5 Earth masses (sub-Neptune cores) | 88% / 8% / 4% | 79% / 13% / 7% |
| 0.3 to 3 Earth masses, H₂ main gas: hot / temperate / cold | 14% / 50% / 86% | 8% / 21% / 36% |
| Temperate 0.5 to 2 Earth masses round Sun-like hosts, H₂ | 79% (57) | 31% (45) |
| Systems with over half their planets H₂-dominated | 636 of 1,697 | 270 |
| Venus-like (CO₂ over 10 bar) / oceans under N₂ or CO₂ | 125 / 291 | 239 / 477 |
| Classes: rocky / water-rich / sub-Neptune / envelope world | 47 / 13 / 30 / 6% | 56 / 19 / 16 / 6% |

- Temperate surfaces (0.3 to 3 Earth masses): rock 27% to 41%, ice 11% to
  15%, ocean 6% to 9%, envelope 49% to 21%. Cold ones gain frost (9% to 45%).
- Gas giants and envelope worlds barely change: their cores are well above
  the late-assembly range.
- Close-in sub-Neptunes thin out, so the radius valley is no more visible than
  before (still no second peak).
- Fixed while testing: a giant scattered inward kept its outer neighbour's
  resonance tag although the period ratio no longer held. Resonances now
  clear when either planet has moved.
- Core-powered mass loss was dropped from this item: at temperate and cold
  orbits the escaping flow is exponentially suppressed (the Bondi radius is
  30 or more planet radii), so it would not change what was seen. It still
  matters close in, for the radius valley.

### Variety targets

Realism must not flatten the population. Each G4 census reports the share of
these outcomes, and a change that removes one needs a stated reason:

- Bare hot rock, lava worlds and stripped cores close in.
- Airless rock, thin CO2 or N2 air, thick Venus-like air, steam atmospheres.
- Ocean worlds, ice shells over oceans, deep-ice worlds, frost-covered rock.
- Cold nitrogen and methane worlds beyond the outer ice lines.
- Iron-rich and iron-poor bodies as outliers, not a fifth of all planets.
- Sub-Neptunes on both sides of the radius valley, low-density puffy worlds.
- Ice giants, gas giants, hot and warm giants, very massive giants.
- Systems of different kinds: tight chains, giant-dominated, sparse, empty.

Variety is measured, not assumed: the census prints these shares per galactic
component, host mass band and age band, with one named example ID for each.

## Deferred

Collected from the item results above; none blocks rendering work.

- **Radius valley:** shallower than observed, with no second peak.
  Core-powered mass loss is not modelled.
- **Halo systems:** 0.05 Earth masses per planet, since disc solids scale
  directly with metallicity.
- **Metallicity:** not stored on the star or shown in the inspector; it sets
  only the alpha-enhanced metal shift, not the metal share directly.
- **Impacts:** do not strip mantles or envelopes; migrating giants remove the
  planets in their path instead of swallowing them.
- **Chemistry:** no abiotic O₂ from photolysed water, no carbon-rich
  "super-Venus" mixes.
- **Dynamics:** no Kozai cycles from companions, obliquity tides (Cassini
  states) or stellar tides.
- **Disc:** its lifetime does not set the 3 Myr dispersal age used by H/He loss.

## Out of scope

Moons, rings, belts as bodies, N-body evolution, atmospheric chemistry and
climate. Terrain and surface rendering follow this plan, not the reverse.

## Risks

- Looser tolerances can move bodies across phase seams. G1 compares labels,
  not just numbers.
- A table adds a prepared resource to the build. It must be reproducible from
  the repository and checksummed like the H/He resource.
- G4 changes every generated body. That is allowed in alpha, but each item
  lands separately so its effect on the census can be reviewed.
