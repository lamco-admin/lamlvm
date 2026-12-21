//! Refusals and hostile metadata, on small PV images built in memory with
//! correct label, header and text checksums.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "an image that should parse and doesn't is a test failure"
)]

use std::io::Cursor;

use embedded_io::{Read, Seek, SeekFrom};
use embedded_io_adapters::std::FromStd;
use lamlvm::Lvm2;

const MDA_START: u64 = 4096;
const DATA_START: u64 = 1 << 20;
const IMAGE_SIZE: u64 = 2 << 20;
const EXTENT: usize = 4096;
const PV_UUID: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn crc(data: &[u8]) -> u32 {
    let mut c: u32 = 0xf597_a6cf;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 * (c & 1));
        }
    }
    c
}

fn put(img: &mut [u8], at: usize, bytes: &[u8]) {
    img[at..at + bytes.len()].copy_from_slice(bytes);
}

/// On-disk values a test can set apart from the text that's really there.
struct Layout {
    mda_size: u64,
    text_offset: u64,
    text_size: Option<u64>,
    data_offset: u64,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mda_size: DATA_START - MDA_START,
            text_offset: 512,
            text_size: None,
            data_offset: DATA_START,
        }
    }
}

/// A PV image holding `text`, with extent `n` of its data area filled with
/// the byte `n`.
fn pv(text: &str, layout: &Layout) -> Vec<u8> {
    let mut img = vec![0u8; IMAGE_SIZE as usize];
    let mut head = PV_UUID.as_bytes().to_vec();
    head.extend(IMAGE_SIZE.to_le_bytes());
    for (offset, size) in [(layout.data_offset, 0), (MDA_START, layout.mda_size)] {
        head.extend(u64::to_le_bytes(offset));
        head.extend(u64::to_le_bytes(size));
        head.extend([0u8; 16]);
    }
    let mut sector = [0u8; 512];
    put(&mut sector, 0, b"LABELONE");
    put(&mut sector, 8, &1u64.to_le_bytes());
    put(&mut sector, 20, &32u32.to_le_bytes());
    put(&mut sector, 24, b"LVM2 001");
    put(&mut sector, 32, &head);
    let sum = crc(&sector[20..]);
    put(&mut sector, 16, &sum.to_le_bytes());
    put(&mut img, 512, &sector);

    let text_size = layout.text_size.unwrap_or(text.len() as u64);
    let mut header = [0u8; 512];
    put(&mut header, 4, b" LVM2 x[5A%r0N*>");
    put(&mut header, 20, &1u32.to_le_bytes());
    put(&mut header, 24, &MDA_START.to_le_bytes());
    put(&mut header, 32, &layout.mda_size.to_le_bytes());
    put(&mut header, 40, &layout.text_offset.to_le_bytes());
    put(&mut header, 48, &text_size.to_le_bytes());
    put(&mut header, 56, &crc(text.as_bytes()).to_le_bytes());
    let sum = crc(&header[4..]);
    put(&mut header, 0, &sum.to_le_bytes());
    put(&mut img, MDA_START as usize, &header);
    put(&mut img, MDA_START as usize + 512, text.as_bytes());

    for (n, extent) in img[DATA_START as usize..].chunks_mut(EXTENT).enumerate() {
        extent.fill(n as u8);
    }
    img
}

fn vg(extent_size: u64, lvs: &str) -> String {
    format!(
        "vg0 {{\nid = \"vgid\"\nextent_size = {extent_size}\nphysical_volumes {{\npv0 {{\n\
         id = \"{PV_UUID}\"\ndevice = \"/dev/x\"\npe_start = 2048\npe_count = 256\n}}\n}}\n{lvs}}}\n"
    )
}

fn lv(name: &str, segment_count: usize, segments: &str) -> String {
    format!(
        "{name} {{\nid = \"{name}-id\"\nstatus = [\"READ\"]\nflags = []\n\
         segment_count = {segment_count}\n{segments}}}\n"
    )
}

fn linear(n: u32, start: i64, count: i64, pe: i64) -> String {
    format!(
        "segment{n} {{\nstart_extent = {start}\nextent_count = {count}\ntype = \"striped\"\n\
         stripe_count = 1\nstripes = [\"pv0\", {pe}]\n}}\n"
    )
}

fn lvs(list: &[String]) -> String {
    format!("logical_volumes {{\n{}}}\n", list.concat())
}

type Source = FromStd<Cursor<Vec<u8>>>;

fn source(img: &[u8]) -> Source {
    FromStd::new(Cursor::new(img.to_vec()))
}

fn open(img: &[u8]) -> Result<Lvm2, String> {
    Lvm2::open(source(img)).map_err(|e| format!("{e:?}"))
}

