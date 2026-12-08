//! PC CPU-overlay cache storage follows the portrait readback's row order.
//! This preserves the existing rotation and blending, while writing adjacent
//! destination pixels instead of jumping a whole framebuffer row per pixel.

pub(crate) struct CachedCard {
    pub width: u32,
    pub height: u32,
    pub first_center: f32,
    pub(super) pixels: Vec<u8>,
}

impl CachedCard {
    pub fn new(width: u32, height: u32, first_center: f32, landscape: &[u8]) -> Self {
        assert_eq!(landscape.len(), width as usize * height as usize * 4);
        let mut pixels = vec![0; landscape.len()];
        for x in 0..width as usize {
            for y in 0..height as usize {
                let from = (y * width as usize + x) * 4;
                let to = (x * height as usize + y) * 4;
                pixels[to..to + 4].copy_from_slice(&landscape[from..from + 4]);
            }
        }
        Self { width, height, first_center, pixels }
    }

    /// Draw in output-pixel coordinates on a GL readback that will be
    /// presented without rotation. GL stores its bottom row first.
    /// `flipped` reverses both raw axes (PortraitUpsideDown) relative to the
    /// upright baseline.
    pub fn composite_upright(
        &self,
        frame: &mut [u8],
        raw: (u32, u32),
        viewport: (u32, u32),
        origin: (u32, u32),
        scale: f32,
        opacity: f32,
        flipped: bool,
    ) {
        let (raw_width, raw_height) = raw;
        let (view_width, view_height) = viewport;
        if frame.len() != raw_width as usize * raw_height as usize * 4
            || raw_width == 0 || raw_height == 0 || view_width == 0 || view_height == 0
            || !scale.is_finite() || scale <= 0.0
        {
            return;
        }
        let (left, top) = (origin.0 as f32, origin.1 as f32);
        let scale_x = raw_width as f32 / view_width as f32;
        let scale_y = raw_height as f32 / view_height as f32;
        let first_x = (left * scale_x).floor() as u32;
        let first_y = (top * scale_y).floor() as u32;
        let last_x = (((left + self.width as f32 * scale) * scale_x).ceil() as u32).min(raw_width);
        let last_y = (((top + self.height as f32 * scale) * scale_y).ceil() as u32).min(raw_height);
        for y in first_y..last_y {
            let source_y = ((((y as f32 + 0.5) / scale_y) - top) / scale).floor();
            if source_y < 0.0 || source_y >= self.height as f32 {
                continue;
            }
            let row = if flipped {
                y as usize * raw_width as usize
            } else {
                (raw_height - 1 - y) as usize * raw_width as usize
            };
            for x in first_x..last_x {
                let source_x = ((((x as f32 + 0.5) / scale_x) - left) / scale).floor();
                if source_x < 0.0 || source_x >= self.width as f32 {
                    continue;
                }
                let from = (source_x as usize * self.height as usize + source_y as usize) * 4;
                let col = if flipped { (raw_width - 1 - x) as usize } else { x as usize };
                let to = (row + col) * 4;
                let alpha = (self.pixels[from + 3] as f32 / 255.0 * opacity).clamp(0.0, 1.0);
                for channel in 0..3 {
                    frame[to + channel] = (self.pixels[from + channel] as f32 * alpha
                        + frame[to + channel] as f32 * (1.0 - alpha)).round() as u8;
                }
                frame[to + 3] = 255;
            }
        }
    }

