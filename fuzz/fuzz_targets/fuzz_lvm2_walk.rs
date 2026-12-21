// Copyright 2026 Lamco Development LLC
//
// Licensed under the MIT license <LICENSE-MIT or
// https://opensource.org/licenses/MIT>.

//! Fuzzed metadata text behind a PV label and metadata area whose checksums are
//! correct, then every LV opened, sought and read through both readers. Raw
//! image mutation can't get past the checksums, so it never reaches this code.
//! Seed with `vgcfgbackup` output, giving one PV the id used here.

#![no_main]

use std::io::Cursor;

use embedded_io::{Read, Seek, SeekFrom};
use embedded_io_adapters::std::FromStd;
use libfuzzer_sys::fuzz_target;

const MDA_START: usize = 4096;
const DATA_START: usize = 1 << 17;
const MDA_SIZE: usize = DATA_START - MDA_START;
const PV_UUID: &[u8; 32] = b"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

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

fn pv(text: &[u8]) -> Vec<u8> {
    let mut img = vec![0u8; DATA_START + 4 * 4096];
    let mut head = PV_UUID.to_vec();
    head.extend((img.len() as u64).to_le_bytes());
    for (offset, size) in [(DATA_START, 0), (MDA_START, MDA_SIZE)] {
        head.extend((offset as u64).to_le_bytes());
        head.extend((size as u64).to_le_bytes());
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

    let mut header = [0u8; 512];
    put(&mut header, 4, b" LVM2 x[5A%r0N*>");
    put(&mut header, 20, &1u32.to_le_bytes());
    put(&mut header, 24, &(MDA_START as u64).to_le_bytes());
    put(&mut header, 32, &(MDA_SIZE as u64).to_le_bytes());
    put(&mut header, 40, &512u64.to_le_bytes());
    put(&mut header, 48, &(text.len() as u64).to_le_bytes());
    put(&mut header, 56, &crc(text).to_le_bytes());
    let sum = crc(&header[4..]);
    put(&mut header, 0, &sum.to_le_bytes());
    put(&mut img, MDA_START, &header);
    put(&mut img, MDA_START + 512, text);
    img
}

/// Read around both ends and the middle of a volume of `len` bytes.
fn probe<R: Read + Seek>(mut volume: R, len: u64) {
    let mut buf = [0u8; 8192];
    for at in [0, len / 2, len.saturating_sub(100), len, u64::MAX] {
        if volume.seek(SeekFrom::Start(at)).is_ok() {
            for _ in 0..3 {
                if volume.read(&mut buf).is_err() {
                    break;
                }
            }
        }
    }
    let _ = volume.seek(SeekFrom::End(-1));
    let _ = volume.read(&mut buf);
}

fuzz_target!(|text: &[u8]| {
    if text.len() > MDA_SIZE - 512 {
        return;
    }
    let img = pv(text);
    let source = || FromStd::new(Cursor::new(img.as_slice()));
    let Ok(lvm) = lamlvm::Lvm2::open(source()) else {
        return;
    };
    let extent = lvm.extent_size();
    for lv in lvm.lvs().take(32) {
        let len = lv.size_in_extents().saturating_mul(extent);
        probe(lvm.open_lv(lv, source()), len);
        if let Ok(Some(owned)) = lvm.open_lv_owned_by_name(lv.name(), source()) {
            let len = owned.len();
            probe(owned, len);
        }
    }
});
