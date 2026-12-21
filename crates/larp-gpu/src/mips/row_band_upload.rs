// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in eligible top-mip fast path. A slot stays immutable while any
//! published CpuImage reader holds it; only the final release makes it idle.
use super::*;
use std::{mem::MaybeUninit, sync::Mutex};

const BYTES: usize = 16 << 20;
type Slots = [Option<Arc<[u8]>>; 2];
static POOL: OnceLock<Mutex<Slots>> = OnceLock::new();
static WARM: OnceLock<()> = OnceLock::new();

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LARP_ROW_BAND_TOP_MIP").is_some_and(|v| v == "1")
        && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 8))
}

pub(super) fn warm_if_eligible(layout: &larp_formats::texture::Layout) {
    if !enabled() || !layout.can_detile_upload_rows() { return; }
    WARM.get_or_init(|| {
        let spawn = std::thread::Builder::new().name("larp-row-band-warm".into()).spawn(|| {
            let slots = std::array::from_fn(|_| {
                let mut bytes = Arc::<[u8]>::new_uninit_slice(BYTES);
                Arc::get_mut(&mut bytes).unwrap().fill(MaybeUninit::new(0));
                // SAFETY: fill initialized the complete unique allocation.
                Some(unsafe { bytes.assume_init() })
            });
            let _ = POOL.set(Mutex::new(slots));
        });
        if let Err(error) = spawn {
            tracing::warn!(%error, "row-band upload buffer prewarm unavailable; using ordinary detile");
        }
    });
}

struct Lease<'a> {
    pool: &'a Mutex<Slots>,
    index: usize,
    data: Option<Arc<[u8]>>,
}
impl<'a> Lease<'a> {
    fn take(pool: &'a Mutex<Slots>) -> Option<Self> {
        let mut slots = pool.try_lock().ok()?;
        let index = slots.iter_mut().position(|slot| slot.as_mut().is_some_and(|a| Arc::get_mut(a).is_some()))?;
        let data = slots[index].take();
        Some(Self { pool, index, data })
    }
    fn pixels(&mut self) -> &mut [u8] {
        Arc::get_mut(self.data.as_mut().expect("live slot")).expect("exclusive slot")
    }
    fn publish(&self) -> Arc<[u8]> {
        self.data.as_ref().expect("live slot").clone()
    }
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let mut slots = self.pool.lock().unwrap_or_else(|e| e.into_inner());
        debug_assert!(slots[self.index].is_none());
        slots[self.index] = self.data.take();
    }
}

/// The upload is only staging; its GPU publication stays with landed().
/// SAFETY: data points to the live exclusively reserved upload cut of
/// total bytes, bounds are checked here, and the caller has not queued it.
pub(super) unsafe fn stage(
    layout: &larp_formats::texture::Layout, tiled: &[u8], data: *mut u8, total: u64,
    f: D3D12_PLACED_SUBRESOURCE_FOOTPRINT, rows: u32, row_bytes: u64, footprint_len: u64,
) -> Option<CpuImage> {
    if !enabled() || !layout.can_detile_upload_rows() || rows != 2048 || row_bytes != 8192
        || f.Footprint.RowPitch != 8192 || f.Footprint.Depth != 1 || footprint_len < BYTES as u64
        || f.Offset.checked_add(BYTES as u64)? > total
        || f.Offset.checked_add(BYTES as u64)? > isize::MAX as u64
    {
        return None;
    }
    let mut lease = Lease::take(POOL.get()?)?;
    // SAFETY: the range was checked above and the caller owns the reserved
    // cut. The view is MaybeUninit because it is write-only mapped memory.
    let upload = unsafe {
        std::slice::from_raw_parts_mut(data.add(f.Offset as usize).cast::<MaybeUninit<u8>>(), BYTES)
    };
    if !layout.detile_upload_rows(tiled, lease.pixels(), |at, pixels| {
        upload[at..at+pixels.len()].write_copy_of_slice(pixels);
    }) {
        return None;
    }
    Some(CpuImage { bytes: lease.publish(), width: 2048, height: 2048, depth: 1, row_bytes: 8192, rows: 2048 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_does_not_reuse_published_images_until_readers_release_them() {
        let pool=Mutex::new([Some(Arc::from([0u8;4])),Some(Arc::from([2u8;4]))]);
        let mut first=Lease::take(&pool).unwrap();
        first.pixels()[0]=7;
        let keep=first.publish();
        drop(first);
        let mut second=Lease::take(&pool).unwrap();
        second.pixels()[0]=9;
        assert!(Lease::take(&pool).is_none());
        assert_eq!(&*keep,&[7,0,0,0]);
        drop(keep);
        let reused=Lease::take(&pool).unwrap();
        assert_eq!(&*reused.publish(), &[7,0,0,0]);
    }
}
