// SPDX-License-Identifier: GPL-3.0-or-later
//! CPU-only experiment. Uses Martini's real Layout::detile, but models the
//! upload destination with ordinary RAM. No game, D3D12 device, or asset files.
//! The candidate never reads the upload destination: detile once into the
//! retained CPU image, then write its rows into the padded destination.
use larp_formats::texture::{Desc, Dimension, Error, Layout, Swizzle};
use std::{hint::black_box, time::Instant};

const GUARD: u8 = 0xd3;

#[derive(Clone, Copy)]
struct Footprint {
    offset: usize,
    rows: usize,
    row_bytes: usize,
    pitch: usize,
    depth: u32,
}

impl Footprint {
    fn bounds(self) -> Option<(usize, usize)> {
        if self.rows == 0 || self.row_bytes == 0 || self.pitch < self.row_bytes || self.depth != 1 {
            return None;
        }
        let last = (self.rows - 1).checked_mul(self.pitch)?.checked_add(self.row_bytes)?;
        Some((self.offset, self.offset.checked_add(last)?))
    }
}

fn once(layout: &Layout, source: &[u8], slice: u32, upload: &mut [u8], f: Footprint)
    -> Result<Vec<u8>, Error>
{
    let m = layout.mips.first().ok_or(Error::Invalid)?;
    let row = (m.width as usize).checked_mul(layout.desc.element_bytes as usize).ok_or(Error::TooSmall)?;
    if layout.desc.dimension != Dimension::Tex2d || layout.desc.samples != 1
        || m.depth != 1 || f.rows != m.height as usize || f.row_bytes != row
    {
        return Err(Error::Unsupported);
    }
    let (a, b) = f.bounds().ok_or(Error::TooSmall)?;
    let dst = upload.get_mut(a..b).ok_or(Error::TooSmall)?;
    let len = f.rows.checked_mul(row).ok_or(Error::TooSmall)?;
    let mut image = vec![0; len];
    layout.detile(source, 0, slice, &mut image, row, len)?;
    for (from, to) in image.chunks_exact(row).zip(dst.chunks_mut(f.pitch)) {
        to[..row].copy_from_slice(from);
    }
    Ok(image)
}

// Model the existing per-piece upload detile followed by a separate tight
// CPU detile. Reuse upload storage equally in both variants; include the CPU
// image's allocation and release in both measurements.
fn twice(layout: &Layout, source: &[u8], slice: u32, upload: &mut [u8], f: Footprint)
    -> Result<Vec<u8>, Error>
{
    let (a, b) = f.bounds().ok_or(Error::TooSmall)?;
    let len = f.rows.checked_mul(f.row_bytes).ok_or(Error::TooSmall)?;
    let pitch_len = f.pitch.checked_mul(f.rows).ok_or(Error::TooSmall)?;
    layout.detile(source, 0, slice, upload.get_mut(a..b).ok_or(Error::TooSmall)?, f.pitch, pitch_len)?;
    let mut image = vec![0; len];
    layout.detile(source, 0, slice, &mut image, f.row_bytes, len)?;
    Ok(image)
}

struct Fixture {
    layout: Layout,
    data: Vec<u8>,
    base: Footprint,
}
fn make(width: u32, height: u32, block: u32, element_bytes: u32, slices: u32, mips: u32, swizzle: Swizzle)
    -> Fixture
{
    let layout = Layout::new(&Desc { dimension: Dimension::Tex2d, width, height, depth: slices,
        mips, element_bytes, block, samples: 1, swizzle }).unwrap();
    let m = &layout.mips[0];
    let row_bytes = m.width as usize * element_bytes as usize;
    let rows = m.height as usize;
    let base = Footprint { offset: 512, rows, row_bytes, pitch: row_bytes.next_multiple_of(256), depth: 1 };
    let mut data = vec![0; layout.size as usize];
    for slice in 0..slices {
        let linear = known_image(row_bytes * rows, slice);
        layout.tile(&mut data, 0, slice, &linear, row_bytes, linear.len()).unwrap();
    }
    Fixture { layout, data, base }
}

fn known_image(len: usize, slice: u32) -> Vec<u8> {
    (0..len).map(|i| {
        let i = i as u64;
        (i.wrapping_mul(137) ^ (i >> 11) ^ (i >> 3) ^ (u64::from(slice) * 43)) as u8
    }).collect()
}

fn verify(fx: &Fixture, slice: u32, f: Footprint) {
    let (_, end) = f.bounds().unwrap();
    let mut a = vec![GUARD; end + 73];
    let mut b = a.clone();
    let old = twice(&fx.layout, &fx.data, slice, &mut a, f).unwrap();
    let new = once(&fx.layout, &fx.data, slice, &mut b, f).unwrap();
    assert_eq!(old, new);
    assert_eq!(new, known_image(f.row_bytes * f.rows, slice));
    assert_eq!(a, b);
    assert!(b[..f.offset].iter().all(|&x| x == GUARD));
    assert!(b[end..].iter().all(|&x| x == GUARD));
    for y in 0..f.rows-1 {
        let start = f.offset + y * f.pitch + f.row_bytes;
        assert!(b[start..f.offset + (y+1)*f.pitch].iter().all(|&x| x == GUARD));
    }
    // The last meaningful byte must be sufficient; no final row padding needed.
    assert_eq!(once(&fx.layout, &fx.data, slice, &mut b[..end], f).unwrap(), new);
}

