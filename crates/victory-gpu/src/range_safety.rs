//! Checked byte ranges for console resource views and shadow submissions.
/// Nonempty intersection of two valid half-open ranges (start, length).
pub(crate) fn intersect(base: u64, width: u64, address: u64, len: u64) -> Option<(u64, u64)> {
    let end = base.checked_add(width)?.min(address.checked_add(len)?);
    let start = base.max(address);
    (start < end).then(|| (start, end - start))
}

/// A nonempty guest view must fit its logical backing, not merely its padded host resource.
pub(crate) fn contains_span(base: u64, width: u64, address: u64, len: u64) -> bool {
    len != 0 && intersect(base, width, address, len) == Some((address, len))
}

/// Checked host descriptor index for the lighting stand-in. Direct tables
/// may not spill into dynamic slots; snapshot tables must stay in them.
/// Both the byte base and dword offset must name a 32-byte descriptor.
pub(crate) fn lighting_slot(base: u32, dword: u32, resident: u32, dynamic: u32, remapped: bool) -> Option<u32> {
    if !base.is_multiple_of(32) || !dword.is_multiple_of(8) { return None; }
    let first = base / 32;
    let index = first.checked_add(dword / 8)?;
    if remapped {
        (first >= resident && index < resident.checked_add(dynamic)?).then_some(index)
    } else {
        (index < resident).then_some(index)
    }
}

/// Last slot of a contiguous guest view table; reject unaligned starts and overflow.
pub(crate) fn descriptor_table_last(table: u64, heap: u64, count: u32) -> Option<u64> {
    if table.checked_sub(heap)? % 32 != 0 || count == 0 { return None; }
    let last = table.checked_add(u64::from(count - 1) * 32)?;
    last.checked_add(31)?;
    Some(last)
}

/// View byte range without wrapping element or address arithmetic.
pub(crate) fn view_span(base: u64, first: u64, count: u32, unit: u64) -> Option<(u64, u64)> {
    let start = base.checked_add(first.checked_mul(unit)?)?;
    let len = u64::from(count).checked_mul(unit)?;
    start.checked_add(len)?;
    Some((start, len))
}

/// Source span and expanded size for CPU rectangle expansion. The expanded
/// D3D12 vertex view must fit in a u32, even if host allocation could be larger.
pub(crate) fn rectangle_span(base: u64, size: u32, first: u32, count: u32, stride: u32) -> Option<(u64, u64, u32)> {
    if base == 0 || stride == 0 { return None; }
    let stride = u64::from(stride);
    let end = u64::from(first).checked_add(u64::from(count))?.checked_mul(stride)?;
    if end > u64::from(size) { return None; }
    let actual = (count / 3).checked_mul(3)?;
    let (from, bytes) = view_span(base, u64::from(first), actual, stride)?;
    let expanded = u32::try_from(bytes.checked_mul(2)?).ok()?;
    Some((from, bytes, expanded))
}

/// Index views need natural alignment, an understood element format, and a
/// draw range fully inside the declared view. Unknown formats fail closed.
pub(crate) fn index_span(address: u64, bytes: u32, first: u32, count: u32, format: u32) -> Option<(u64, u64)> {
    let unit = match format { 57 => 2, 42 => 4, _ => return None };
    if address == 0 || !address.is_multiple_of(unit) { return None; }
    let (start, len) = view_span(address, u64::from(first), count, unit)?;
    if start.checked_sub(address)?.checked_add(len)? > u64::from(bytes) { return None; }
    Some((start, len))
}

/// Base-level, single-plane SRV of scalar depth, not a stencil or array.
/// Words are in the console's D3D12 SRV layout (format already mapped).
pub(crate) fn lighting_depth_view(format: u32, dimension: u32, mip: u32, levels: u32, plane: u32) -> bool {
    matches!(format, 21 | 41 | 46) && dimension == 4 && mip == 0 && levels != 0 && plane == 0
}

