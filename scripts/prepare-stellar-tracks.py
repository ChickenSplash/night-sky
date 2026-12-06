#!/usr/bin/env python3
"""Compile the embedded stellar track table from locally held, SHA-pinned
published grids. Rerun when the grid or sources change, then commit
crates/simulation/resources/stellar-tracks.bin.

Sources (all CC BY 4.0; cite them wherever the table is described):
- MIST v1.2 stellar tracks (Choi et al. 2016, Dotter 2016) by equivalent
  evolutionary point, as shared in the Starlord standard grids (Thorngren &
  Schlaufman, doi:10.5281/zenodo.24692788, file mist1Tracks.npz) "with the
  permission of their creators": 0.1 to 300 solar masses, [Fe/H] -1 to +0.5.
- MIST white dwarf cooling tracks (Bauer & Dotter 2025,
  doi:10.5281/zenodo.15242047, file default_grids_scaled_solar.tgz), at
  [Fe/H] = 0.
- Sonora Bobcat evolution tables (Marley et al. 2021, ApJ 920, 85,
  doi:10.5281/zenodo.5063476, file evolution_and_photometery.tar.gz):
  0.0005 to 0.08 solar masses, solar metallicity.

Usage: prepare-stellar-tracks.py MIST.npz MIST_WD.tgz BOBCAT.tar.gz OUTPUT

Repairs, all named in docs/simulation/stars.md#evolutionary-tracks:
- A track that stops before its star's end (some low masses stop at the main
  sequence, many intermediate masses at the post-AGB point) is completed
  from the nearest complete masses on each side at the same metallicity,
  interpolated in log mass at each evolutionary point.
- Ages are forced to increase along a track.
"""
import hashlib
import math
import struct
import sys
import tarfile

import numpy as np

MIST_SHA256 = "9fd50b8d9a160e933f9d1fe301328975de16f35c8e2f77f79ffc1aa4f30f2030"
WD_SHA256 = "8c442eabcafb43b430df47b0ce390dbbd959d650c4643333aa98e6a7136f0838"
BOBCAT_SHA256 = "2198426d1ca0e410fda7b63c3b7f45f3890a8d9f2fcf0a3a1e36e14185283ca5"
WD_DIR = "default_grids_scaled_solar/feh_p000_afe_p0_wds_vvcrit0.4/Tracks/"
BOBCAT_MEMBER = "evolution_tables/evo_tables+0.0/nc+0.0_co1.0_mass"

MAGIC = b"NSTRK002"
# MIST primary points (0-based): pre-main sequence start, zero-age main
# sequence, intermediate- and terminal-age main sequence, red giant branch
# tip, zero-age horizontal branch, end of core helium burning, thermally
# pulsing AGB (or carbon burning), post-AGB, white dwarf cooling start.
PRIMARY = [0, 201, 352, 453, 604, 630, 706, 807, 1408, 1709]
KEEP_EVERY = 3
# Ends: the star lives past the grid's ages; it becomes a white dwarf; its
# core collapses (a neutron star or black hole, not a star).
END_TIME, END_WHITE_DWARF, END_COLLAPSE = 0, 1, 2
# A track running past this age (log10 Gyr) stopped for time.
TIME_LIMITED = math.log10(20.0)
# Below this birth mass no track ends in core collapse.
COLLAPSE_MIN_MASS = 6.5
# Fixed-point scale of the stored logarithms.
SCALE = 4096.0
# White dwarf cooling: first and last log10 years, and steps.
COOL_AGES = (0.0, 10.3, 207)
# Bobcat: log10 mass and log10 age (years) of the substellar grid.
BOBCAT_MASS = (math.log10(0.0005), math.log10(0.08), 160)
BOBCAT_AGE = (6.0, math.log10(15e9), 210)


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def fixed(values):
    return np.clip(np.round(np.asarray(values) * SCALE), -32767, 32767).astype("<i2")


def eep_points():
    return np.array(sorted(set(range(0, 1710, KEEP_EVERY)) | set(PRIMARY)))


def load_mist(path):
    z = np.load(path)
    names = ("log_age", "log_radius", "log_teff", "log_mass")
    return z["log_mass0"].astype(float), z["feh0"].astype(float), {n: z[n].copy() for n in names}


