//! Shared frontend geometry. Widget bounds, prompt placement, and output
//! scaling are independent of the platform's window and input APIs.

pub(crate) const WIDTH: f32 = 480.0;
pub(crate) const HEIGHT: f32 = 320.0;
pub(crate) type Rect = [f32; 4];

pub(crate) fn visible_card_rect(origin: [f32; 2], local: Rect, clip: Rect) -> Option<Rect> {
    let [x, y, width, height] = local;
    let [left, top, clip_width, clip_height] = clip;
    let x = origin[0] + x;
    let y = origin[1] + y;
    if ![x, y, width, height, left, top, clip_width, clip_height]
        .into_iter()
        .all(f32::is_finite)
    {
        return None;
    }
    let right = (x + width).min(left + clip_width);
    let bottom = (y + height).min(top + clip_height);
    let x = x.max(left);
    let y = y.max(top);
    (right > x && bottom > y).then_some([x, y, right - x, bottom - y])
}

#[derive(Clone, Copy)]
pub(crate) struct ChapterCardScale {
    y_scale: f32,
    y_offset: f32,
}

impl ChapterCardScale {
    fn new(guest: (u32, u32), output: (u32, u32)) -> Option<Self> {
        let guest_aspect = crate::ds_aspect_policy::display_aspect(guest.0, guest.1)?;
        let output_aspect = crate::ds_aspect_policy::display_aspect(output.0, output.1)?;
        let y_scale = output_aspect / guest_aspect;
        if !(0.0..0.999).contains(&y_scale) {
            return None;
        }
        Some(Self {
            y_scale,
            y_offset: guest.1 as f32 * 0.5 * (1.0 - y_scale),
        })
    }

    pub(crate) fn for_window(env: &crate::Environment) -> Option<Self> {
        if !cfg!(target_os = "windows") {
            return None;
        }
        let (a, b) = crate::ds_arbitrary_aspect::requested_screen(env)?;
        let (_, _, width, height) = env.window().viewport();
        Self::new((a.max(b), a.min(b)), (width, height))
    }

    pub(crate) fn rect(self, [x, y, w, h]: Rect) -> Rect {
        [x, self.y_offset + y * self.y_scale, w, h * self.y_scale]
    }

    pub(crate) fn native_y(self, visible_y: i32) -> i32 {
        ((visible_y as f32 - self.y_offset) / self.y_scale).round() as i32
    }
}

#[derive(Clone, Copy)]
pub(crate) struct WidgetCanvas {
    width: f32,
    height: f32,
}

impl WidgetCanvas {
    pub(crate) fn new(landscape_points: (u32, u32)) -> Self {
        let (width, height) = landscape_points;
        Self {
            width: width.max(1) as f32,
            height: height.max(1) as f32,
        }
    }

    pub(crate) fn mirrored_horizontally(self, [x, y, w, h]: Rect) -> Rect {
        [self.width - x - w, y, w, h]
    }

    pub(crate) fn rect(self, [x, y, w, h]: Rect) -> Rect {
        let sx = WIDTH / self.width;
        let sy = HEIGHT / self.height;
        [x * sx, y * sy, w * sx, h * sy]
    }

    /// The guest's footer buttons keep their edge insets and logical size as
    /// its layout grows. Its hit rect can be missing or report the base slot.
    pub(crate) fn footer(self, [x, y, w, h]: Rect, trailing: bool) -> Rect {
        let x = if trailing { self.width - (WIDTH - x) } else { x };
        self.rect([x, self.height - (HEIGHT - y), w, h])
    }

