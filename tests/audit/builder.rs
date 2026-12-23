//! In-memory PV images with correct checksums, for the audit tests. The same
//! shape as the one in `hardening.rs`, with two metadata areas and knobs for
//! breaking each checksum.

#![allow(dead_code)]

use std::io::Cursor;

use embedded_io_adapters::std::FromStd;
use lamlvm::Lvm2;

pub const DATA_START: u64 = 1 << 20;
pub const IMAGE_SIZE: u64 = 2 << 20;
pub const EXTENT: usize = 4096;
pub const PV_UUID: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

pub fn crc(data: &[u8]) -> u32 {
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

/// One metadata area, with on-disk values a test can set apart from the text.
pub struct Area {
    pub start: u64,
    pub size: u64,
    pub text: String,
    pub text_offset: u64,
    pub text_size: Option<u64>,
    pub text_crc: Option<u32>,
    pub header_crc_bad: bool,
}

impl Area {
    pub fn at(start: u64, size: u64, text: &str) -> Self {
        Self {
            start,
            size,
            text: text.to_string(),
            text_offset: 512,
            text_size: None,
            text_crc: None,
            header_crc_bad: false,
        }
    }
}

pub fn pv_image(areas: &[Area], data_offset: u64, image_size: u64) -> Vec<u8> {
    let mut img = vec![0u8; image_size as usize];
    let mut head = PV_UUID.as_bytes().to_vec();
    head.extend(image_size.to_le_bytes());
    head.extend(data_offset.to_le_bytes());
    head.extend(0u64.to_le_bytes());
    head.extend([0u8; 16]);
    for a in areas {
        head.extend(a.start.to_le_bytes());
        head.extend(a.size.to_le_bytes());
    }
    head.extend([0u8; 16]);
    let mut sector = [0u8; 512];
    put(&mut sector, 0, b"LABELONE");
    put(&mut sector, 8, &1u64.to_le_bytes());
    put(&mut sector, 20, &32u32.to_le_bytes());
    put(&mut sector, 24, b"LVM2 001");
    put(&mut sector, 32, &head);
    let sum = crc(&sector[20..]);
    put(&mut sector, 16, &sum.to_le_bytes());
    put(&mut img, 512, &sector);

    for a in areas {
        let text_size = a.text_size.unwrap_or(a.text.len() as u64);
        let mut header = [0u8; 512];
        put(&mut header, 4, b" LVM2 x[5A%r0N*>");
        put(&mut header, 20, &1u32.to_le_bytes());
        put(&mut header, 24, &a.start.to_le_bytes());
        put(&mut header, 32, &a.size.to_le_bytes());
        put(&mut header, 40, &a.text_offset.to_le_bytes());
        put(&mut header, 48, &text_size.to_le_bytes());
        let tcrc = a.text_crc.unwrap_or_else(|| crc(a.text.as_bytes()));
        put(&mut header, 56, &tcrc.to_le_bytes());
        let mut sum = crc(&header[4..]);
        if a.header_crc_bad {
            sum ^= 1;
        }
        put(&mut header, 0, &sum.to_le_bytes());
        put(&mut img, a.start as usize, &header);
        let end = a
            .start
            .checked_add(a.text_offset)
            .and_then(|at| at.checked_add(a.text.len() as u64));
        if let Some(end) = end.filter(|e| *e <= img.len() as u64) {
            put(
                &mut img,
                (end - a.text.len() as u64) as usize,
                a.text.as_bytes(),
            );
        }
    }
    for (n, extent) in img[data_offset as usize..].chunks_mut(EXTENT).enumerate() {
        extent.fill(n as u8);
    }
    img
}

pub fn one_area(text: &str) -> Vec<u8> {
    pv_image(
        &[Area::at(4096, DATA_START - 4096, text)],
        DATA_START,
        IMAGE_SIZE,
    )
}

pub fn vg(extra_vg: &str, lvs: &str) -> String {
    format!(
        "vg0 {{\nid = \"vgid\"\n{extra_vg}extent_size = 8\nphysical_volumes {{\npv0 {{\n\
         id = \"{PV_UUID}\"\ndevice = \"/dev/x\"\npe_start = 2048\npe_count = 256\n}}\n}}\n\
         logical_volumes {{\n{lvs}}}\n}}\n"
    )
}

pub fn lv(name: &str, id: &str, segment_count: usize, segments: &str) -> String {
    format!(
        "{name} {{\nid = \"{id}\"\nstatus = [\"READ\"]\nflags = []\n\
         segment_count = {segment_count}\n{segments}}}\n"
    )
}

pub fn linear(n: u32, start: i64, count: i64, pe: i64) -> String {
    format!(
        "segment{n} {{\nstart_extent = {start}\nextent_count = {count}\ntype = \"striped\"\n\
         stripe_count = 1\nstripes = [\"pv0\", {pe}]\n}}\n"
    )
}

pub type Source = FromStd<Cursor<Vec<u8>>>;

pub fn source(img: &[u8]) -> Source {
    FromStd::new(Cursor::new(img.to_vec()))
}

pub fn open(img: &[u8]) -> Result<Lvm2, String> {
    Lvm2::open(source(img)).map_err(|e| format!("{e:?}"))
}
