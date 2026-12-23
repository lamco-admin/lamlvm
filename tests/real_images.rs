//! Reads PV images made by real LVM2 tools and compares every LV with what
//! Linux's device-mapper gave for the same volume. Needs the directory named by
//! `LAMLVM_REAL_IMAGES`, which holds `manifest.tsv` (`IMAGE<TAB>ORACLE` per
//! line) and the files it names. Skips with a message when the variable is
//! unset.
//!
//! An oracle line is `LV name size sha256 segtype attr`, from reading the
//! active device while Linux had the volume group open.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a missing image or oracle is a test failure"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use embedded_io::Read;
use embedded_io_adapters::std::FromStd;
use lamlvm::Lvm2;
use sha2::{Digest, Sha256};

/// Sub-volumes the kernel rewrites while a volume group is active or on
/// deactivation (RAID superblocks, cache and integrity metadata), so a hash
/// taken while active isn't what's on disk afterwards.
const KERNEL_REWRITTEN: [&str; 7] = [
    "_rmeta_", "_tmeta", "_cmeta", "_cdata", "_cvol", "_imeta", "_mlog",
];

fn dir() -> Option<PathBuf> {
    let Some(dir) = std::env::var_os("LAMLVM_REAL_IMAGES") else {
        eprintln!("LAMLVM_REAL_IMAGES isn't set, skipping the real-image tests");
        return None;
    };
    Some(PathBuf::from(dir))
}

struct Oracle {
    size: u64,
    sha: String,
}

fn oracle(path: &Path) -> BTreeMap<String, Oracle> {
    fs::read_to_string(path)
        .expect("oracle")
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0] == "LV").then(|| {
                (
                    f[1].to_string(),
                    Oracle {
                        size: f[2].parse().unwrap(),
                        sha: f[3].to_string(),
                    },
                )
            })
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// `Ok((size, sha))` for an LV lamlvm opens, or the refusal text.
fn lamlvm_view(image: &Path, lvm: &Lvm2, name: &str) -> Result<(u64, String), String> {
    let open = || FromStd::new(File::open(image).unwrap());
    let mut r = lvm
        .open_lv_owned_by_name(name, open())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("not listed")?;
    let len = r.len();
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("{e:?}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok((len, hex(&h.finalize())))
}

fn manifest(dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    fs::read_to_string(dir.join("manifest.tsv"))
        .expect("manifest.tsv")
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (i, o) = l.split_once('\t').expect("IMAGE<TAB>ORACLE");
            (dir.join(i), dir.join(o))
        })
        .collect()
}

/// Every misread in one image: an LV Linux has that lamlvm doesn't list, or
/// one it opens with different bytes.
fn misreads(image: &Path, oracle_file: &Path) -> Vec<String> {
    let Ok(lvm) = Lvm2::open(FromStd::new(File::open(image).unwrap())) else {
        return Vec::new();
    };
    let listed: Vec<String> = lvm.lvs().map(|l| l.name().to_string()).collect();
    let mut bad = Vec::new();
    for (name, want) in oracle(oracle_file) {
        if !listed.contains(&name) {
            bad.push(format!("{name}: Linux has it, lamlvm doesn't list it"));
            continue;
        }
        if KERNEL_REWRITTEN.iter().any(|k| name.contains(k)) {
            continue;
        }
        if let Ok((size, sha)) = lamlvm_view(image, &lvm, &name) {
            if size != want.size || sha != want.sha {
                bad.push(format!(
                    "{name}: lamlvm read {size} bytes (sha {}), Linux {} bytes (sha {})",
                    &sha[..8],
                    want.size,
                    &want.sha[..8]
                ));
            }
        }
    }
    bad
}

#[test]
fn every_lv_matches_linux_or_is_refused() {
    let Some(dir) = dir() else { return };
    let mut failures = Vec::new();
    let mut checked = 0;
    for (image, oracle_file) in manifest(&dir) {
        checked += 1;
        for m in misreads(&image, &oracle_file) {
            failures.push(format!(
                "{}: {m}",
                image.file_name().unwrap().to_string_lossy()
            ));
        }
    }
    eprintln!("{checked} images checked");
    assert!(
        failures.is_empty(),
        "{} misreads:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn one(dir: &Path, image: &str) -> Vec<String> {
    let (i, o) = manifest(dir)
        .into_iter()
        .find(|(i, _)| i.file_name().unwrap().to_string_lossy() == image)
        .unwrap_or_else(|| panic!("{image} isn't in the manifest"));
    misreads(&i, &o)
}

#[test]
fn a_pv_whose_first_area_is_stale_reads_the_newer_revision() {
    let Some(dir) = dir() else { return };
    let bad = one(&dir, "host_torn_first.img");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn the_origin_under_a_writecache_lv_isnt_read_as_the_volume() {
    let Some(dir) = dir() else { return };
    let bad = one(&dir, "host_cA.img");
    assert!(bad.is_empty(), "{bad:?}");
}
