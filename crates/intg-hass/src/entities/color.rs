// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! Conversion of colours to hue and saturation.
//!
//! Converted from <https://github.com/home-assistant/core/blob/dev/homeassistant/util/color.py>,
//! Apache-2.0 license. The calculation is the one of the released driver, with the same precision.

/// The hue from 0 to 360 and the saturation from 0 to 100 of an xy colour at full brightness.
// Converted to Rust from Python from Obj-C, original source from:
// https://github.com/PhilipsHue/PhilipsHueSDK-iOS-OSX/blob/00187a3/ApplicationDesignNotes/RGB%20to%20xy%20Color%20conversion.md
#[allow(clippy::many_single_char_names)]
pub(super) fn xy_to_hs(vx: f32, vy: f32) -> (f32, f32) {
    let vy = if vy == 0.0 { 0.000_000_000_01 } else { vy };
    // The brightness, Y, is 1.
    let x = (1.0 / vy) * vx;
    let z = (1.0 / vy) * (1.0 - vx - vy);

    // Convert to RGB using Wide RGB D65 conversion.
    let r = x * 1.656_492 - 0.354_851 - z * 0.255_038;
    let g = -x * 0.707_196 + 1.655_397 + z * 0.036_152;
    let b = x * 0.051_713 - 0.121_364 + z * 1.011_53;

    // Apply the reverse gamma correction, and bring negative components to zero.
    let corrected = [r, g, b].map(|c| {
        let c = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            (1.0 + 0.055) * c.powf(1.0 / 2.4) - 0.055
        };
        c.max(0.0)
    });
    // If one component is greater than 1, weight the components by that value.
    let max = corrected.into_iter().fold(1.0, f32::max);
    let [r, g, b] = corrected.map(|c| (c / max * 255.0).trunc());
    rgb_to_hs(r, g, b)
}

/// The hue from 0 to 360 and the saturation from 0 to 100 of a colour with components up to 255.
// From: https://github.com/python/cpython/blob/3.12/Lib/colorsys.py
#[allow(clippy::many_single_char_names, clippy::float_cmp)]
pub(super) fn rgb_to_hs(r: f32, g: f32, b: f32) -> (f32, f32) {
    let [r, g, b] = [r, g, b].map(|c| c / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if min == max {
        return (0.0, 0.0);
    }
    let range = max - min;
    let [rc, gc, bc] = [r, g, b].map(|c| (max - c) / range);
    let sector = if r == max {
        bc - gc
    } else if g == max {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    let round = |value: f32| (value * 1000.0).round() / 1000.0;
    let hue = (sector / 6.0).rem_euclid(1.0);
    (round(hue * 360.0), round(range / max * 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values of the released driver, which has them from Home Assistant.
    #[test]
    fn colours_are_converted_as_home_assistant_does() {
        for ((x, y), expected) in [
            ((1.0, 1.0), (47.294, 100.0)),
            ((0.35, 0.35), (38.182, 12.941)),
            ((1.0, 0.0), (345.882, 100.0)),
            ((0.0, 1.0), (120.0, 100.0)),
            ((0.0, 0.0), (225.176, 100.0)),
        ] {
            assert_eq!(xy_to_hs(x, y), expected, "{x} {y}");
        }
        for ((r, g, b), expected) in [
            ((0.0, 0.0, 0.0), (0.0, 0.0)),
            ((255.0, 255.0, 255.0), (0.0, 0.0)),
            ((0.0, 0.0, 255.0), (240.0, 100.0)),
            ((0.0, 255.0, 0.0), (120.0, 100.0)),
            ((255.0, 0.0, 0.0), (0.0, 100.0)),
        ] {
            assert_eq!(rgb_to_hs(r, g, b), expected, "{r} {g} {b}");
        }
    }
}
