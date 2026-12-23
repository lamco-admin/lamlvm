# Changelog

All notable changes to lamlvm are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-23

Below 1.0 a breaking change is a minor bump, and this release has several: Two
new variants, enums and structs that become `#[non_exhaustive]`, and metadata
that used to open now refused. A downstream
`match` on `Error`, `OpenLvError`, `MetadataValue` or `MetadataElement` needs a
wildcard arm, and nothing else in the public API is removed or renamed.
`cargo semver-checks` against 0.1.3 reports exactly two lints, both for the
`#[non_exhaustive]` change: `enum_marked_non_exhaustive` (four enums) and
`struct_marked_non_exhaustive` (four structs).

### Breaking

- **`Error`, `OpenLvError`, `metadata::deserialize::MetadataValue` and
  `MetadataElement` are `#[non_exhaustive]`.** A `match` on them outside the
  crate needs a `_` arm. Only `Refusal` had the attribute before. Later
  variants, such as the two below, won't break callers again.
- **`MetadataRoot`, `PVDesc`, `LVDesc` and `LVSegmentDesc` are
  `#[non_exhaustive]`.** Their public fields still read the same, but the
  structs can't be built with a struct expression outside the crate, so a field
  can be added without another break.
- **`OpenLvError` has a new variant, `Refused`,** carrying a `Refusal`. Code
  that matches every variant needs another arm.
- **`Refusal::CachedOrigin` is new, and the LVs it names used to open.** The
  hidden origin of a `cache` or `writecache` LV is refused now (see Fixed).
- **`Lvm2::open` refuses two cases it used to accept.** Metadata where two LVs
  share an id fails with `Error::Parse`, and metadata that parses to no volume
  group fails with `Error::Parse` where it used to fail with
  `Error::MultipleVGs`. A caller that treated `MultipleVGs` as "unsupported
  layout" now sees damaged metadata, which is what it is.

### Fixed

- **A stale first metadata area won over a newer second one.** A PV with two
  metadata areas (`pvcreate --pvmetadatacopies 2`) where one missed an update
  read the first valid area and stopped, so it could return an older volume
  group with no error: On a real image from LVM2 2.03.31 an LV read as 16 MiB
  where Linux reads 24 MiB, and an LV was missing. Every valid area's `seqno`
  is read now, the highest wins, and the first area wins a tie. A PV with one
  area is unchanged, and an ignored or damaged area is still skipped.
- **The hidden origin of a writecache or cache LV opened with the wrong
  bytes.** `lvconvert --type writecache` leaves the original data in a hidden
  LV. Writes go to the cache device first, so the origin holds bytes the volume
  has already replaced. An LV that a `cache` or `writecache` segment names as
  its `origin` is refused as `Refusal::CachedOrigin`.
- **Metadata with no parsable volume group was reported as `MultipleVGs`.** A
  number past `i64::MAX` stops the text parser and drops the rest, which can
  leave nothing. The error is `Error::Parse` ("no volume group parsed") now.
- **Two LVs with the same id opened,** and `open_lv_by_id` picked one of them.
  The PV is refused with `Error::Parse`.
- **A snapshot LV read as its raw copy-on-write store.** A classic snapshot's
  store is a linear LV carrying the snapshot's name, so it opened and returned
  the exception table instead of the snapshot's contents. It's refused as
  `Refusal::SnapshotStore`.
- **The origin of a deferred snapshot merge read as it was before the
  rollback.** `lvconvert --merge` on an LV in use waits for the next
  activation, which for a root LV is after the bootloader has run. The origin
  is refused as `Refusal::MergePending`, and the store being merged is refused
  too.
- **`OpenLV` had no end of file.** Reading to the end of an LV returned
  `NoSegment`, and `seek(SeekFrom::End(0))` failed. It now behaves like a file
  and like `OwnedLvReader`: A read at or past the end returns 0, and seeking
  there is allowed.
- **A volume group with no LVs didn't open,** because LVM2 leaves out the
  `logical_volumes` section.