    /// Draw a card transposed into the raw readback. This is the accepted
    /// LandscapeRight baseline; `flipped` reverses both raw axes for
    /// LandscapeLeft so the card lands upright on the physical screen.
    pub fn composite(&self, frame: &mut [u8], raw_w: u32, raw_h: u32, left: u32, top: u32, scale: f32, opacity: f32, flipped: bool) {
        if frame.len() != raw_w as usize * raw_h as usize * 4 || !(scale > 0.0) { return; }
        if scale == 1.0 && opacity == 1.0 && !flipped {

    pub fn composite(&self, frame: &mut [u8], raw_w: u32, raw_h: u32, left: u32, top: u32, scale: f32, opacity: f32, reverse_axes: bool) {
        if frame.len() != raw_w as usize * raw_h as usize * 4 || !(scale > 0.0) { return; }
        if scale == 1.0 && opacity == 1.0 && !reverse_axes {
            // With byte alpha and opacity=1 the exact result has denominator
            // 255 (never a half-integer). Integer rounding therefore matches
            // the old floating-point blend while avoiding three round() calls
            // and pixel-coordinate divisions for every destination pixel.
            let columns = self.width.min(raw_h.saturating_sub(left));
            let rows = self.height.min(raw_w.saturating_sub(top));
            for x in 0..columns as usize {
                let from = x * self.height as usize * 4;
                let to = ((left as usize + x) * raw_w as usize + top as usize) * 4;
                for (src, dst) in self.pixels[from..from + rows as usize * 4].chunks_exact(4)
                    .zip(frame[to..to + rows as usize * 4].chunks_exact_mut(4)) {
                    let a = src[3] as u32;
                    let inverse = 255 - a;
                    for c in 0..3 { dst[c] = ((src[c] as u32 * a + dst[c] as u32 * inverse + 127) / 255) as u8; }
                    dst[3] = 255;
                }
            }
            return;
        }
        let dw = (self.width as f32 * scale).max(1.0) as u32;
        let dh = (self.height as f32 * scale).max(1.0) as u32;
        for x in 0..dw.min(raw_h.saturating_sub(left)) {
            let sx = (x as f32 / scale) as u32;
            if sx >= self.width { continue; }
            let row = left + x;
            let raw_y = if reverse_axes { raw_h - 1 - row } else { row };
            for y in 0..dh.min(raw_w.saturating_sub(top)) {
                let sy = (y as f32 / scale) as u32;
                if sy >= self.height { continue; }
                let column = top + y;
                let raw_x = if reverse_axes { raw_w - 1 - column } else { column };
                let from = ((sx * self.height + sy) * 4) as usize;
                let to = ((raw_y * raw_w + raw_x) * 4) as usize;
                let a = (self.pixels[from + 3] as f32 / 255.0 * opacity).clamp(0.0, 1.0);
                for c in 0..3 {
                    frame[to + c] = (self.pixels[from + c] as f32 * a + frame[to + c] as f32 * (1.0 - a)).round() as u8;
                }
                frame[to + 3] = 255;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upright_card_uses_viewport_scale_and_bottom_up_readback() {
        let pixels = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255];
        let card = CachedCard::new(2, 2, 0.0, &pixels);
        let mut frame = [0; 4 * 2 * 4];
        card.composite_upright(&mut frame, (4, 2), (8, 2), (2, 0), 1.0, 1.0, false);
        assert_eq!(&frame[4..8], &[255, 255, 0, 255]);
        assert_eq!(&frame[20..24], &[0, 255, 0, 255]);
        assert_eq!(frame.iter().filter(|&&value| value != 0).count(), 5);
    }
    #[test]
    fn asymmetric_corners_follow_orientation_mapping() {
        // 2x2 card: red(0,0), green(1,0), blue(0,1), yellow(1,1).
        let pixels = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255];
        let card = CachedCard::new(2, 2, 0.0, &pixels);
        let reverse = |f: &[u8]| {
            let mut out = [0u8; 16];
            for y in 0..2 {
                for x in 0..2 {
                    let from = ((1 - y) * 2 + (1 - x)) * 4;
                    let to = (y * 2 + x) * 4;
                    out[to..to + 4].copy_from_slice(&f[from..from + 4]);
                }
            }
            out
        };
        let mut right = [0u8; 16];
        card.composite(&mut right, 2, 2, 0, 0, 1.0, 1.0, false);
        let mut left = [0u8; 16];
        card.composite(&mut left, 2, 2, 0, 0, 1.0, 1.0, true);
        assert_eq!(left, reverse(&right));
        let mut upright = [0u8; 16];
        card.composite_upright(&mut upright, (2, 2), (2, 2), (0, 0), 1.0, 1.0, false);
        let mut upside = [0u8; 16];
        card.composite_upright(&mut upside, (2, 2), (2, 2), (0, 0), 1.0, 1.0, true);
        assert_eq!(upside, reverse(&upright));
    }
    fn reference(frame: &mut [u8], rw: u32, rh: u32, image: &[u8], w: u32, h: u32, left: u32, top: u32, scale: f32, opacity: f32) {
        for y in 0..(h as f32 * scale).max(1.0) as u32 {
            for x in 0..(w as f32 * scale).max(1.0) as u32 {
                let (sx, sy) = ((x as f32 / scale) as u32, (y as f32 / scale) as u32);
                if sx >= w || sy >= h || top + y >= rw || left + x >= rh { continue; }
                let from = ((sy * w + sx) * 4) as usize;
                let to = (((left + x) * rw + top + y) * 4) as usize;
                let a = (image[from + 3] as f32 / 255.0 * opacity).clamp(0.0, 1.0);
                for c in 0..3 { frame[to+c] = (image[from+c] as f32*a + frame[to+c] as f32*(1.0-a)).round() as u8; }
                frame[to+3] = 255;
            }
        }
    }
    #[test]
    fn preserves_rotation_alpha_clipping_and_downscale_byte_exactly() {
        let image: Vec<u8> = (0..13*7*4).map(|i| ((i*37+19)%256) as u8).collect();
        let card = CachedCard::new(13,7,2.5,&image);
        assert_eq!(card.first_center,2.5);
        for scale in [0.37,0.75,1.0] {
            for opacity in [0.0,0.35,1.0] {
                for (left,top) in [(0,0),(2,3),(19,15)] {
                    let mut expected: Vec<u8> = (0..20*21*4).map(|i| ((i*13)%256) as u8).collect();
                    let mut actual = expected.clone();
                    reference(&mut expected,20,21,&image,13,7,left,top,scale,opacity);
                    card.composite(&mut actual,20,21,left,top,scale,opacity,false);
                    assert_eq!(actual,expected,"scale={scale} alpha={opacity} at={left},{top}");
                }
            }
        }
    }
    #[test]
    fn left_landscape_reverses_both_raw_axes_and_clips() {
        let card = CachedCard::new(3, 2, 0.0, &[
            255, 0, 0, 255, 0, 255, 0, 255, 12, 34, 56, 255,
            0, 0, 255, 255, 255, 255, 0, 255, 65, 43, 21, 255,
        ]);
        let mut right = [0; 4 * 3 * 4];
        let mut left = [0; 4 * 3 * 4];
        card.composite(&mut right, 4, 3, 1, 3, 1.0, 1.0, false);
        card.composite(&mut left, 4, 3, 1, 3, 1.0, 1.0, true);
        assert_eq!(&left[16..20], &[255, 0, 0, 255]);
        assert_eq!(&left[0..4], &[0, 255, 0, 255]);
        for (pixel, expected) in left.chunks_exact(4).zip(right.chunks_exact(4).rev()) {
            assert_eq!(pixel, expected);
        }
    }

    #[test]
    fn compare_4k_cached_card_blend_cost() {
        let image: Vec<u8> = (0..1800*300*4).map(|i| ((i*37+19)%256) as u8).collect();
        let card = CachedCard::new(1800,300,40.0,&image);
        let mut frame = vec![127;2160*3840*4];
        let start=std::time::Instant::now();
        for _ in 0..24 { reference(&mut frame,2160,3840,&image,1800,300,100,100,1.0,1.0); }
        let old=start.elapsed();
        let start=std::time::Instant::now();
        for _ in 0..24 { card.composite(&mut frame,2160,3840,100,100,1.0,1.0,false); }
        let new=start.elapsed();
        println!("4K card blend, 24 frames: previous={old:?}, contiguous={new:?}, ratio={:.3}",old.as_secs_f64()/new.as_secs_f64());
        assert!(frame.iter().any(|v|*v!=127));
    }
}
