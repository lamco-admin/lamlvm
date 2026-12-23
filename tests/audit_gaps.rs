//! Defects found by the feature audit. Every test here fails on `lvm-fixes`
//! today and describes what a correct reader does. Nothing is fixed on this
//! branch.

#![expect(
    clippy::expect_used,
    reason = "an image that should parse and doesn't is a test failure"
)]

#[path = "audit/builder.rs"]
mod builder;

use builder::{Area, DATA_START, IMAGE_SIZE, linear, lv, open, pv_image, source, vg};

/// A VG whose first metadata area is an older revision than the second, which
/// is what a PV carries when one of its two areas missed an update.
fn stale_first_area() -> Vec<u8> {
    let old = vg("seqno = 1\n", &lv("one", "one-id", 1, &linear(1, 0, 1, 0)));
    let new = vg(
        "seqno = 2\n",
        &[
            lv("one", "one-id", 1, &linear(1, 0, 2, 0)),
            lv("three", "three-id", 1, &linear(1, 0, 1, 2)),
        ]
        .concat(),
    );
    pv_image(
        &[
            Area::at(4096, 262_144, &old),
            Area::at(524_288, 262_144, &new),
        ],
        DATA_START,
        IMAGE_SIZE,
    )
}

#[test]
fn the_newer_metadata_area_wins_when_the_first_is_stale() {
    let lvm = open(&stale_first_area()).expect("both areas are valid");
    let names: Vec<_> = lvm.lvs().map(|l| l.name().to_string()).collect();
    assert!(
        names.contains(&"three".to_string()),
        "read the older revision (seqno 1) and saw {names:?}; the second area, seqno 2, has `three`"
    );
}

fn writecache_vg() -> String {
    let wc = "segment1 {\nstart_extent = 0\nextent_count = 4\ntype = \"writecache\"\n\
              writecache = \"wc_cvol\"\norigin = \"wc_wcorig\"\nwritecache_block_size = 4096\n}\n";
    vg(
        "",
        &[
            lv("wc", "wc-id", 1, wc),
            lv("wc_wcorig", "orig-id", 1, &linear(1, 0, 4, 0)),
            lv("wc_cvol", "cvol-id", 1, &linear(1, 0, 4, 8)),
        ]
        .concat(),
    )
}

#[test]
fn the_origin_of_a_writecache_lv_is_refused() {
    let img = pv_image(
        &[Area::at(4096, DATA_START - 4096, &writecache_vg())],
        DATA_START,
        IMAGE_SIZE,
    );
    let lvm = open(&img).expect("opens");
    let top = lvm.open_lv_owned_by_name("wc", source(&img));
    assert!(top.is_err(), "the writecache LV itself is refused");
    let origin = lvm.open_lv_owned_by_name("wc_wcorig", source(&img));
    assert!(
        origin.is_err(),
        "the origin opened, but dirty blocks live in the cache device until it is flushed, so its bytes aren't the volume's"
    );
}

#[test]
fn text_with_no_parsable_vg_isnt_called_multiple_vgs() {
    let text = vg("", &lv("root", "root-id", usize::MAX, &linear(1, 0, 4, 0)));
    let img = pv_image(
        &[Area::at(4096, DATA_START - 4096, &text)],
        DATA_START,
        IMAGE_SIZE,
    );
    let err = open(&img).err().expect("opened");
    assert!(
        !err.contains("MultipleVGs"),
        "zero VGs parsed and the error says {err}"
    );
    assert!(
        err.contains("no volume group parsed"),
        "the error should say why: {err}"
    );
}

#[test]
fn duplicate_lv_ids_are_refused() {
    let text = vg(
        "",
        &[
            lv("a", "same-id", 1, &linear(1, 0, 1, 0)),
            lv("b", "same-id", 1, &linear(1, 0, 1, 1)),
        ]
        .concat(),
    );
    let img = pv_image(
        &[Area::at(4096, DATA_START - 4096, &text)],
        DATA_START,
        IMAGE_SIZE,
    );
    assert!(
        open(&img).is_err(),
        "two LVs with the id same-id opened; open_lv_by_id picks one of them"
    );
}