def ends_of(age):
    """Last valid point per (mass, feh)."""
    valid = ~np.isnan(age)
    return valid.shape[2] - 1 - np.argmax(valid[:, :, ::-1], axis=2)


def end_kind(log_mass0, last, age_end):
    """How a track ends, or None when it stops short of its star's end."""
    if last >= 1709:
        return END_WHITE_DWARF
    if last == 807 and 10 ** log_mass0 >= COLLAPSE_MIN_MASS:
        return END_COLLAPSE
    if age_end >= TIME_LIMITED:
        return END_TIME
    return None


def repair(log_mass0, tracks):
    """Complete short tracks from complete neighbours; returns ends and kinds."""
    age = tracks["log_age"]
    masses, fehs, _ = age.shape
    last = ends_of(age)
    kinds = np.full((masses, fehs), -1, dtype=int)
    for f in range(fehs):
        for i in range(masses):
            kind = end_kind(log_mass0[i], last[i, f], age[i, f, last[i, f]])
            kinds[i, f] = -1 if kind is None else kind
        complete = [i for i in range(masses) if kinds[i, f] >= 0]
        for i in range(masses):
            if kinds[i, f] >= 0:
                continue
            lo = next((j for j in reversed(complete) if j < i and last[j, f] > last[i, f]), None)
            hi = next((j for j in complete if j > i and last[j, f] > last[i, f]), None)
            if lo is None or hi is None:
                # Nothing further to borrow: it ends where it stops, by
                # collapse past carbon burning, else outliving the grid only
                # if it stopped late.
                stop = age[i, f, last[i, f]]
                kinds[i, f] = (
                    END_TIME if stop >= TIME_LIMITED
                    else END_COLLAPSE if last[i, f] >= 807
                    else END_WHITE_DWARF
                )
                continue
            t = (log_mass0[i] - log_mass0[lo]) / (log_mass0[hi] - log_mass0[lo])
            reach = min(last[lo, f], last[hi, f])
            start = last[i, f] + 1
            for values in tracks.values():
                values[i, f, start:reach + 1] = (
                    (1 - t) * values[lo, f, start:reach + 1] + t * values[hi, f, start:reach + 1]
                )
            last[i, f] = reach
            kind = end_kind(log_mass0[i], reach, age[i, f, reach])
            kinds[i, f] = END_TIME if kind is None else kind
    # Strictly increasing ages along every track.
    for f in range(fehs):
        for i in range(masses):
            seg = np.maximum.accumulate(age[i, f, :last[i, f] + 1])
            age[i, f, :last[i, f] + 1] = seg + np.arange(seg.size) * 1e-9
    return last, kinds


def white_dwarfs(path):
    """Per white dwarf mass, log L and log R on the cooling-age grid."""
    grid = np.linspace(COOL_AGES[0], COOL_AGES[1], COOL_AGES[2])
    rows = []
    with tarfile.open(path) as tar:
        for member in tar.getmembers():
            if not (member.name.startswith(WD_DIR) and member.name.endswith(".data")):
                continue
            text = tar.extractfile(member).read().decode().splitlines()
            mass = next(float(l.split("=")[1]) for l in text if l.startswith("# M_WD"))
            data = np.array(
                [[float(v) for v in l.split()] for l in text if l.strip() and not l.startswith("#")]
            )
            cool, log_l, log_r = data[:, 0], data[:, 2], data[:, 4]
            cool = np.maximum.accumulate(cool) + np.arange(cool.size) * 1e-9
            rows.append((mass, np.interp(grid, cool, log_l), np.interp(grid, cool, log_r)))
    rows.sort(key=lambda r: r[0])
    unique = []
    for row in rows:
        if not unique or row[0] > unique[-1][0] + 1e-6:
            unique.append(row)
    return unique


