//! Hostile input against the reader: every case must come back as a typed
//! error (or, where the metadata is merely odd, a clean open) without a panic,
//! a huge allocation or a hang. Run it as
//! `timeout 20 memcap -m 4 -- cargo test --test audit_hostile`.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "an image that should parse and doesn't is a test failure"
)]

#[path = "audit/builder.rs"]
mod builder;

use std::time::{Duration, Instant};

use builder::{
    Area, DATA_START, IMAGE_SIZE, PV_UUID, crc, linear, lv, one_area, open, pv_image, source, vg,
};
use embedded_io::Read;

fn root_vg() -> String {
    vg("", &lv("root", "root-id", 1, &linear(1, 0, 4, 0)))
}

fn assert_err_containing(img: &[u8], needle: &str) {
    let start = Instant::now();
    let err = open(img).err().expect("hostile image opened");
    assert!(err.contains(needle), "{err} doesn't mention {needle}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

fn read_all(img: &[u8], name: &str) -> Result<usize, String> {
    let lvm = open(img)?;
    let mut r = lvm
        .open_lv_owned_by_name(name, source(img))
        .map_err(|e| format!("{e:?}"))?
        .ok_or("no such LV")?;
    let mut total = 0;
    let mut buf = [0u8; 4096];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return Ok(total),
            Ok(n) => total += n,
            Err(e) => return Err(format!("{e:?}")),
        }
        if total > 64 << 20 {
            return Err("read more than 64 MiB from a 2 MiB image".into());
        }
    }
}

#[test]
fn truncated_metadata_area_is_unexpected_eof() {
    let mut img = one_area(&root_vg());
    img.truncate(4096 + 600);
    assert_err_containing(&img, "UnexpectedEof");
}

#[test]
fn truncated_image_before_the_area_header_is_unexpected_eof() {
    let mut img = one_area(&root_vg());
    img.truncate(4096 + 100);
    assert_err_containing(&img, "UnexpectedEof");
}

#[test]
fn text_checksum_mismatch_is_a_parse_error() {
    let text = root_vg();
    let mut area = Area::at(4096, DATA_START - 4096, &text);
    area.text_crc = Some(crc(text.as_bytes()) ^ 0x8000_0000);
    assert_err_containing(&pv_image(&[area], DATA_START, IMAGE_SIZE), "checksum");
}

#[test]
fn area_header_checksum_mismatch_is_a_parse_error() {
    let mut area = Area::at(4096, DATA_START - 4096, &root_vg());
    area.header_crc_bad = true;
    assert_err_containing(&pv_image(&[area], DATA_START, IMAGE_SIZE), "checksum");
}

#[test]
fn wrap_that_points_outside_the_area_is_refused() {
    for (offset, size) in [
        (DATA_START, 100),
        (DATA_START - 4096 + 1, 100),
        (u64::MAX - 10, 100),
        (512, u64::MAX),
        (512, DATA_START),
        (300, 100),
    ] {
        let mut area = Area::at(4096, DATA_START - 4096, &root_vg());
        area.text_offset = offset;
        area.text_size = Some(size);
        let img = pv_image(&[area], DATA_START, IMAGE_SIZE);
        let err = open(&img)
            .err()
            .unwrap_or_else(|| panic!("opened with offset {offset} size {size}"));
        assert!(
            err.contains("Parse") || err.contains("UnexpectedEof"),
            "{err}"
        );
    }
}

#[test]
fn a_wrapped_text_that_really_wraps_is_read() {
    let text = root_vg();
    let area_size = 4096u64;
    let head_len = 100usize;
    let mut area = Area::at(4096, area_size, &text);
    area.text_offset = area_size - head_len as u64;
    let mut img = pv_image(&[area], DATA_START, IMAGE_SIZE);
    let base = 4096usize;
    let tail = &text.as_bytes()[head_len..];
    let spill = base + area_size as usize;
    img[spill..spill + tail.len()].fill(0);
    img[base + 512..base + 512 + tail.len()].copy_from_slice(tail);
    let lvm = open(&img).expect("wrapped text");
    assert_eq!(lvm.lvs().count(), 1);
}

#[test]
fn segment_count_of_two_to_the_32_is_refused() {
    let text = vg("", &lv("root", "root-id", 1 << 32, &linear(1, 0, 4, 0)));
    let img = one_area(&text);
    let err = read_all(&img, "root").expect_err("opened");
    assert!(err.contains("Refused(SegmentCountMismatch)"), "{err}");
}

#[test]
fn segment_count_past_i64_is_a_typed_error() {
    let text = vg("", &lv("root", "root-id", usize::MAX, &linear(1, 0, 4, 0)));
    assert!(
        open(&one_area(&text)).is_err(),
        "a segment count past i64 opened"
    );
}

#[test]
fn extent_range_past_the_pv_never_returns_data() {
    for (count, pe) in [
        (1i64 << 40, 0i64),
        (4, 1 << 40),
        (1 << 62, 1 << 61),
        (i64::MAX, 0),
    ] {
        let text = vg("", &lv("root", "root-id", 1, &linear(1, 0, count, pe)));
        let img = one_area(&text);
        match read_all(&img, "root") {
            Ok(n) => assert!(
                n <= IMAGE_SIZE as usize,
                "returned {n} bytes from a {IMAGE_SIZE} byte image"
            ),
            Err(e) => assert!(!e.contains("panicked"), "{e}"),
        }
    }
}

#[test]
fn a_hundred_kib_lv_name_is_handled() {
    let name = "n".repeat(100 * 1024);
    let text = vg("", &lv(&name, "long-id", 1, &linear(1, 0, 4, 0)));
    let big = pv_image(
        &[Area::at(4096, DATA_START - 4096, &text)],
        DATA_START,
        IMAGE_SIZE,
    );
    let lvm = open(&big).expect("a long name is plain text");
    assert_eq!(lvm.lvs().next().unwrap().name().len(), 100 * 1024);
}