/// The fallback assumes it can write the entire base-level 2D or 3D image.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lighting_image_view(format: u32, dimension: u32, mip: u32, plane_or_first: u32,
    slices: u32, expected_format: u32, volume: bool, depth: u32) -> bool {
    format == expected_format && mip == 0 && plane_or_first == 0 &&
        if volume { dimension == 8 && (slices == depth || slices == u32::MAX) }
        else { dimension == 4 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_ranges() {
        for (address, len, want) in [(90, 20, Some((100,10))), (110,20,Some((110,20))),
            (150,100,Some((150,50))), (200,1,None), (90,10,None), (110,0,None), (u64::MAX,2,None)] {
            assert_eq!(intersect(100,100,address,len),want);
        }
        assert_eq!(intersect(u64::MAX,2,0,1),None);
    }
    #[test]
    fn whole_logical_backing() {
        assert!(contains_span(100, 32, 100, 32));
        assert!(contains_span(100, 32, 120, 12));
        assert!(!contains_span(100, 32, 120, 13));
        assert!(!contains_span(100, 32, 99, 2));
        assert!(!contains_span(100, 32, 132, 0));
        assert!(!contains_span(u64::MAX - 3, 8, u64::MAX - 2, 1));
    }
    #[test]
    fn descriptor_table_spans() {
        assert_eq!(descriptor_table_last(96, 64, 3), Some(160));
        assert_eq!(descriptor_table_last(96, 64, 1), Some(96));
        assert_eq!(descriptor_table_last(95, 64, 1), None);
        assert_eq!(descriptor_table_last(32, 64, 1), None);
        assert_eq!(descriptor_table_last(96, 64, 0), None);
        assert_eq!(descriptor_table_last(u64::MAX - 31, 0, 2), None);
    }
    #[test]
    fn checked_view_ranges() {
        assert_eq!(view_span(100,3,5,4),Some((112,20)));
        assert_eq!(view_span(100,3,0,4),Some((112,0)));
        assert_eq!(view_span(0,u64::MAX,1,4),None);
        assert_eq!(view_span(u64::MAX,1,1,1),None);
        assert_eq!(view_span(u64::MAX,0,1,1),None);
        assert_eq!(view_span(0,0,2,u64::MAX),None);
    }
    #[test]
    fn lighting_slots_never_cross_pools() {
        assert_eq!(lighting_slot(32, 8, 3, 2, false), Some(2));
        assert_eq!(lighting_slot(32, 16, 3, 2, false), None);
        assert_eq!(lighting_slot(96, 0, 3, 2, false), None);
        assert_eq!(lighting_slot(96, 8, 3, 2, true), Some(4));
        assert_eq!(lighting_slot(96, 16, 3, 2, true), None);
        assert_eq!(lighting_slot(64, 8, 3, 2, true), None);
        assert_eq!(lighting_slot(1, 8, 3, 2, false), None);
        assert_eq!(lighting_slot(32, 1, 3, 2, false), None);
        assert_eq!(lighting_slot(u32::MAX, u32::MAX, 3, 2, false), None);
        assert_eq!(lighting_slot(96, 8, 3, u32::MAX, true), None);
    }
    #[test]
    fn rectangle_and_index_bounds() {
        assert_eq!(rectangle_span(100, 48, 0, 3, 16), Some((100, 48, 96)));
        assert_eq!(rectangle_span(100, 96, 3, 3, 16), Some((148, 48, 96)));
        assert_eq!(rectangle_span(100, 47, 0, 3, 16), None);
        assert_eq!(rectangle_span(u64::MAX - 1, 48, 0, 3, 16), None);
        assert_eq!(rectangle_span(100, u32::MAX, 0, 3, 1 << 30), None);
        assert_eq!(rectangle_span(100, 48, u32::MAX, 3, 16), None);
        assert_eq!(rectangle_span(100, 48, 0, 3, 0), None);
        assert_eq!(index_span(100, 24, 2, 4, 42), Some((108, 16)));
        assert_eq!(index_span(100, 23, 2, 4, 42), None);
        assert_eq!(index_span(101, 24, 2, 4, 42), None);
        assert_eq!(index_span(100, 24, 2, 4, 57), Some((104, 8)));
        assert_eq!(index_span(100, 24, 2, 4, 41), None);
        assert_eq!(index_span(u64::MAX - 3, 24, 0, 2, 42), None);
    }
    #[test]
    fn lighting_views_are_full_and_typed() {
        assert!(lighting_depth_view(41, 4, 0, 1, 0));
        assert!(!lighting_depth_view(22, 4, 0, 1, 0));
        assert!(!lighting_depth_view(41, 4, 1, 1, 0));
        assert!(!lighting_depth_view(41, 5, 0, 1, 0));
        assert!(!lighting_depth_view(41, 4, 0, 1, 1));
        assert!(lighting_image_view(26, 8, 0, 0, 32, 26, true, 32));
        assert!(lighting_image_view(26, 8, 0, 0, u32::MAX, 26, true, 32));
        assert!(!lighting_image_view(26, 8, 0, 1, 31, 26, true, 32));
        assert!(!lighting_image_view(26, 8, 0, 0, 31, 26, true, 32));
        assert!(!lighting_image_view(41, 4, 0, 0, 0, 42, false, 1));
    }
    #[test]
    fn exhaustive_small_intersections() {
        for b in 0..16 { for w in 0..16 { for a in 0..16 { for n in 0..16 {
            let expected: Vec<u64> = (a..a+n).filter(|x| (b..b+w).contains(x)).collect();
            let actual = intersect(b,w,a,n).map_or_else(Vec::new, |(s,l)| (s..s+l).collect());
            assert_eq!(actual, expected);
        }}}}
    }
}