def bobcat(path):
    """Regular grid in log mass and log age of log L and log R."""
    with tarfile.open(path) as tar:
        text = tar.extractfile(BOBCAT_MEMBER).read().decode()
    tracks = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) != 7:
            continue
        try:
            mass, age_gyr, log_l, _teff, _log_g, radius, _log_i = map(float, parts)
        except ValueError:
            continue
        tracks.setdefault(mass, []).append((math.log10(age_gyr * 1e9), log_l, math.log10(radius)))
    masses = sorted(tracks)
    ages = np.linspace(BOBCAT_AGE[0], BOBCAT_AGE[1], BOBCAT_AGE[2])
    per_mass = []
    for m in masses:
        rows = np.array(sorted(tracks[m]))
        per_mass.append((np.interp(ages, rows[:, 0], rows[:, 1]), np.interp(ages, rows[:, 0], rows[:, 2])))
    grid_masses = np.linspace(BOBCAT_MASS[0], BOBCAT_MASS[1], BOBCAT_MASS[2])
    log_masses = np.log10(masses)
    log_l = np.empty((grid_masses.size, ages.size))
    log_r = np.empty_like(log_l)
    for k in range(ages.size):
        log_l[:, k] = np.interp(grid_masses, log_masses, [p[0][k] for p in per_mass])
        log_r[:, k] = np.interp(grid_masses, log_masses, [p[1][k] for p in per_mass])
    return log_l, log_r


def compile_table(mist_path, wd_path, bobcat_path):
    log_mass0, fehs, tracks = load_mist(mist_path)
    last, kinds = repair(log_mass0, tracks)
    keep = eep_points()
    index_of = {e: k for k, e in enumerate(keep)}
    masses, nfeh = log_mass0.size, fehs.size
    out = bytearray(MAGIC)
    out += struct.pack("<III", masses, nfeh, keep.size)
    out += log_mass0.astype("<f8").tobytes() + fehs.astype("<f8").tobytes()
    out += np.array([index_of[p] for p in PRIMARY], dtype="<u2").tobytes()
    for i in range(masses):
        for f in range(nfeh):
            kept_last = max(k for k, e in enumerate(keep) if e <= last[i, f])
            out += struct.pack("<HB", kept_last, kinds[i, f])
    for i in range(masses):
        for f in range(nfeh):
            sel = np.minimum(keep, last[i, f])
            log_r = tracks["log_radius"][i, f, sel]
            log_l = -15.045182 + 2 * log_r + 4 * tracks["log_teff"][i, f, sel]
            block = np.zeros(keep.size, dtype=[("a", "<f4"), ("l", "<i2"), ("r", "<i2"), ("m", "<i2")])
            block["a"] = tracks["log_age"][i, f, sel]
            block["l"], block["r"] = fixed(log_l), fixed(log_r)
            block["m"] = fixed(tracks["log_mass"][i, f, sel])
            out += block.tobytes()
    wds = white_dwarfs(wd_path)
    out += struct.pack("<II", len(wds), COOL_AGES[2]) + struct.pack("<2d", COOL_AGES[0], COOL_AGES[1])
    for mass, log_l, log_r in wds:
        out += struct.pack("<d", mass) + fixed(log_l).tobytes() + fixed(log_r).tobytes()
    log_l, log_r = bobcat(bobcat_path)
    out += struct.pack("<II", *log_l.shape)
    out += struct.pack("<4d", BOBCAT_MASS[0], BOBCAT_MASS[1], BOBCAT_AGE[0], BOBCAT_AGE[1])
    out += fixed(log_l).tobytes() + fixed(log_r).tobytes()
    checksum = 0xCBF29CE484222325
    for byte in out:
        checksum = ((checksum ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    out += struct.pack("<Q", checksum)
    return bytes(out), kinds


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    mist, wd, bob, output = sys.argv[1:]
    for path, expected in ((mist, MIST_SHA256), (wd, WD_SHA256), (bob, BOBCAT_SHA256)):
        actual = sha256(path)
        if actual != expected:
            sys.exit(f"{path}: SHA-256 {actual}, expected {expected}")
    data, kinds = compile_table(mist, wd, bob)
    with open(output, "wb") as f:
        f.write(data)
    counts = {k: int((kinds == k).sum()) for k in (END_TIME, END_WHITE_DWARF, END_COLLAPSE)}
    print(f"{len(data)} bytes; SHA-256 {hashlib.sha256(data).hexdigest()}; ends {counts}")
