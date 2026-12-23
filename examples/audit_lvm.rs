//! Prints what lamlvm makes of one PV image, one tab-separated line per LV, so
//! a script can compare it with what Linux reports for the same volume group.
//!
//! `audit_lvm IMAGE` prints `PV`, then for every LV `LV name status size
//! sha256_owned sha256_borrowed segtypes`. `status` is `ok` or the refusal.

#![expect(
    clippy::expect_used,
    reason = "an example that can't open its image has nothing to do"
)]

use std::fmt::Write as _;
use std::fs::File;

use embedded_io::Read;
use embedded_io_adapters::std::FromStd;
use lamlvm::Lvm2;
use sha2::{Digest, Sha256};

fn hash_all<R: Read>(mut r: R) -> Result<(u64, String), String>
where
    R::Error: core::fmt::Debug,
{
    let mut h = Sha256::new();
    let mut total = 0u64;
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("{e:?}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total += n as u64;
    }
    Ok((
        total,
        h.finalize().iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        }),
    ))
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: audit_lvm IMAGE");
    let open = || FromStd::new(File::open(&path).expect("open image"));
    let lvm = match Lvm2::open(open()) {
        Ok(l) => l,
        Err(e) => {
            println!("OPEN-ERR\t{e:?}");
            return;
        }
    };
    println!(
        "PV\t{}\t{}\t{}\t{}",
        lvm.vg_name(),
        lvm.pv_name(),
        lvm.pv_id(),
        lvm.extent_size()
    );
    for lv in lvm.lvs() {
        let name = lv.name();
        let types: Vec<String> = lv
            .raw_metadata()
            .segments
            .0
            .values()
            .map(|s| s.r#type.clone())
            .collect();
        let owned = lvm.open_lv_owned_by_name(name, open());
        let (status, size, h_owned) = match owned {
            Ok(Some(r)) => {
                let len = r.len();
                match hash_all(r) {
                    Ok((n, h)) if n == len => ("ok".to_string(), n, h),
                    Ok((n, h)) => (format!("short:{n}/{len}"), n, h),
                    Err(e) => (format!("readerr:{e}"), len, "-".into()),
                }
            }
            Ok(None) => ("missing".to_string(), 0, "-".into()),
            Err(e) => (format!("refused:{e:?}"), 0, "-".into()),
        };
        let borrowed = lvm.open_lv_by_name(name, open()).map_or_else(
            || "-".to_string(),
            |b| match hash_all(b) {
                Ok((n, h)) if n == size => h,
                Ok((n, h)) => format!("size{n}:{h}"),
                Err(e) => format!("err:{}", e.replace('\t', " ")),
            },
        );
        println!(
            "LV\t{name}\t{status}\t{size}\t{h_owned}\t{borrowed}\t{}",
            types.join(",")
        );
    }
}
