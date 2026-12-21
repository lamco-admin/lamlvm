# lamlvm — Provenance

This crate is a vendored + modernized fork of the upstream `lvm2` crate.

## Upstream

- **Project:** rust-lvm2
- **Repository:** https://github.com/main--/rust-lvm2
- **License:** MIT
- **Original author:** main-- (GitHub user 754850)
- **Vendored commit:** `424d5e3cae7d68b641c2b29e610fd2dc5004b2a5` (v0.0.3, 2022-08-16)
- **State at vendoring:** dormant — no commits since 2022-08-16; 0 open issues; 2 PRs merged historically

The original Cargo.toml is preserved as `Cargo.toml.upstream` for reference.

## Why we vendored

A survey of the Rust LVM ecosystem found this was the right base to build on:

- Only viable Rust no_std-capable LVM2 read implementation
- MIT-licensed (compatible with LamBoot's MIT-OR-Apache-2.0 dual)
- Demonstrably correct: passing integration test that mounts ext4 on an LV
- Handles the canonical Proxmox case (linear LV on single PV)
- Upstream is dormant — vendoring lets us maintain at our own cadence
  rather than depending on an unmaintained crates.io release

## Modernization changes from upstream

This fork makes the following changes from the v0.0.3 baseline:

| Area | Change | Rationale |
|---|---|---|
| no_std I/O traits | `acid_io` → `embedded-io` | acid_io is also dormant since 2022; embedded-io is the maintained embedded-rust ecosystem standard |
| Edition | 2021 → 2024 | Current Rust edition; trivial migration |
| Seek arithmetic | `as i64` / `as u64` casts → checked conversions and additions | Prevents silent wrap on edge cases (LVs >2^63 bytes; underflow on negative SeekFrom::Current) |
| Dependency pins | `serde 1.0.142` / `snafu 0.7.1` / `tracing 0.1.36` → current patch levels | Patch-level updates; no API changes |
| Tests | one integration test → integration + fuzz harness (cargo-fuzz) targeting PV header + VG metadata text parsers | Format parsers on untrusted disk bytes need fuzzing |
| Build hygiene | Add LICENSE-MIT file, PROVENANCE.md, README.md | upstream had none |

The label, header, and metadata text parsers started as upstream's and have
since changed:

- The label is searched for in the first four sectors, and the label, area
  header, and text checksums are checked. A PV's second metadata area is used
  when the first is ignored or damaged.
- A segment that doesn't parse no longer stops the volume group from opening,
  and an LV whose segments don't describe all of it is refused.
- RAID1 segments are read through a leg.
- Snapshot stores and origins with a merge pending are refused.
- Nesting depth and metadata text size are bounded, and arithmetic on values
  from disk is checked.

## What we did NOT change

- **nom 7 → nom 8 migration**: deferred. nom 7.1 line is still maintained for security fixes; migration is a significant rewrite (closures → trait API). Will tackle when nom 7.1 stops getting security updates or when we need a nom 8 feature.
- **Coverage scope**: Linear LVs on a single PV. RAID1 is also read; striped, thin, snapshot, and cache LVs error cleanly with diagnostic. Proxmox's `pve-root` is always a linear single-PV LV.
- **Multi-VG-per-PV**: still errors. Uncommon in practice; not a Proxmox concern.

## Maintenance policy

- We own this fork. Bug fixes + dependency updates land here, not upstream.
- Published to crates.io as `lamlvm` — a maintained `no_std` fork, distinct in
  name from the upstream `lvm2` crate so the two never collide.
- We do NOT track upstream commits (upstream is dormant; no commits to track).

## Coverage matrix (what works, what doesn't)

| LV type | Status | Notes |
|---|---|---|
| Linear LV on single PV | ✓ supported | Proxmox `pve-root` is always this |
| Multi-segment linear (extended LV) | ✓ supported | seek is O(n_segments) — acceptable |
| Striped (RAID-0) | ✗ errors with diagnostic | uncommon on hosts |
| RAID1 (`--type raid1`) | ✓ supported from 0.1.3 | read through the leg on the PV opened; a leg LVM is rebuilding is skipped |
| RAID-4/5/6/10, legacy `mirror` | ✗ errors with diagnostic | Proxmox uses ZFS for HA-root, not LVM RAID |
| Thin pool / thin LV | ✗ errors with diagnostic | Proxmox `pve-data` is thin but we don't read kernels from there |
| Classic snapshot LV | ✗ refused | its store is a linear LV, which would otherwise read as raw store data |
| Snapshot origin | ✓ supported | refused while a snapshot merge is pending |
| Cache LV (dm-cache) | ✗ errors with diagnostic | uncommon |
| Multi-PV VG (segments reference other PVs) | ✗ errors with diagnostic | rare on Proxmox hosts |
