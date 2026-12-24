//! The window region of the collapsed dock strip: which pixels of the strip's window exist.
//!
//! The strip's window is opaque, so whatever the drawn tab does not cover shows as a solid
//! block behind its rounded corners (owner bug: "the black rectangular box"). Windows cuts a
//! window to a region (`SetWindowRgn`) on Windows 10 and 11 alike, so the strip's window is cut
//! to the shape of the tab: a rounded rectangle that overhangs the screen side by its radius,
//! which leaves the two inner corners round and the screen side straight. The UI draws the same
//! shape (`dock-handle.slint`).
//!
//! A pixel belongs to the region when its centre is inside that shape: the pixels the drawn,
//! anti-aliased corner covers by half or more. Portable and unit-tested; the calls are in
//! `windows::strip_region` (unverified on Windows).

/// The tab's corner radius in logical pixels (`Radius.sm` in the UI).
pub const RADIUS_LOGICAL: f32 = 4.0;

/// The strip is docked to the left screen edge (Settings' order, as the UI's `dock-edge`).
pub const EDGE_LEFT: u8 = 1;
/// Docked to the right edge.
pub const EDGE_RIGHT: u8 = 2;
/// Docked to the top edge.
pub const EDGE_TOP: u8 = 3;
/// Docked to the bottom edge.
pub const EDGE_BOTTOM: u8 = 4;

/// A rectangle of window pixels, `right` and `bottom` exclusive (as a Win32 `RECT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    /// First column.
    pub left: i32,
    /// First row.
    pub top: i32,
    /// One past the last column.
    pub right: i32,
    /// One past the last row.
    pub bottom: i32,
}

/// The corner radius in physical pixels on a window at `dpi` (96 is 100 %).
#[must_use]
pub fn radius_px(dpi: u32) -> f32 {
    // A DPI is at most a few hundred: exact in an f32.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window size or DPI is far below 2^24"
    )]
    let scale = dpi.max(96) as f32 / 96.0;
    RADIUS_LOGICAL * scale
}

/// The region of a strip window `width` x `height` physical pixels docked to `edge`, its inner
/// corners rounded by `radius` physical pixels: rows of equal extent joined into bands, top to
/// bottom, never overlapping. The whole window (one band) for an unknown edge or no radius;
/// empty for an empty window.
#[must_use]
pub fn strip_bands(width: u32, height: u32, edge: u8, radius: f32) -> Vec<Band> {
    let (Ok(w), Ok(h)) = (i32::try_from(width), i32::try_from(height)) else {
        return Vec::new();
    };
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let whole = vec![Band {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    }];
    if !(EDGE_LEFT..=EDGE_BOTTOM).contains(&edge) || !radius.is_finite() || radius <= 0.0 {
        return whole;
    }
    // Window sizes are far below 2^24: exact in an f32.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window size or DPI is far below 2^24"
    )]
    let (wf, hf) = (w as f32, h as f32);
    let vertical = edge <= EDGE_RIGHT;
    // Never more than the strip is thick, nor than half its length.
    let (across, along) = if vertical { (wf, hf) } else { (hf, wf) };
    let r = radius.min(across).min(along / 2.0);
    // The tab: the window, pushed out by `r` beyond the screen side.
    let (mut x0, mut y0, mut x1, mut y1) = (0.0, 0.0, wf, hf);
    match edge {
        EDGE_LEFT => x0 -= r,
        EDGE_RIGHT => x1 += r,
        EDGE_TOP => y0 -= r,
        _ => y1 += r,
    }
    let mut bands: Vec<Band> = Vec::new();
    for y in 0..h {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window size or DPI is far below 2^24"
        )]
        let cy = y as f32 + 0.5;
        let dy = if cy < y0 + r {
            y0 + r - cy
        } else if cy > y1 - r {
            cy - (y1 - r)
        } else {
            0.0
        };
        // How far the rounded corner pulls this row in from each side of the tab.
        let inset = r - (r * r - dy * dy).max(0.0).sqrt();
        // Pixel x is in when its centre x + 0.5 lies in [x0 + inset, x1 - inset].
        #[expect(
            clippy::cast_possible_truncation,
            reason = "clamped to the window width right after"
        )]
        let left = ((x0 + inset - 0.5).ceil() as i32).clamp(0, w);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "clamped to the window width right after"
        )]
        let right = ((x1 - inset - 0.5).floor() as i32 + 1).clamp(0, w);
        if right <= left {
            continue;
        }
        match bands.last_mut() {
            Some(last) if last.left == left && last.right == right && last.bottom == y => {
                last.bottom = y + 1;
            }
            _ => bands.push(Band {
                left,
                top: y,
                right,
                bottom: y + 1,
            }),
        }
    }
    bands
}

