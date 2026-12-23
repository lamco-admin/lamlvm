//! `LV::is_visible` follows the VISIBLE status LVM2 writes for LVs the user
//! created, and leaves out its hidden sub-LVs (RAID legs, thin-pool data).

#![expect(
    clippy::expect_used,
    reason = "an image that should parse and doesn't is a test failure"
)]

#[path = "audit/builder.rs"]
mod builder;

use builder::{Area, DATA_START, IMAGE_SIZE, linear, lv, open, pv_image, source, vg};

fn image(lvs: &str) -> Vec<u8> {
    pv_image(
        &[Area::at(4096, DATA_START - 4096, &vg("", lvs))],
        DATA_START,
        IMAGE_SIZE,
    )
}

#[test]
fn only_lvs_with_the_visible_status_are_visible() {
    let shown = lv("root", "root-id", 1, &linear(1, 0, 1, 0)).replace(
        "status = [\"READ\"]",
        "status = [\"READ\", \"WRITE\", \"VISIBLE\"]",
    );
    let hidden = lv("root_rimage_0", "leg-id", 1, &linear(1, 0, 1, 1));
    let img = image(&[shown, hidden].concat());
    let lvm = open(&img).expect("opens");
    let seen: Vec<_> = lvm
        .lvs()
        .map(|l| (l.name().to_string(), l.is_visible()))
        .collect();
    assert_eq!(
        seen,
        [
            ("root".to_string(), true),
            ("root_rimage_0".to_string(), false)
        ]
    );
}

#[test]
fn a_hidden_lv_still_opens() {
    let img = image(&lv("root_rimage_0", "leg-id", 1, &linear(1, 0, 1, 1)));
    let lvm = open(&img).expect("opens");
    let reader = lvm.open_lv_owned_by_name("root_rimage_0", source(&img));
    assert!(reader.is_ok(), "hiding an LV doesn't change what opens");
}
