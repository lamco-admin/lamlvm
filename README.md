# lamlvm

[![Crates.io](https://img.shields.io/crates/v/lamlvm.svg)](https://crates.io/crates/lamlvm)
[![Docs.rs](https://docs.rs/lamlvm/badge.svg)](https://docs.rs/lamlvm)
[![CI](https://github.com/lamco-admin/lamlvm/actions/workflows/ci.yml/badge.svg)](https://github.com/lamco-admin/lamlvm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/lamco-admin/lamlvm/blob/main/LICENSE-MIT)
[![Website](https://img.shields.io/badge/website-lamco.ai-blue.svg)](https://lamco.ai/open-source/lamboot-filesystems/lamlvm/)

Read-only LVM2 Logical Volume reader for `no_std` environments — primarily UEFI bootloaders that need to mount a filesystem from a logical volume without pulling in a userspace LVM stack.

Vendored + modernized fork of [main--/rust-lvm2](https://github.com/main--/rust-lvm2). See `PROVENANCE.md` for the origin story and the full list of changes from upstream.

- **Website:** [lamlvm](https://lamco.ai/open-source/lamboot-filesystems/lamlvm/), and [LamBoot](https://lamco.ai/products/lamboot/), the bootloader it is maintained for
- **Documentation:** [docs.rs/lamlvm](https://docs.rs/lamlvm) and the [LamBoot docs](https://lamco.ai/products/lamboot/docs/)
- **Repository:** [github.com/lamco-admin/lamlvm](https://github.com/lamco-admin/lamlvm)
- **Company:** [Lamco Development LLC](https://lamco.ai/)

## What it does

Given any `embedded_io::Read + Seek` source that holds an LVM2 Physical Volume (typically a block device or partition):

1. Finds the PV label (`LABELONE`) in any of the first four sectors, checks its checksum, and parses the PV header.
2. Reads the Volume Group metadata text (LVM2 format-text) from the valid metadata area with the highest sequence number (`seqno`), the first area winning a tie. An area is valid when its header and committed text pass their checksums. An area marked ignored (`pvchange --metadataignore y`) is skipped, since its text may be stale, and so is a damaged one, so a PV with two areas still opens from the other. Before 0.2.0 the first valid area won even when the second was newer.
3. Enumerates the Logical Volumes in the VG.
4. Returns each LV as an `OpenLV` that itself implements `embedded_io::Read + Seek`, with offsets mapped from LV space to PV space via the segment table.

Existing filesystem crates (ext4 readers, btrfs readers, etc.) plug onto the `OpenLV` byte stream unchanged — they don't know or care whether bytes come from a partition directly or from an LV sitting on top of a partition.

## What it reads, refuses and doesn't check

**Read.** Linear LVs (one segment or several), and RAID1 LVs through a leg that lies wholly on the PV opened (every leg holds the full data). A volume group flagged exported (`vgexport`), partial or clustered, a PV flagged missing, and the lock and system-id fields are read as they stand: lamlvm reads the bytes and doesn't act on those flags, though Linux refuses to activate an exported VG. A VG with no LVs opens.

**Refused with `OpenLvError::Unsupported`.** Each of these fails on its own: The rest of the volume group still opens and its readable LVs still read.

- Thin pools, thin LVs and thin snapshots. The pool's `_tdata` sub-LV reads as raw bytes.
- Cache and writecache LVs.
- Striped LVs with more than one stripe, RAID0, RAID10, RAID4, RAID5 and RAID6, the legacy `mirror` type (its `_mimage_N` legs read), and RAID1 with integrity.
- `error` and `zero` LVs, and any LV in the middle of a `pvmove`.
- Any LV, or any segment, whose data is on a PV other than the one opened (an LV that spans PVs, or a RAID leg on another PV), and a RAID1 with no leg on the PV opened. Only one PV is read at a time. A caller that tries each PV in turn gets an LV that lies wholly on any one of them.

**Refused with `OpenLvError::Refused`.** The layout could be read, but the bytes wouldn't be the volume's, and a `Refusal` says why:

- A classic snapshot. Its copy-on-write store is a linear LV carrying the snapshot's name, and the store isn't the snapshot's contents. The origin of a snapshot reads normally.
- The origin of a snapshot merge that hasn't finished (`lvconvert --merge` on an LV in use waits for the next activation), and the store being merged.
- The hidden origin of a `cache` or `writecache` LV (`Refusal::CachedOrigin`, since 0.2.0). Writes go to the cache device first, so the origin holds bytes the volume has already replaced.
- An LV whose segments don't match its `segment_count`, or leave a gap or overlap.

**Refused when the PV opens.** Metadata whose text parses to no volume group (`Error::Parse`), more than one volume group (`Error::MultipleVGs`), two LVs with the same id (`Error::Parse`, since 0.2.0), an unusable extent size, a checksum that doesn't match, and text over 8 MiB or nested over 32 levels.

**Hidden sub-LVs.** `Lvm2::lvs` lists every LV, including the ones LVM2 hides (`_rimage_N`, `_rmeta_N`, `_mimage_N`, `_tdata`, `_tmeta`, `_corig`, `_cvol`), and the ones that aren't refused open. They hold raw structures, such as a RAID superblock or thin-pool metadata, not a filesystem. `LV::is_visible` (since 0.2.0) is true for an LV that LVM2 shows to users, so a caller that wants only those can filter. What lists and what opens doesn't depend on it.

**Not checked.** None of these has been tried against real LVM2 output: VDO, a PV that is an md device, lvmlockd shared volume groups, a system id set by `vgchange --systemid`, 4 KiB logical-sector devices, a PV with more than one data area, the second metadata location slot (LVM2 only uses it during a commit), and the `free` segment type. Metadata from those is read from hand-built images only, or not at all. The installer layouts named below come from the installers' documentation, not from running them, and nothing here has been booted under UEFI firmware.

This covers the canonical layout used by Proxmox VE and most default single-disk LVM installs. See `PROVENANCE.md` for the coverage matrix and the rationale for the narrow scope.

This is a **reader only.** It never writes to a PV.

## Installation

```sh
cargo add lamlvm
```

or in `Cargo.toml`:

```toml
[dependencies]
lamlvm = "0.2"
```

## Usage sketch

```rust
use embedded_io::{Read, Seek};
use lamlvm::Lvm2;

// `reader` is anything implementing embedded_io::Read + Seek over the PV's
// bytes — a block device, a partition, or an image file (std callers can
// wrap a File with the embedded-io-adapters crate). Lvm2::open and
// open_lv_by_name each borrow it in turn.
fn read_root_lv<R: Read + Seek>(mut reader: R) -> Result<(), lamlvm::Error> {
    let lvm = Lvm2::open(&mut reader)?;

    // open_lv_by_name returns None when the VG has no LV by that name.
    if let Some(open_lv) = lvm.open_lv_by_name("root", &mut reader) {
        // `open_lv` implements embedded_io::Read + Seek. Hand it to any
        // filesystem reader (e.g. ext4-view) unchanged — it can't tell the
        // bytes come from an LV rather than from a bare partition.
        let _ = open_lv;
    }
    Ok(())
}
```

A worked example walking ext4 on top of a real LV is in `examples/walk_ext4_on_lv.rs`.

## no_std

Set `default-features = false` for full `no_std` operation. `alloc` is required (the metadata-text parse path allocates).

## Testing

- Oracle tests against images the LVM2 tools made on loop devices
  (`tests/fixtures.rs`; regenerate with `tests/fixtures/regenerate.sh`): A
  volume group whose committed metadata wraps its ring buffer, an LV without
  creation timestamps, a linear root next to a striped LV and a thin pool,
  labels in sectors 0 and 3, an ignored and stale metadata area, a damaged
  first metadata area with a good second one, and a RAID1 LV with a leg on
  each PV.
  Every readable LV must match the SHA-256 device-mapper gave for it, and the
  others must fail on their own.
- Refusals and hostile metadata (`tests/hardening.rs`, `tests/audit_hostile.rs`),
  on small PV images built in memory, and the defects the real-image check found
  (`tests/audit_gaps.rs`).
- `tests/real_images.rs`, which reads the images `scripts/real-images` makes when
  `LAMLVM_REAL_IMAGES` names their directory, and skips otherwise.
- An ext4-on-LV test that runs when a locally built `image.raw` is present
  (`sudo tests/build-fixture.sh`).
- `cargo fuzz` targets over the label, header, metadata text and whole-PV open.

The library builds with Rust 1.85 (`rust-version`). The tests need Rust 1.87,
because the `ruzstd` release they unpack the fixtures with requires it.

## Checked against

`scripts/real-images` has the LVM2 tools build PVs on loop devices (on the host and in privileged containers), records what Linux's device-mapper reads from every LV, and compares lamlvm's reading of the same image. Every LV has to match byte for byte or be refused with a typed error. The scenarios are a linear root with extended LVs and tags, six extent and alignment layouts, a PV with no metadata area, striped and spanning LVs, RAID1 to RAID6 and the legacy mirror, a Proxmox and a Fedora thin layout, snapshots and a pending merge, cache and writecache, RAID1 with integrity, 450 LVs, 100-character names, a metadata ring that wraps, a `pvmove` in flight, a missing PV, torn metadata areas, a system id, `error` and `zero` LVs, and an exported VG.

| Source | lvm2 | lamlvm | LVs read exactly | LVs refused | Mismatches |
|---|---|---|---|---|---|
| Debian 13 (host) | 2.03.31 | 0.2.0 | 576 | 295 | 0 |
| Debian unstable | 2.03.31 | 0.1.3 | 93 | 226 | 0 |
| Ubuntu devel | 2.03.31 | 0.1.3 | 92 | 226 | 0 |
| Debian 12 | 2.03.16 | 0.1.3 | 93 | 226 | 0 |
| Rocky 9 | 2.03.33 | 0.1.3 | 93 | 226 | 0 |
| Rocky 10 | 2.03.41 | 0.1.3 | 93 | 226 | 0 |
| Fedora (latest) | 2.03.43 | 0.1.3 | 47 | 234 | 0 |
| Fedora rawhide | 2.03.44 | 0.1.3 | 93 | 226 | 0 |
| openSUSE Tumbleweed | 2.03.44 | 0.1.3 | 93 | 226 | 0 |
| Arch Linux | 2.03.44 | 0.1.3 | 93 | 226 | 0 |

The host row is the 0.2.0 reader over images built again for this release: 576 LVs read exactly, 295 refused and no mismatch. The 0.1.3 reader had two mismatches on the host, the stale-metadata-area read and the writecache origin, and both are fixed in 0.2.0. The nine container rows are the 0.1.3 reader over images from before those fixes, and the images weren't kept, so 0.2.0 hasn't read them again. A comparison is one LV in one image, so an LV on a five-PV volume group counts five times, and most refusals are RAID legs on another PV, striped LVs and thin volumes. Ten lvm2 builds from 2.03.16 to 2.03.44 wrote the same on-disk layout for everything the tools could create, which is evidence the format is stable. The check runs by hand before a release, not in CI. Installer-made layouts and 4 KiB-sector disks weren't examined.

## Contributing

Issues and pull requests are welcome at
[github.com/lamco-admin/lamlvm](https://github.com/lamco-admin/lamlvm). A change
to the read path should come with a fixture built by
`tests/fixtures/regenerate.sh`.

## License

MIT. See `LICENSE-MIT`. Original copyright held by main-- (2022); modifications copyright Lamco Development LLC (2026).
