#!/usr/bin/env python3
"""Compile the embedded stellar track table from locally held, SHA-pinned
published tracks. Rerun when the grid or sources change, then commit
crates/simulation/resources/stellar-tracks.bin.

Sources (both CC BY 4.0; cite them wherever the table is described):
- Sonora Bobcat evolution tables, Marley et al. 2021, ApJ 920, 85,
  doi:10.5281/zenodo.5063476, file evolution_and_photometery.tar.gz:
  0.0005 to 0.08 solar masses, solar metallicity, 1 Myr to 15 Gyr.
- Spada et al. 2013, ApJ 776, 87, low-mass YREC tracks with PHOENIX surface
  conditions, as redistributed by Soucasse & Nicholls,
  doi:10.5281/zenodo.15729101, file fs255_grid.tar.gz: 0.10 to 1.25 solar
  masses, [Fe/H] = 0, solar-calibrated mixing length (1.875), from the
  pre-main sequence to 13 Gyr or the end of the subgiant phase.

Usage: prepare-stellar-tracks.py BOBCAT.tar.gz SPADA.tar.gz OUTPUT

The output is a regular grid in log10 mass and log10 age (years) of log10
luminosity and log10 radius (solar), a phase per node, and each mass's
track end. Between two source tracks it interpolates at fixed age, linear in
log mass, and bridges Bobcat's 0.08 to Spada's 0.10 solar masses the same
way. Nodes past a track's end hold the track's last values; the track end
says where the star leaves the table.
"""
import hashlib
import math
import struct
import sys
import tarfile

BOBCAT_SHA256 = "2198426d1ca0e410fda7b63c3b7f45f3890a8d9f2fcf0a3a1e36e14185283ca5"
SPADA_SHA256 = "622eba978edf3cbef891a3cfe4780c3cdbcae39899a758e8d39a7138a002a6b7"
BOBCAT_MEMBER = "evolution_tables/evo_tables+0.0/nc+0.0_co1.0_mass"
SPADA_DIR = "fs255_grid/X0p70952_Z0p01631_A1p875/"

MAGIC = b"NSTRK001"
LOG_MASS = (math.log10(0.0005), math.log10(1.25), 341)
LOG_AGE = (6.0, math.log10(15e9), 210)
# Phases, as the reader names them.
SUBSTELLAR, PRE_MAIN, MAIN, POST_MAIN = 1, 2, 3, 4
# Core hydrogen below this mass fraction: the main sequence has ended.
EXHAUSTED_X = 1e-3
# Gravitational contraction above this share of the light: still contracting
# onto the main sequence.
CONTRACTING = 0.01
# A track that runs to this age stopped for time, not for evolution.
TIME_LIMITED_GYR = 12.99


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def bobcat_tracks(path):
    """{mass: [(log age yr, log L, log R, phase)]}, from the mass-sorted table."""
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
        tracks.setdefault(mass, []).append(
            (math.log10(age_gyr * 1e9), log_l, math.log10(radius), SUBSTELLAR))
    return {m: (sorted(rows), False) for m, rows in tracks.items()}


def spada_tracks(path):
    """{mass: ([(log age yr, log L, log R, phase)], ended_by_evolution)}."""
    tracks = {}
    with tarfile.open(path) as tar:
        for member in tar.getmembers():
            name = member.name
            if not (name.startswith(SPADA_DIR) and name.endswith(".track1")):
                continue
            label = name[len(SPADA_DIR):].split("_")[0]
            mass = float(label[1:].replace("p", "."))
            rows = []
            for line in tar.extractfile(member).read().decode().splitlines():
                if line.lstrip().startswith("#") or not line.strip():
                    continue
                cols = [float(v) for v in line.split()]
                age_gyr, x_centre, log_l, log_r, lgrav = cols[0], cols[1], cols[4], cols[5], cols[8]
                if x_centre < EXHAUSTED_X:
                    phase = POST_MAIN
                elif lgrav / 100.0 > CONTRACTING:
                    phase = PRE_MAIN
                else:
                    phase = MAIN
                rows.append((math.log10(age_gyr * 1e9), log_l, log_r, phase))
            rows.sort()
            ended = rows[-1][0] < math.log10(TIME_LIMITED_GYR * 1e9)
            tracks[mass] = (rows, ended)
    return tracks


