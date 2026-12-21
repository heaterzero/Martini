// SPDX-License-Identifier: GPL-3.0-or-later
//! Single-detile staging for one CPU-readable, depth-one top mip.
use larp_formats::texture::{Dimension, Layout};
use windows::Win32::Graphics::Direct3D12::D3D12_PLACED_SUBRESOURCE_FOOTPRINT;

pub(super) struct PreparedTopMip {
    image: Vec<u8>,
    offset: usize,
    row_bytes: usize,
    pitch: usize,
    upload_end: usize,
}

impl PreparedTopMip {
    /// Reject before touching upload memory. The input layout is the same one
    /// the legacy CPU image path would detile (including relocated slices).
    pub(super) fn new(
        layout: &Layout,
        tiled: &[u8],
        slice: u32,
        f: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        rows: u32,
        row_bytes: u64,
        footprint_len: u64,
        upload_len: u64,
    ) -> Option<Self> {
        let mip = layout.mips.first()?;
        if layout.desc.dimension != Dimension::Tex2d || layout.desc.samples != 1 || layout.thick
            || mip.depth != 1 || f.Footprint.Depth != 1 || rows == 0 || rows != mip.height
            || row_bytes != u64::from(mip.width) * u64::from(layout.desc.element_bytes)
            || row_bytes == 0 || row_bytes > u64::from(f.Footprint.RowPitch)
        {
            return None;
        }
        let last = u64::from(rows - 1).checked_mul(u64::from(f.Footprint.RowPitch))?.checked_add(row_bytes)?;
        let upload_end = f.Offset.checked_add(last)?;
        if last > footprint_len || upload_end > upload_len || usize::try_from(upload_end).ok()? > isize::MAX as usize {
            return None;
        }
        let size = usize::try_from(row_bytes.checked_mul(u64::from(rows))?).ok()?;
        if size > isize::MAX as usize { return None; }
        let row_bytes = usize::try_from(row_bytes).ok()?;
        let mut image = vec![0; size];
        layout.detile(tiled, 0, slice, &mut image, row_bytes, size).ok()?;
        Some(Self {
            image, offset: usize::try_from(f.Offset).ok()?, row_bytes,
            pitch: f.Footprint.RowPitch as usize, upload_end: usize::try_from(upload_end).ok()?,
        })
    }

    /// Writes active rows only. Do not read from CPU-write-combined upload
    /// memory, including padding. The original CPU image stays in normal RAM.
    ///
    /// SAFETY: the caller owns a live, writable upload allocation at `base`
    /// of at least the `upload_len` passed to `new`, disjoint from this image,
    /// with no concurrent CPU or GPU access to these rows.
    pub(super) unsafe fn write_upload(self, base: *mut u8) -> Vec<u8> {
        for (row, bytes) in self.image.chunks_exact(self.row_bytes).enumerate() {
            let at = self.offset + row * self.pitch;
            debug_assert!(at + bytes.len() <= self.upload_end);
            // SAFETY: new() validated the last active byte and the caller
            // supplies the original allocation; row pitch is at least width.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), base.add(at), bytes.len()) };
        }
        self.image
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_formats::texture::{Desc, Swizzle};
    use windows::Win32::Graphics::Direct3D12::D3D12_SUBRESOURCE_FOOTPRINT;

    fn fixture(block: u32, element_bytes: u32) -> (Layout, Vec<u8>, D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u64, u64) {
        let layout = Layout::new(&Desc {
            dimension: Dimension::Tex2d, width: 129, height: 117, depth: 2,
            mips: 5, element_bytes, block, samples: 1, swizzle: Swizzle::SW_64KB_S,
        }).unwrap();
        let mut tiled = vec![0; layout.size as usize];
        let m = &layout.mips[0];
        let row_bytes = (m.width * element_bytes) as usize;
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 512,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { RowPitch: row_bytes.next_multiple_of(256) as u32, Depth: 1, ..Default::default() },
        };
        let size = row_bytes * m.height as usize;
        let footprint_len = u64::from(footprint.Footprint.RowPitch) * u64::from(m.height - 1) + row_bytes as u64;
        for z in 0..2 {
            let input: Vec<_> = (0..size).map(|i| ((i * 17) ^ (i >> 5) ^ (z as usize * 91)) as u8).collect();
            layout.tile(&mut tiled, 0, z, &input, row_bytes, size).unwrap();
        }
        (layout, tiled, footprint, footprint_len, row_bytes as u64)
    }

    #[test]
    fn padded_odd_rgba_bc1_and_bc7_match_both_legacy_detiles() {
        for (block, elem) in [(1, 4), (4, 8), (4, 16)] {
            let (l, tiled, f, n, rb) = fixture(block, elem);
            let rows = l.mips[0].height;
            let pitch = f.Footprint.RowPitch as usize;
            for slice in 0..2 {
                let mut tight = vec![0; rb as usize * rows as usize];
                let len = tight.len();
                l.detile(&tiled, 0, slice, &mut tight, rb as usize, len).unwrap();
                let mut expected = vec![0xA5; (f.Offset + n + 35) as usize];
                let mut actual = expected.clone();
                l.detile(&tiled, 0, slice, &mut expected[f.Offset as usize..(f.Offset+n) as usize],
                          pitch, pitch * rows as usize).unwrap();
                let prepared = PreparedTopMip::new(&l, &tiled, slice, &f, rows, rb, n, actual.len() as u64).unwrap();
                let got = unsafe { prepared.write_upload(actual.as_mut_ptr()) };
                assert_eq!(tight, got);
                assert_eq!(expected, actual);
            }
        }
    }

    #[test]
    fn rejects_mismatches_short_inputs_and_address_overflow() {
        let (l, tiled, f, n, rb) = fixture(4, 16);
        let rows = l.mips[0].height;
        let size = f.Offset + n;
        assert!(PreparedTopMip::new(&l, &tiled, 0, &f, rows, rb, n, size).is_some());
        assert!(PreparedTopMip::new(&l, &tiled, 0, &f, rows, rb, n - 1, size).is_none());
        assert!(PreparedTopMip::new(&l, &tiled, 0, &f, rows, rb, n, size - 1).is_none());
        assert!(PreparedTopMip::new(&l, &tiled, 0, &f, rows - 1, rb, n, size).is_none());
        assert!(PreparedTopMip::new(&l, &tiled, 0, &f, rows, rb + 1, n, size).is_none());
        assert!(PreparedTopMip::new(&l, &tiled, 2, &f, rows, rb, n, size).is_none());
        assert!(PreparedTopMip::new(&l, &[], 0, &f, rows, rb, n, size).is_none());
        let overflow = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: u64::MAX, ..f };
        assert!(PreparedTopMip::new(&l, &tiled, 0, &overflow, rows, rb, n, u64::MAX).is_none());
        let multi = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Depth: 2, ..f.Footprint }, ..f };
        assert!(PreparedTopMip::new(&l, &tiled, 0, &multi, rows, rb, n, size).is_none());
    }
}