/// Whether the pixel (`x`, `y`) is in the region `bands`.
#[must_use]
pub fn covers(bands: &[Band], x: i32, y: i32) -> bool {
    bands
        .iter()
        .any(|b| (b.left..b.right).contains(&x) && (b.top..b.bottom).contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The columns of row `y` that are in the region.
    fn row(bands: &[Band], width: i32, y: i32) -> Vec<i32> {
        (0..width).filter(|&x| covers(bands, x, y)).collect()
    }

    #[test]
    fn a_right_strip_rounds_its_two_left_corners_only() {
        // 6 x 160 at 100 %: radius 4. The corner cuts 2 pixels off the first row, 1 off the second.
        let b = strip_bands(6, 160, EDGE_RIGHT, 4.0);
        assert_eq!(row(&b, 6, 0), [2, 3, 4, 5]);
        assert_eq!(row(&b, 6, 1), [1, 2, 3, 4, 5]);
        for y in 2..158 {
            assert_eq!(row(&b, 6, y), [0, 1, 2, 3, 4, 5], "row {y}");
        }
        assert_eq!(row(&b, 6, 158), [1, 2, 3, 4, 5]);
        assert_eq!(row(&b, 6, 159), [2, 3, 4, 5]);
    }

    #[test]
    fn a_left_strip_mirrors_the_right_one() {
        let right = strip_bands(6, 160, EDGE_RIGHT, 4.0);
        let left = strip_bands(6, 160, EDGE_LEFT, 4.0);
        for y in 0..160 {
            for x in 0..6 {
                assert_eq!(covers(&left, x, y), covers(&right, 5 - x, y), "({x}, {y})");
            }
        }
        assert_eq!(row(&left, 6, 0), [0, 1, 2, 3]);
    }

    #[test]
    fn a_top_strip_rounds_its_two_bottom_corners_and_a_bottom_strip_its_top_ones() {
        let top = strip_bands(160, 6, EDGE_TOP, 4.0);
        // The screen side (row 0) is whole; the last row loses 2 pixels at each end.
        assert_eq!(row(&top, 160, 0).len(), 160);
        assert_eq!(row(&top, 160, 3).len(), 160);
        assert_eq!(row(&top, 160, 4), (1..159).collect::<Vec<_>>());
        assert_eq!(row(&top, 160, 5), (2..158).collect::<Vec<_>>());
        let bottom = strip_bands(160, 6, EDGE_BOTTOM, 4.0);
        for y in 0..6 {
            assert_eq!(row(&bottom, 160, y), row(&top, 160, 5 - y), "row {y}");
        }
    }

    #[test]
    fn bands_run_top_to_bottom_without_gaps_or_overlap() {
        for (w, h, edge) in [
            (6, 160, 1),
            (6, 160, 2),
            (160, 6, 3),
            (160, 6, 4),
            (9, 700, 2),
        ] {
            for radius in [4.0, 5.0, 6.0, 7.0, 8.0, 9.0] {
                let b = strip_bands(w, h, edge, radius);
                assert_eq!(b[0].top, 0);
                assert_eq!(b[b.len() - 1].bottom, i32::try_from(h).unwrap());
                for pair in b.windows(2) {
                    assert_eq!(
                        pair[0].bottom, pair[1].top,
                        "{w}x{h} edge {edge} r {radius}"
                    );
                }
                for band in &b {
                    assert!(band.left < band.right && band.top < band.bottom);
                }
            }
        }
    }

    #[test]
    fn the_radius_grows_with_the_dpi() {
        assert!((radius_px(96) - 4.0).abs() < f32::EPSILON);
        assert!((radius_px(120) - 5.0).abs() < f32::EPSILON);
        assert!((radius_px(144) - 6.0).abs() < f32::EPSILON);
        assert!((radius_px(192) - 8.0).abs() < f32::EPSILON);
        assert!((radius_px(0) - 4.0).abs() < f32::EPSILON, "no DPI: 100 %");
        // 200 %: a 12 x 320 strip, radius 8. The first row keeps the pixels whose centre is
        // within the arc: 8 - sqrt(64 - 7.5^2) = 5.22, so columns 5 and up.
        let b = strip_bands(12, 320, EDGE_RIGHT, radius_px(192));
        assert_eq!(row(&b, 12, 0), (5..12).collect::<Vec<_>>());
    }

    #[test]
    fn the_radius_never_exceeds_the_strip() {
        // A 1px-thick strip (the clamp in `frame::handle_rect`) keeps every row non-empty.
        let b = strip_bands(1, 40, EDGE_RIGHT, 4.0);
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].top, b[0].bottom), (0, 40));
        // A strip shorter than two radii is rounded by half its length.
        let b = strip_bands(6, 4, EDGE_RIGHT, 4.0);
        assert_eq!(b[0].top, 0);
        assert_eq!(b[b.len() - 1].bottom, 4);
    }

    #[test]
    fn an_unknown_edge_or_no_radius_is_the_whole_window() {
        let whole = [Band {
            left: 0,
            top: 0,
            right: 6,
            bottom: 160,
        }];
        assert_eq!(strip_bands(6, 160, 0, 4.0), whole);
        assert_eq!(strip_bands(6, 160, 5, 4.0), whole);
        assert_eq!(strip_bands(6, 160, EDGE_RIGHT, 0.0), whole);
        assert_eq!(strip_bands(6, 160, EDGE_RIGHT, f32::NAN), whole);
        assert_eq!(strip_bands(0, 160, EDGE_RIGHT, 4.0).len(), 0);
        assert_eq!(strip_bands(6, 0, EDGE_RIGHT, 4.0).len(), 0);
    }
}