def axis(lo, hi, n):
    return [lo + (hi - lo) * i / (n - 1) for i in range(n)]


def along_age(rows, log_age):
    """Values at an age: clamped before the first row and after the last."""
    if log_age <= rows[0][0]:
        return rows[0][1:]
    if log_age >= rows[-1][0]:
        return rows[-1][1:]
    lo, hi = 0, len(rows) - 1
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if rows[mid][0] <= log_age:
            lo = mid
        else:
            hi = mid
    a, b = rows[lo], rows[hi]
    t = (log_age - a[0]) / (b[0] - a[0]) if b[0] > a[0] else 0.0
    phase = a[3] if t < 0.5 else b[3]
    return (a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]), phase)


def compile_table(bobcat, spada):
    tracks = {**bobcat, **spada}
    masses = sorted(tracks)
    logs = [math.log10(m) for m in masses]
    mass_axis = axis(*LOG_MASS)
    age_axis = axis(*LOG_AGE)
    # Each source track sampled at every age node.
    sampled = {m: [along_age(tracks[m][0], a) for a in age_axis] for m in masses}
    ends = {m: tracks[m][0][-1][0] if tracks[m][1] else math.inf for m in masses}
    out = bytearray(MAGIC)
    out += struct.pack("<II", LOG_MASS[2], LOG_AGE[2])
    out += struct.pack("<4d", LOG_MASS[0], LOG_MASS[1], LOG_AGE[0], LOG_AGE[1])
    lives, nodes = [], []
    for log_m in mass_axis:
        i = max(0, min(len(masses) - 2, sum(1 for x in logs if x <= log_m) - 1))
        lo, hi = masses[i], masses[i + 1]
        t = min(1.0, max(0.0, (log_m - logs[i]) / (logs[i + 1] - logs[i])))
        # Between a track that stopped for time and one that ended, the first
        # counts as ending where it stopped: a lower bound, never infinite.
        end_lo, end_hi = ends[lo], ends[hi]
        if math.isinf(end_lo) and math.isinf(end_hi):
            lives.append(math.inf)
        else:
            end_lo = end_lo if math.isfinite(end_lo) else tracks[lo][0][-1][0]
            end_hi = end_hi if math.isfinite(end_hi) else tracks[hi][0][-1][0]
            lives.append(end_lo + t * (end_hi - end_lo))
        near = lo if t < 0.5 else hi
        for k in range(len(age_axis)):
            a, b = sampled[lo][k], sampled[hi][k]
            phase = sampled[near][k][2]
            # The bridge from Bobcat to Spada is a star: it takes Spada's phase.
            if lo == 0.08 and hi in spada:
                phase = sampled[hi][k][2]
            nodes.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), phase))
    for life in lives:
        out += struct.pack("<f", life)
    for log_l, log_r, phase in nodes:
        out += struct.pack("<ffB", log_l, log_r, phase)
    checksum = 0xCBF29CE484222325
    for byte in out:
        checksum = ((checksum ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    out += struct.pack("<Q", checksum)
    return bytes(out)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    bobcat_path, spada_path, output = sys.argv[1:]
    for path, expected in ((bobcat_path, BOBCAT_SHA256), (spada_path, SPADA_SHA256)):
        actual = sha256(path)
        if actual != expected:
            sys.exit(f"{path}: SHA-256 {actual}, expected {expected}")
    data = compile_table(bobcat_tracks(bobcat_path), spada_tracks(spada_path))
    with open(output, "wb") as f:
        f.write(data)
    print(f"{len(data)} bytes; SHA-256 {hashlib.sha256(data).hexdigest()}")
