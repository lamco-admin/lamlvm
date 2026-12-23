# Real-image check

Run this by hand before a release. It has the LVM2 tools build PVs on loop
devices, records what Linux's device-mapper reads from every LV (the oracle),
then compares lamlvm's reading of the same image with it. Every LV must read
exactly the same bytes or be refused with a typed error. It isn't a CI job:
It needs root and loop devices.

## What it needs

- Root through `sudo`, and `lvm2`, `util-linux`, `dmsetup` and `python3` on the
  host. The scenarios attach loop devices by name and give LVM a private
  `LVM_SYSTEM_DIR` whose filter names only those devices, so the host's own
  volume groups aren't touched.
- `podman` and network access, only for the container runs (`crun.sh`), which
  use each distribution's own `lvm2`.
- A directory on disk for the images, named by `LAMLVM_REAL_WORK`. The images
  are sparse, but allow a few GB. Don't use `/tmp` or any other RAM-backed
  place.

## Run

```sh
export LAMLVM_REAL_WORK=/path/on/disk
export LAMLVM_AUDIT_BIN=$CARGO_TARGET_DIR/release/examples/audit_lvm
cargo build --release --example audit_lvm

# On the host. TAG prefixes every file; the two named tests below look for `host`.
sudo env LAMLVM_REAL_WORK=$LAMLVM_REAL_WORK scripts/real-images/inner.sh host \
    lin ext nomda stripe raid thin snap cache misc many names wrap pvmove \
    miss sysid wbcache torn quote zero export

# In a container, for another lvm2 version (TAG, image, then scenarios).
scripts/real-images/crun.sh f_raw registry.fedoraproject.org/fedora:rawhide \
    lin ext raid thin snap wrap

# Compare, then run the cargo harness over what was made.
scripts/real-images/cmp_all.sh host
python3 scripts/real-images/mkmanifest.py host f_raw
LAMLVM_REAL_IMAGES=$LAMLVM_REAL_WORK/real cargo test --test real_images
```

`cmp_all.sh` prints one line per LV: `EXACT`, `REFUSED` with the reason, or
`MISMATCH`. A `MISMATCH` is a bug in lamlvm. `tally.py TAG...` totals them per
run. Sub-volumes the kernel rewrites between the oracle and deactivation
(`_rmeta_`, `_tmeta`, `_cmeta`, `_cdata`, `_cvol`, `_imeta`) are reported as
artifacts, not mismatches.

`a_pv_whose_first_area_is_stale_reads_the_newer_revision` and
`the_origin_under_a_writecache_lv_isnt_read_as_the_volume` read `host_torn_first.img`
and `host_cA.img`, so the `host` run has to include the `torn` and `cache`
scenarios.

## Afterward

A scenario that dies midway can leave loop devices attached or device-mapper
volumes active. Check `sudo losetup -a` and `sudo dmsetup ls`, then remove only
what's yours, by name (`vgchange -an VG`, `losetup -d /dev/loopN`). Delete the
work directory by explicit path.