/// What both readers make of LV `name`: its bytes, or the error each gave.
fn read_both(img: &[u8], name: &str) -> [Result<Vec<u8>, String>; 2] {
    fn drain<R: Read>(mut r: R) -> Result<Vec<u8>, String>
    where
        R::Error: core::fmt::Debug,
    {
        let (mut out, mut buf) = (Vec::new(), [0u8; 5000]);
        loop {
            match r.read(&mut buf).map_err(|e| format!("{e:?}"))? {
                0 => return Ok(out),
                n => out.extend_from_slice(&buf[..n]),
            }
        }
    }
    let lvm = open(img).expect("the VG opens");
    let owned = lvm
        .open_lv_owned_by_name(name, source(img))
        .map_err(|e| format!("{e:?}"))
        .and_then(|r| drain(r.expect("the LV is listed")));
    let borrowed = drain(
        lvm.open_lv_by_name(name, source(img))
            .expect("the LV is listed"),
    );
    [owned, borrowed]
}

/// The bytes of the extents given, in order.
fn extents(list: &[u8]) -> Vec<u8> {
    list.iter().flat_map(|&n| [n; EXTENT]).collect()
}

fn assert_refused(img: &[u8], name: &str, why: &str) {
    for got in read_both(img, name) {
        let got = got.map(|bytes| format!("{} bytes read", bytes.len()));
        assert_eq!(got, Err(why.to_string()), "LV {name}");
    }
}

fn snapshot_vg(store_key: &str) -> Vec<u8> {
    let snapshot = format!(
        "segment1 {{\nstart_extent = 0\nextent_count = 4\ntype = \"snapshot\"\nchunk_size = 8\n\
         origin = \"org\"\n{store_key} = \"snap\"\n}}\n"
    );
    let text = vg(
        8,
        &lvs(&[
            lv("org", 1, &linear(1, 0, 4, 0)),
            lv("snap", 1, &linear(1, 0, 2, 4)),
            lv("snapshot0", 1, &snapshot),
        ]),
    );
    pv(&text, &Layout::default())
}

#[test]
fn snapshot_store_is_refused_and_its_origin_read() {
    let img = snapshot_vg("cow_store");
    assert_refused(&img, "snap", "Refused(SnapshotStore)");
    for got in read_both(&img, "org") {
        assert_eq!(got.unwrap(), extents(&[0, 1, 2, 3]));
    }
}

#[test]
fn pending_merge_refuses_the_origin_and_the_store() {
    let img = snapshot_vg("merging_store");
    assert_refused(&img, "org", "Refused(MergePending)");
    assert_refused(&img, "snap", "Refused(SnapshotStore)");
}

#[test]
fn borrowed_reader_ends_like_a_file() {
    let text = vg(8, &lvs(&[lv("root", 1, &linear(1, 0, 4, 0))]));
    let img = pv(&text, &Layout::default());
    let lvm = open(&img).unwrap();
    let mut r = lvm.open_lv_by_name("root", source(&img)).unwrap();
    let size = 4 * EXTENT as u64;
    let show = |r: Result<u64, _>| r.map_err(|e: lamlvm::OpenLvError<_>| format!("{e:?}"));
    assert_eq!(show(r.seek(SeekFrom::End(0))), Ok(size));
    let mut buf = [0u8; 16];
    assert_eq!(r.read(&mut buf).map_err(|e| format!("{e:?}")), Ok(0));
    assert_eq!(show(r.seek(SeekFrom::Start(size + 100))), Ok(size + 100));
    assert_eq!(r.read(&mut buf).map_err(|e| format!("{e:?}")), Ok(0));
    assert_eq!(show(r.seek(SeekFrom::End(-16))), Ok(size - 16));
    assert_eq!(r.read(&mut buf).map_err(|e| format!("{e:?}")), Ok(16));
    assert_eq!(buf, [3; 16]);
    assert_eq!(r.read(&mut buf).map_err(|e| format!("{e:?}")), Ok(0));
    for got in read_both(&img, "root") {
        assert_eq!(got.unwrap(), extents(&[0, 1, 2, 3]));
    }
}

#[test]
fn vg_with_no_lvs_opens() {
    let img = pv(&vg(8, ""), &Layout::default());
    let lvm = open(&img).unwrap();
    assert_eq!(lvm.vg_name(), "vg0");
    assert_eq!(lvm.lvs().count(), 0);
}

/// `root` with the segments given, next to a sound LV `other`.
fn root_beside_other(segment_count: usize, segments: &str) -> Vec<u8> {
    let list = [
        lv("root", segment_count, segments),
        lv("other", 1, &linear(1, 0, 2, 8)),
    ];
    pv(&vg(8, &lvs(&list)), &Layout::default())
}

fn assert_only_root_refused(img: &[u8], why: &str) {
    assert_refused(img, "root", why);
    for got in read_both(img, "other") {
        assert_eq!(got.unwrap(), extents(&[8, 9]));
    }
}

#[test]
fn lv_with_an_unparsable_segment_is_refused() {
    let broken = "segment2 {\nstart_extent = 2\nextent_count = -1\ntype = \"striped\"\n}\n";
    let segments = linear(1, 0, 2, 0) + broken + &linear(3, 4, 2, 4);
    let img = root_beside_other(3, &segments);
    assert_only_root_refused(&img, "Refused(SegmentCountMismatch)");
}

