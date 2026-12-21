// SPDX-License-Identifier: MIT
//! Bounded, single-macro-row handoff for a narrow CPU-readable texture path.
use super::*;

impl Layout {
    /// Narrow scope of the hardware-prototyped RGBA case. All other shapes
    /// use the ordinary detiler, including volumes, tails and shifted mips.
    pub fn can_detile_upload_rows(&self) -> bool {
        let d = self.desc;
        d.dimension == Dimension::Tex2d
            && d.width == 2048 && d.height == 2048 && d.depth == 1 && d.samples == 1
            && d.block == 1 && d.element_bytes == 4 && d.swizzle == Swizzle::SW_64KB_S
            && self.slices == 1 && !self.thick
            && self.mips.first().is_some_and(|m| m.tail.is_none() && m.depth == 1)
            && self.addressable()
    }

    /// Decode top mip rows into ordinary CPU memory and hand finished bands
    /// to one write-only consumer. A deliberately narrow nonblocking
    /// admission rule: reserve the ordinary helper budget (one writer and
    /// two helpers plus the caller) or decline before modifying anything.
    /// The callback runs to completion and the scope joins before returning.
    pub fn detile_upload_rows(
        &self, tiled: &[u8], image: &mut [u8],
        mut upload: impl FnMut(usize, &[u8]) + Send,
    ) -> bool {
        if !self.can_detile_upload_rows() || tiled.len() < self.bytes_from(0) as usize
            || image.len() != 16 << 20
        {
            return false;
        }
        let helpers = Helpers::take(&DETILE_HELPERS_BUSY, 3);
        if helpers.0 != 3 { return false; }
        let band_bytes = self.block[1] as usize * 2048 * 4;
        let mut work: [Vec<(usize, &mut [u8])>; 3] = std::array::from_fn(|_| Vec::new());
        for (i, band) in image.chunks_mut(band_bytes).enumerate() {
            work[i % 3].push((i, band));
        }
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<(usize, &[u8])>(4);
            let writer = scope.spawn(move || {
                while let Ok((offset, pixels)) = rx.recv() {
                    upload(offset, pixels);
                }
            });
            let [owned, helper1, helper2] = work;
            let tx1 = tx.clone();
            let tx2 = tx.clone();
            scope.spawn(move || self.decode_upload_jobs(tiled, band_bytes, helper1, tx1));
            scope.spawn(move || self.decode_upload_jobs(tiled, band_bytes, helper2, tx2));
            self.decode_upload_jobs(tiled, band_bytes, owned, tx);
            writer.join().expect("upload writer panicked");
        });
        true
    }

    fn decode_upload_jobs<'band>(
        &self,
        tiled: &[u8],
        band_bytes: usize,
        jobs: Vec<(usize, &'band mut [u8])>,
        sender: std::sync::mpsc::SyncSender<(usize, &'band [u8])>,
    ) {
        for (i, dst) in jobs {
            self.decode_upload_band(tiled, i, dst);
            let finished: &'band [u8] = dst;
            sender.send((i * band_bytes, finished)).expect("upload writer stopped");
        }
    }

    // Keep the same macro-tile and swizzle-table primitives as walk().
    // Callers have established a single 2048 RGBA slice with no tail.
    fn decode_upload_band(&self, tiled: &[u8], band: usize, dst: &mut [u8]) {
        let m = &self.mips[0];
        let table = self.table.expect("supported tiled mode").0;
        let block_log2 = self.alignment.trailing_zeros();
        let block_bytes = self.alignment as usize;
        let bw = self.block[0] as usize;
        let bh = self.block[1] as usize;
        let blocks_per_row = (m.pitch >> self.block_log2[0]) as usize;
        let row_pitch = m.width as usize * 4;
        let tile_cols = (m.width as usize).div_ceil(bw);
        let tile_h = (m.height as usize - band * bh).min(bh);
        let tile_row_base = m.offset as usize + ((band * blocks_per_row) << block_log2);
        for bx in 0..tile_cols {
            let x = bx * bw;
            let block = BlockCopy {
                block_start: tile_row_base + (bx << block_log2),
                block_bytes, lin_base: x * 4, row_pitch, elem_bytes: 4,
                z_off: table.axes[2][0] as usize, table,
            };
            copy_block::<true>(tiled, dst, &block, (m.width as usize - x).min(bw), tile_h, block_log2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_band_kernel_matches_ordinary_top_mip() {
        let layout=Layout::new(&Desc { dimension: Dimension::Tex2d, width: 2048, height: 2048,
            depth: 1, mips: 5, element_bytes: 4, block: 1, samples: 1, swizzle: Swizzle::SW_64KB_S }).unwrap();
        assert!(layout.can_detile_upload_rows());
        let image: Vec<u8> = (0usize..(16<<20)).map(|i| (i.wrapping_mul(39) ^ (i>>8) ^ (i>>19)) as u8).collect();
        let mut tiled=vec![0; layout.size as usize];
        layout.tile(&mut tiled,0,0,&image,8192,image.len()).unwrap();
        let mut out=vec![0xA7;image.len()];
        assert!(!layout.detile_upload_rows(&[],&mut out,|_,_| panic!("invalid source was sent")));
        for (i, band) in out.chunks_mut(layout.lab_band_bytes_for_test()).enumerate() {
            layout.decode_upload_band(&tiled,i,band);
        }
        assert_eq!(out,image);
    }
    impl Layout {
        fn lab_band_bytes_for_test(&self)->usize {self.block[1] as usize * 8192}
    }
}