    pub(crate) fn centered_widget(self, mut rect: Rect) -> Rect {
        rect[0] += (self.width - WIDTH) * 0.5;
        rect[1] += (self.height - HEIGHT) * 0.5;
        rect
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PromptLayout {
    x_scale: f32,
    y_scale: f32,
}

impl PromptLayout {
    pub(crate) fn new((width, height): (u32, u32)) -> Self {
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let unit = width.min(height) / HEIGHT;
        Self {
            x_scale: unit * WIDTH / width,
            y_scale: unit * HEIGHT / height,
        }
    }

    pub(crate) fn size(self, width: f32, height: f32) -> (f32, f32) {
        (width * self.x_scale, height * self.y_scale)
    }

    fn fit(self, (x, y): (f32, f32), (w, h): (f32, f32)) -> (f32, f32) {
        let (mx, my) = self.size(3.0, 3.0);
        (x.clamp(mx, (WIDTH - w - mx).max(mx)), y.clamp(my, (HEIGHT - h - my).max(my)))
    }

    pub(crate) fn bottom_center(self, inset: f32, size: (f32, f32)) -> (f32, f32) {
        self.fit(((WIDTH - size.0) * 0.5, HEIGHT - size.1 - inset * self.y_scale), size)
    }

    pub(crate) fn action(self, [x, y, w, h]: Rect, size: (f32, f32)) -> (f32, f32) {
        let (_, gap) = self.size(0.0, 5.0);
        let centered = x + (w - size.0) * 0.5;
        let top = if y >= size.1 + 2.0 * gap { y - size.1 - gap } else { y + h + gap };
        self.fit((centered, top), size)
    }

    pub(crate) fn navigation(self, [x, y, w, h]: Rect, size: (f32, f32)) -> (f32, f32) {
        let (gx, gy) = self.size(7.0, 5.0);
        let center_y = y + (h - size.1) * 0.5;
        let anchor = if h < 64.0 && w > size.0 + gx * 3.0 {
            (x + w - size.0 - gx, center_y)
        } else {
            // On a grid, the side towards the center may contain another
            // card. Use the outer gutter if it fits, or stay on this card.
            let outside = if x + w * 0.5 < WIDTH * 0.5 {
                x - gx - size.0
            } else {
                x + w + gx
            };
            if h >= 64.0 && outside >= gx && outside + size.0 + gx <= WIDTH {
                (outside, center_y)
            } else {
                ((x + w).min(WIDTH) - size.0 - gx, y + gy)
            }
        };
        self.fit(anchor, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_card_bounds_include_draw_origin_and_native_clip() {
        let clip = [37.0, 50.0, 310.0, 200.0];
        let local = [15.0, 8.0, 125.0, 142.0];
        assert_eq!(
            visible_card_rect([37.0, 86.0], local, clip),
            Some([52.0, 94.0, 125.0, 142.0])
        );
        assert_eq!(
            visible_card_rect([275.0, 140.0], local, clip),
            Some([290.0, 148.0, 57.0, 102.0])
        );
        assert_eq!(visible_card_rect([-104.0, 86.0], local, clip), None);
        assert_eq!(visible_card_rect([f32::NAN, 86.0], local, clip), None);
    }

    #[test]
    fn chapter_card_pixel_aspect_matches_the_native_rectangle() {
        let scale = ChapterCardScale::new((384, 320), (640, 768)).unwrap();
        let [_, y, width, height] = scale.rect([85.0, 84.0, 97.0, 76.0]);
        let pixel_width = width * 640.0 / 384.0;
        let pixel_height = height * 768.0 / 320.0;
        assert!((pixel_width / pixel_height - 97.0 / 76.0).abs() < 0.0001);
        assert!((y + height - 160.0).abs() < 0.0001);
        assert_eq!(scale.native_y(160), 160);
        assert!(scale.native_y(70) < 84);
        assert!((scale.native_y(y.round() as i32) - 84).abs() <= 1);
        assert!(ChapterCardScale::new((480, 320), (900, 600)).is_none());
        assert!(ChapterCardScale::new((747, 320), (1680, 720)).is_none());
    }

    #[test]
    fn guest_widget_bounds_and_edge_footer_project_without_base_width_distortion() {
        let canvas = WidgetCanvas::new((747, 320));
        let [x, y, w, h] = canvas.rect([371., 142., 189., 93.]);
        assert!((x * 1680. / WIDTH - 834.38).abs() < 0.1);
        assert!((w * 1680. / WIDTH - 425.06).abs() < 0.1);
        assert_eq!((y, h), (142., 93.));
        let left = canvas.footer([30., 271., 60., 49.], false);
        let right = canvas.footer([391., 271., 60., 49.], true);
        let to_output = |rect: Rect| (rect[0] + rect[2] * 0.5) * 1680. / WIDTH;
        assert!((to_output(left) - 135.).abs() < 0.1);
        assert!((to_output(right) - 1547.31).abs() < 0.1);
        let tall = WidgetCanvas::new((384, 320));
        let right = [322., 122., 45., 75.];
        assert_eq!(tall.rect(tall.mirrored_horizontally(right)), [21.25, 122., 56.25, 75.]);
        assert_eq!(WidgetCanvas::new((480, 320)).footer([391., 271., 60., 49.], true),
            [391., 271., 60., 49.]);
    }

    #[test]
    fn card_slots_use_native_left_gutter_and_contiguous_pitch() {
        let wide = WidgetCanvas::new((747, 320));
        let first = wide.rect([85., 58., 155., 170.]);
        let second = wide.rect([240., 58., 155., 170.]);
        assert!((first[0] - 54.6).abs() < 0.05);
        assert!((second[0] - 154.2).abs() < 0.05);
        assert!((first[2] - 99.6).abs() < 0.05);
        assert!((first[1] - 58.).abs() < 0.05);
        assert!((first[2] - 99.6).abs() < 0.05);
        assert!((first[3] - 170.).abs() < 0.05);
        assert_eq!(
            WidgetCanvas::new((480, 320)).rect([85., 58., 155., 170.]),
            [85., 58., 155., 170.]
        );
    }

    #[test]
    fn prompts_stay_bounded_and_keep_pixel_shape() {
        for (w, h) in [(1440, 960), (1680, 720), (853, 480), (640, 768), (320, 1440), (3840, 540)] {
            let layout = PromptLayout::new((w, h));
            let size = layout.size(65., 14.);
            let pixel_width = size.0 * w as f32 / WIDTH;
            let pixel_height = size.1 * h as f32 / HEIGHT;
            assert!((pixel_width / pixel_height - 65. / 14.).abs() < 0.001);
            for rect in [[0., 0., 40., 15.], [441., 271., 60., 49.], [238., 142., 122., 93.]] {
                for (x, y) in [layout.action(rect, size), layout.navigation(rect, size)] {
                    assert!(x >= 0. && x + size.0 <= WIDTH);
                    assert!(y >= 0. && y + size.1 <= HEIGHT);
                }
            }
        }
    }
}