- **A segment that didn't parse was dropped,** and the LV read short while
  reporting its full size. An LV is refused when the segments parsed don't
  match its `segment_count` (`Refusal::SegmentCountMismatch`) or leave a gap or
  overlap (`Refusal::SegmentsNotContiguous`). An LV with no parsable segment no
  longer stops the whole volume group from opening.
- **Hostile or damaged metadata aborted the reader,** with correct checksums,
  which anyone able to write the disk can compute. Deeply nested groups or
  arrays overflowed the stack; an extent size of zero divided by zero; a huge
  text size aborted on allocation; and offsets near the end of `u64`
  overflowed. Nesting is limited to 32 levels and metadata text to 8 MiB, the
  text buffer is allocated fallibly, an unusable extent size is refused, and
  arithmetic on values from disk is checked.
- The metadata deserializer returns an error, not a panic, when a value is
  asked for before its key. Nothing in the crate did that.
- README and PROVENANCE said snapshot LVs were refused when they weren't, and
  PROVENANCE said the parser was unchanged from upstream. The README now also
  says that the tests need Rust 1.87 while the library needs 1.85.

### Added

- **`LV::is_visible`** is true when LVM2's `VISIBLE` status is set. `Lvm2::lvs`
  lists the sub-LVs LVM2 hides (`_rimage_N`, `_rmeta_N`, `_mimage_N`, `_tdata`,
  `_tmeta`, `_corig`, `_cvol`) along with the volumes users made, and a caller
  can filter on this. What lists and what opens is unchanged.
- **`Refusal::CachedOrigin`.**
- **`scripts/real-images`,** which builds PVs with the LVM2 tools on loop
  devices, in containers for other lvm2 versions, and compares every LV with
  what Linux reads. It runs by hand before a release.

### Changed

- **The README says what's read, refused and not checked,** and names the lvm2
  versions the output was compared with (2.03.16 to 2.03.44, ten builds, no
  mismatch once the two defects above were fixed). It also corrects the
  metadata-area sentence (the area with the highest `seqno` is read, not the
  first valid one) and says exported and partial volume groups are read as they
  stand, as are PV `MISSING` flags and the lock and system-id fields.
- The crate documentation lists every layout that returns `Unsupported`:
  thin, cache, writecache, striped, RAID0, RAID4, RAID5, RAID6, RAID10, legacy
  mirror, `error`, `zero`, and any data on another PV.
- The crate's `homepage` is the lamlvm page on lamco.ai, not the LamBoot
  product page.
- `examples/audit_lvm.rs`, the tool `scripts/real-images` uses, stays in the
  repository and no longer ships in the published package. The ext4 example
  still does.

## [0.1.3] - 2026-10-15

### Fixed

- **An ignored metadata area was read.** A PV whose metadata area is marked
  ignored (`pvchange --metadataignore y`) keeps the text from before, which
  LVM2 stops updating, so 0.1.2 opened the volume group with stale metadata:
  An LV created afterwards was missing and a resized one had its old size. An
  ignored area is skipped now, and a PV whose only area is ignored is refused.
- **Checksums were never checked.** The PV label, each metadata area header
  and the committed metadata text all carry LVM2's checksum. A damaged label
  or area header is refused, and damaged text that still parsed was read as
  the volume group's layout; now the next metadata area is used.
- **Only the first metadata area was read.** A PV made with
  `--metadatacopies 2` falls back to its second area when the first is
  ignored or fails a check.
- **The label was looked for in sector 1 only.** LVM2 can put it in any of the
  first four sectors (`pvcreate --labelsector`); all four are searched, and a
  label must name its own sector.
- A PV header offset past the end of the label sector panicked; it's a parse
  error now.

### Added

- **RAID1 LVs** read through the leg on the PV opened, where 0.1.2 refused
  them as not linear. A leg LVM is rebuilding, or legs that keep their data
  past their first extent (a reshape), aren't read.
- Fixtures built with the LVM2 tools: Labels in sectors 0 and 3, an ignored
  and stale metadata area, a damaged first metadata area with a good second
  one, and a RAID1 LV with a leg on each PV. Six of the nine fixture tests
  fail on 0.1.2.