#[test]
fn lv_with_no_parsable_segment_leaves_the_vg_open() {
    let broken = "segment1 {\nstart_extent = 0\nextent_count = -1\ntype = \"striped\"\n}\n";
    let img = root_beside_other(1, broken);
    assert_only_root_refused(&img, "Refused(SegmentCountMismatch)");
}

#[test]
fn lv_with_a_segment_missing_is_refused() {
    let img = root_beside_other(2, &linear(1, 0, 2, 0));
    assert_only_root_refused(&img, "Refused(SegmentCountMismatch)");
}

#[test]
fn lv_with_a_gap_or_an_overlap_is_refused() {
    for second_start in [3, 1] {
        let segments = linear(1, 0, 2, 0) + &linear(2, second_start, 2, 4);
        let img = root_beside_other(2, &segments);
        assert_only_root_refused(&img, "Refused(SegmentsNotContiguous)");
    }
    let img = root_beside_other(1, &linear(1, 1, 2, 0));
    assert_only_root_refused(&img, "Refused(SegmentsNotContiguous)");
}

fn assert_parse_error(img: &[u8], reason: &str) {
    let got = open(img).map(|_| "opened");
    assert_eq!(got, Err(format!("Parse {{ reason: {reason:?} }}")));
}

#[test]
fn deeply_nested_arrays_are_refused() {
    let text = format!("x = {}{}\n", "[".repeat(200_000), "]".repeat(200_000));
    let img = pv(&text, &Layout::default());
    assert_parse_error(&img, "metadata text nests groups and arrays too deeply");
}

#[test]
fn deeply_nested_groups_are_refused() {
    let text = format!("{}{}", "a {\n".repeat(100_000), "}\n".repeat(100_000));
    let img = pv(&text, &Layout::default());
    assert_parse_error(&img, "metadata text nests groups and arrays too deeply");
}

#[test]
fn nesting_bound_is_32_and_fits_a_small_stack() {
    let nested = |groups: usize, arrays: usize| {
        let extra = format!(
            "{}x = {}{}\n{}",
            "a {\n".repeat(groups),
            "[".repeat(arrays),
            "]".repeat(arrays),
            "}\n".repeat(groups)
        );
        pv(&(vg(8, "") + &extra), &Layout::default())
    };
    let deepest = nested(16, 16);
    let too_deep = [nested(16, 17), nested(33, 0), nested(0, 33)];
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            open(&deepest).map(|_| ()).unwrap();
            for img in &too_deep {
                assert_parse_error(img, "metadata text nests groups and arrays too deeply");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn unusable_extent_size_is_refused() {
    for extent_size in [0, i64::MAX as u64] {
        let text = vg(extent_size, &lvs(&[lv("root", 1, &linear(1, 0, 4, 0))]));
        let img = pv(&text, &Layout::default());
        assert_parse_error(&img, "extent size is zero or too large");
    }
}

#[test]
fn oversized_metadata_text_is_refused_before_allocating() {
    let layout = Layout {
        mda_size: 1 << 60,
        text_size: Some((1 << 60) - 512),
        ..Layout::default()
    };
    let img = pv(&vg(8, ""), &layout);
    assert_parse_error(&img, "metadata text is larger than 8 MiB");
}

#[test]
fn metadata_offsets_that_overflow_are_refused() {
    let layout = Layout {
        mda_size: u64::MAX,
        text_offset: u64::MAX - 1,
        text_size: Some(100),
        ..Layout::default()
    };
    let img = pv(&vg(8, ""), &layout);
    assert_parse_error(&img, "metadata text offset overflows");
}

#[test]
fn huge_extent_numbers_are_errors() {
    let huge = i64::MAX;
    let cases = [
        linear(1, 0, huge, 0),
        linear(1, 0, 4, huge),
        linear(1, huge, huge, 0) + &linear(2, huge, huge, 0) + &linear(3, huge, huge, 0),
    ];
    for segments in cases {
        let count = segments.matches("start_extent").count();
        let text = vg(8, &lvs(&[lv("root", count, &segments)]));
        let img = pv(&text, &Layout::default());
        for got in read_both(&img, "root") {
            got.unwrap_err();
        }
        for listed in open(&img).unwrap().lvs() {
            listed.size_in_extents();
            listed.raw_metadata().segments.0.values().for_each(|s| {
                s.extents();
            });
        }
    }
}

#[test]
fn data_area_offset_that_overflows_is_an_error() {
    let layout = Layout {
        data_offset: u64::MAX - 100,
        ..Layout::default()
    };
    let text = vg(8, &lvs(&[lv("root", 1, &linear(1, 0, 4, 0))]));
    for got in read_both(&pv(&text, &layout), "root") {
        assert_eq!(
            got.unwrap_err(),
            "Unsupported(\"segment extents overflow\")"
        );
    }
}