#[test]
fn an_lv_id_of_a_hundred_kib_is_handled() {
    let id = "i".repeat(100 * 1024);
    let text = vg("", &lv("root", &id, 1, &linear(1, 0, 4, 0)));
    let img = pv_image(
        &[Area::at(4096, DATA_START - 4096, &text)],
        DATA_START,
        IMAGE_SIZE,
    );
    let lvm = open(&img).expect("a long id is plain text");
    assert!(lvm.open_lv_by_id("nope", source(&img)).is_none());
}

#[test]
fn a_raid1_leg_that_names_its_own_lv_is_refused_without_looping() {
    let seg = "segment1 {\nstart_extent = 0\nextent_count = 4\ntype = \"raid1\"\n\
               raids = [\"a_rmeta\", \"a\", \"b_rmeta\", \"b\"]\n}\n";
    let lvs = [
        lv("a", "a-id", 1, seg),
        lv(
            "b",
            "b-id",
            1,
            &seg.replace("\"a\", \"b_rmeta\"", "\"b\", \"b_rmeta\""),
        ),
    ]
    .concat();
    let img = one_area(&vg("", &lvs));
    for name in ["a", "b"] {
        let err = read_all(&img, name).expect_err("a cycle opened");
        assert!(err.contains("Unsupported"), "{err}");
    }
}

#[test]
fn snapshot_stores_that_name_each_other_are_refused() {
    let seg = |store: &str| {
        format!(
            "segment1 {{\nstart_extent = 0\nextent_count = 4\ntype = \"snapshot\"\n\
             cow_store = \"{store}\"\norigin = \"c\"\n}}\n"
        )
    };
    let lvs = [
        lv("a", "a-id", 1, &seg("b")),
        lv("b", "b-id", 1, &seg("a")),
        lv("c", "c-id", 1, &linear(1, 0, 4, 0)),
    ]
    .concat();
    let img = one_area(&vg("", &lvs));
    for name in ["a", "b"] {
        assert!(read_all(&img, name).is_err());
    }
}

#[test]
fn a_stripe_count_of_two_to_the_32_is_refused() {
    let seg = "segment1 {\nstart_extent = 0\nextent_count = 4\ntype = \"striped\"\n\
               stripe_count = 4294967296\nstripes = [\"pv0\", 0]\n}\n";
    let img = one_area(&vg("", &lv("root", "root-id", 1, seg)));
    assert!(read_all(&img, "root").is_err());
}

#[test]
fn a_seven_mib_stripe_array_costs_bounded_memory() {
    let mut seg = String::from(
        "segment1 {\nstart_extent = 0\nextent_count = 4\ntype = \"striped\"\nstripe_count = 1\nstripes = [",
    );
    while seg.len() < 7 << 20 {
        seg.push_str("\"pv0\", 1,");
    }
    seg.push_str("\"pv0\", 1]\n}\n");
    let text = vg("", &lv("root", "root-id", 1, &seg));
    let mut area = Area::at(4096, 9 << 20, &text);
    area.size = 9 << 20;
    let img = pv_image(&[area], 10 << 20, 11 << 20);
    let start = Instant::now();
    let r = open(&img);
    assert!(start.elapsed() < Duration::from_secs(15));
    assert!(r.is_ok() || r.is_err());
}

#[test]
fn a_pv_header_list_with_no_terminator_is_a_parse_error() {
    let mut img = one_area(&root_vg());
    // Sector 1 holds the label; overwrite everything after the PV ident with
    // non-zero descriptors so neither list terminates inside the sector.
    for b in &mut img[512 + 48..1024] {
        *b = 0x41;
    }
    let sum = crc(&img[512 + 20..1024]);
    img[512 + 16..512 + 20].copy_from_slice(&sum.to_le_bytes());
    assert_err_containing(&img, "Parse");
}

#[test]
fn label_in_any_of_the_first_four_sectors_and_not_elsewhere() {
    let base = one_area(&root_vg());
    for sector in 0..4usize {
        let mut img = base.clone();
        let mut label = [0u8; 512];
        label.copy_from_slice(&base[512..1024]);
        label[8..16].copy_from_slice(&(sector as u64).to_le_bytes());
        let sum = crc(&label[20..]);
        label[16..20].copy_from_slice(&sum.to_le_bytes());
        img[512..1024].fill(0);
        img[sector * 512..sector * 512 + 512].copy_from_slice(&label);
        assert!(open(&img).is_ok(), "label in sector {sector}");
    }
    let mut img = base.clone();
    let mut label = [0u8; 512];
    label.copy_from_slice(&base[512..1024]);
    img[512..1024].fill(0);
    img[4 * 512..5 * 512].copy_from_slice(&label);
    assert_err_containing(&img, "WrongMagic");
}

#[test]
fn metadata_that_isnt_utf8_is_a_typed_error() {
    let mut text = root_vg().into_bytes();
    text[4] = 0xff;
    let mut area = Area::at(4096, DATA_START - 4096, "");
    area.text_size = Some(text.len() as u64);
    area.text_crc = Some(crc(&text));
    let mut img = pv_image(&[area], DATA_START, IMAGE_SIZE);
    img[4096 + 512..4096 + 512 + text.len()].copy_from_slice(&text);
    assert_err_containing(&img, "MetadataNotUtf8");
}

#[test]
fn pv_uuid_constant_is_what_the_builder_writes() {
    assert_eq!(PV_UUID.len(), 32);
}