## [0.1.2] - 2026-10-15

### Fixed

- A volume group whose committed metadata wraps its ring buffer failed to open
  with `MetadataNotUtf8`. LVM2 writes each new copy of the metadata after the
  last one in a ring that starts right after the 512-byte area header, so a
  long-lived VG (a Proxmox host with many VM disks, say) eventually has its
  copy run past the end and continue at the start. The text is now read in its
  two pieces.
- Only the committed copy of the metadata is read. 0.1.1 joined every location
  descriptor's text, which reads garbage if a precommitted copy is present.
- An LV with no `creation_time` or `creation_host`, which LVM2 leaves out for
  an LV without a timestamp, made the whole VG fail to open. The fields
  default to 0 and an empty string.
- A segment with more than one stripe made the whole VG fail to open, because
  `stripes` was parsed as exactly one PV and extent. It now parses any number;
  `stripes` holds the pair only for a one-stripe segment, so the rest of the
  VG opens and only opening that LV fails with `OpenLvError::Unsupported`.

### Changed

- snafu 0.9, since Debian sid carries only snafu 0.9 and 0.7 kept lamlvm out
  of the archive. Nothing in lamlvm's use of it changes.
- The description names Lamco Development LLC, the README gains website,
  documentation and install links, testing and contributing sections, and CI
  also runs weekly.

### Added

- Oracle tests against images the LVM2 tools made: a wrapped metadata ring, an
  LV without timestamps, and a linear root beside a striped LV and a thin pool.
  The tests need Rust 1.87 for ruzstd 0.9.1; the library's MSRV stays 1.85.

## [0.1.1] — 2026-06-04

### Changed

- Relax the `snafu` dependency from `0.8` to the `0.7` line. lamlvm uses only the
  stable snafu subset (`#[derive(Snafu)]`, `#[snafu(display)]`, context selectors,
  `ensure!`, `OptionExt`), identical across 0.7 and 0.8, so 0.7 is sufficient.
  This matches the version in the Debian archive and avoids forcing a snafu 0.8
  transition there. (rust-lvm2, the fork upstream, also used snafu 0.7.)

## [0.1.0] — 2026-06-02

First published release. lamlvm is a maintained `no_std` fork of
[main--/rust-lvm2](https://github.com/main--/rust-lvm2) v0.0.3 (MIT). See
[`PROVENANCE.md`](PROVENANCE.md) for the full origin and the complete list of
changes from upstream.

### Changed from upstream v0.0.3
- Replaced the unmaintained `acid_io` no_std I/O traits with `embedded-io`,
  the embedded-rust ecosystem standard.
- Migrated to the 2024 edition.
- Replaced `as i64` / `as u64` seek casts with `checked_add_signed`, removing
  silent wraparound on extreme offsets.
- Refreshed dependency pins (`serde`, `nom`, `snafu`, `tracing`) to current
  maintained versions.

### Added
- `OwnedLvReader` — a lifetime-free LV reader that owns its backing reader,
  for callers that cannot thread a borrow (e.g. handing an LV byte stream to a
  filesystem crate that takes ownership).
- `cargo-fuzz` harness suite covering the PV label, PV header, metadata-area
  header, VG metadata text, and full-open parse paths.
- Integration test mounting ext4 (via `ext4-view`) on a linear LV, exercising
  the same code path `lamboot-core` ships.

### Scope (unchanged from upstream)
- Read-only. Linear LVs on a single PV. Striped, mirrored, thin, snapshot, and
  cache LVs, and multi-PV VGs, error with a diagnostic rather than misreading.

[Unreleased]: https://github.com/lamco-admin/lamlvm/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/lamco-admin/lamlvm/compare/v0.1.3...v0.2.0
[0.1.3]: https://github.com/lamco-admin/lamlvm/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/lamco-admin/lamlvm/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/lamco-admin/lamlvm/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/lamco-admin/lamlvm/releases/tag/v0.1.0