fn check_parity() {
    let rgba = make(255, 131, 1, 4, 1, 5, Swizzle::SW_64KB_S);
    verify(&rgba, 0, rgba.base);
    let bc1 = make(129, 117, 4, 8, 3, 5, Swizzle::SW_64KB_S);
    for slice in 0..3 {
        verify(&bc1, slice, Footprint { offset: 1024 + slice as usize * 512, ..bc1.base });
    }
    let bc7 = make(257, 193, 4, 16, 1, 5, Swizzle::SW_64KB_S);
    verify(&bc7, 0, bc7.base);
    let linear = make(256, 37, 1, 4, 1, 1, Swizzle::LINEAR);
    verify(&linear, 0, linear.base);
    let tiny = make(1, 1, 1, 1, 1, 1, Swizzle::SW_64KB_S);
    verify(&tiny, 0, tiny.base);
}

fn check_rejections() {
    let fx = make(129, 97, 1, 4, 1, 1, Swizzle::SW_64KB_S);
    let f = fx.base;
    let (_, end) = f.bounds().unwrap();
    let mut dst = vec![GUARD; end];
    for bad in [Footprint { row_bytes: f.row_bytes - 1, ..f },
                Footprint { rows: f.rows - 1, ..f },
                Footprint { pitch: f.row_bytes - 1, ..f },
                Footprint { depth: 2, ..f },
                Footprint { offset: usize::MAX, ..f }] {
        assert!(once(&fx.layout, &fx.data, 0, &mut dst, bad).is_err());
    }
    assert!(once(&fx.layout, &fx.data, 0, &mut dst[..end-1], f).is_err());
    assert!(once(&fx.layout, &[], 0, &mut dst, f).is_err());
    assert!(once(&fx.layout, &fx.data, 1, &mut dst, f).is_err());
    let d3 = Layout::new(&Desc { dimension: Dimension::Tex3d, depth: 2, ..fx.layout.desc }).unwrap();
    assert!(once(&d3, &fx.data, 0, &mut dst, f).is_err());
    let msaa = Layout::new(&Desc { samples: 2, ..fx.layout.desc }).unwrap();
    assert!(once(&msaa, &fx.data, 0, &mut dst, f).is_err());
    assert!(dst.iter().all(|&b| b == GUARD), "invalid inputs must not touch upload memory");
}

#[test]
fn exact_bytes_odd_block_compressed_and_array_rows() { check_parity(); }
#[test]
fn unsupported_and_short_inputs_leave_upload_untouched() { check_rejections(); }

fn batch(fixtures: &[Fixture], uploads: &mut [Vec<u8>], candidate: bool) {
    let operation = if candidate { once } else { twice };
    for (fx, dst) in fixtures.iter().zip(uploads) {
        let result = operation(&fx.layout, black_box(&fx.data), 0, dst, fx.base).unwrap();
        black_box(result);
        black_box(dst);
    }
}

fn median(mut x: [f64; 9]) -> f64 {
    x.sort_by(f64::total_cmp);
    x[4]
}

type Params = (u32, u32, u32, u32, usize);
fn main() {
    check_parity();
    check_rejections();
    println!("Parity: 7 valid cases, 10 rejected cases; tight image, upload bytes and guards checked.");
    println!("Actual Martini Layout::detile. Warm synthetic inputs, ordinary CPU RAM (not a D3D12 upload heap).");
    println!("Median of 9 alternating samples in milliseconds per modeled batch; allocation and copy included.");
    println!("{:<18} {:>6} {:>11} {:>11} {:>11} {:>7}", "case", "batch", "two-pass", "one-pass", "saved ms", "wins");
    let profiles: [(&str, Params); 5] = [
        ("RGBA 63x59", (63, 59, 1, 4, 48)),
        ("RGBA 511x317", (511, 317, 1, 4, 12)),
        ("RGBA 2048x2048", (2048, 2048, 1, 4, 2)),
        ("BC1 1021x773", (1021, 773, 4, 8, 12)),
        ("BC7 2045x1533", (2045, 1533, 4, 16, 4)),
    ];
    for (name, (w, h, block, elem, n)) in profiles {
        let fixtures: Vec<_> = (0..n).map(|_| make(w, h, block, elem, 1, 5, Swizzle::SW_64KB_S)).collect();
        let mut uploads: Vec<_> = fixtures.iter().map(|fx| vec![GUARD; fx.base.bounds().unwrap().1]).collect();
        let cycles = if w > 1000 { 3 } else { 12 };
        let mut old = [0.0; 9];
        let mut new = [0.0; 9];
        batch(&fixtures, &mut uploads, false);
        batch(&fixtures, &mut uploads, true);
        for i in 0..9 {
            for candidate in [i % 2 == 1, i % 2 == 0] {
                let start = Instant::now();
                for _ in 0..cycles {
                    batch(&fixtures, &mut uploads, candidate);
                }
                let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(cycles);
                if candidate { new[i] = ms } else { old[i] = ms }
            }
        }
        let savings: [f64; 9] = std::array::from_fn(|i| old[i] - new[i]);
        let wins = savings.iter().filter(|&&v| v > 0.0).count();
        println!("{name:<18} {n:>6} {:>11.3} {:>11.3} {:>11.3} {wins:>4}/9",
                 median(old), median(new), median(savings));
    }
}
