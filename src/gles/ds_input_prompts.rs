//! CC0 Kenney input sprites, packed once and cached by the owning GL context.
//! Geometry follows normalized native widget bounds and the active viewport.
use super::{gles11_raw as gl, GLES};
use crate::{
    ds_frontend_controller as ui,
    ds_frontend_layout::{PromptLayout, HEIGHT, WIDTH},
    image::Image,
};

const ATLAS: &[u8] = include_bytes!("../../tools/pc-runtime/assets/input-prompts/atlas.png");
const SIZE: (u32, u32) = (512, 384);
// English uses the bottom strip for the continue prompt. Its unused Chinese
// continue slot can fit a full-width Select label beside the direction keys.
const ATLAS_EN: &[u8] = include_bytes!("../../tools/pc-runtime/assets/input-prompts/atlas-en.png");
const EN_SIZE: (u32, u32) = (512, 436);

// Cache language with the GL atlas. The launcher chooses the game bank and
// launcher UI independently; native/unknown banks retain the UI fallback.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PromptLanguage { Zh, En, Fr, De, It, Es, Ja, Ko }

impl PromptLanguage {
    fn resolve(bank: &str, ui: &str) -> Self {
        match bank.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase().as_str() {
            "zh" => Self::Zh,
            "en" => Self::En,
            "fr" => Self::Fr,
            "de" => Self::De,
            "it" => Self::It,
            "es" => Self::Es,
            "ja" => Self::Ja,
            "ko" => Self::Ko,
            _ if ui.to_ascii_lowercase().starts_with("en") => Self::En,
            _ => Self::Zh,
        }
    }

    fn words(self) -> [&'static str; 3] {
        match self {
            Self::Zh => ["选择", "按", "以继续"],
            Self::En => ["Select", "Press", "to continue"],
            Self::Fr => ["Choisir", "Appuyez sur", "pour continuer"],
            Self::De => ["Wählen", "Drücke", "zum Fortfahren"],
            Self::It => ["Scegli", "Premi", "per continuare"],
            Self::Es => ["Elegir", "Pulsa", "para continuar"],
            Self::Ja => ["選択", "", "で続ける"],
            Self::Ko => ["선택", "", "눌러 계속"],
        }
    }
}

fn prompt_language() -> PromptLanguage {
    static LANGUAGE: std::sync::OnceLock<PromptLanguage> = std::sync::OnceLock::new();
    *LANGUAGE.get_or_init(|| PromptLanguage::resolve(
        &std::env::var("TOUCHHLE_DS_TEXT_LANGUAGE").unwrap_or_default(),
        &std::env::var("TOUCHHLE_DS_UI_LANGUAGE").unwrap_or_default(),
    ))
}

fn atlas(english: bool) -> (&'static [u8], (u32, u32)) {
    if english { (ATLAS_EN, EN_SIZE) } else { (ATLAS, SIZE) }
}

#[derive(Clone, Copy)]
enum Icon {
    E,
    Q,
    Escape,
    Enter,
    Alt,
    A,
    X,
    Arrows,
    Dpad,
    Select,
    Delete,
    Start,
    Press,
    Continue,
}
impl Icon {
    fn pixels(self, english: bool) -> [f32; 4] {
        match self {
            Self::E => [8., 8., 96., 96.],
            Self::Q => [120., 8., 96., 96.],
            Self::Escape => [448., 8., 64., 96.],
            Self::Enter => [232., 8., 96., 96.],
            Self::Alt => [448., 264., 64., 60.],
            Self::A => [344., 8., 96., 96.],
            Self::X => [8., 120., 96., 96.],
            Self::Arrows => [120., 120., 192., 128.],
            Self::Dpad => [320., 120., 96., 96.],
            Self::Select if english => [232., 264., 154., 60.],
            Self::Select => [420., 142., 88., 60.],
            Self::Delete => [8., 264., 96., 96.],
            Self::Start => [120., 264., 96., 64.],
            Self::Press if english => [8., 372., 149., 60.],
            Self::Press => [232.,264.,40.,60.],
            // The label starts at x=272; the old x=232 crop started inside the
            // preceding "按" sprite, so the prompt read "按 E 按以继续".
            Self::Continue if english => [165., 372., 270., 60.],
            Self::Continue => [272.,264.,176.,60.],
        }
    }
    fn width(self, height: f32, english: bool) -> f32 {
        let r = self.pixels(english);
        height * r[2] / r[3]
    }
}

fn sprite(
    vertices: &mut Vec<f32>,
    uv: &mut Vec<f32>,
    icon: Icon,
    [x, y, w, h]: [f32; 4],
    english: bool,
    size: (u32, u32),
) {
    let r = icon.pixels(english);
    let (left, right) = (2. * x / WIDTH - 1., 2. * (x + w) / WIDTH - 1.);
    let (top, bottom) = (1. - 2. * y / HEIGHT, 1. - 2. * (y + h) / HEIGHT);
    vertices.extend_from_slice(&[
        left, top, right, top, right, bottom, left, top, right, bottom, left, bottom,
    ]);
    let (u0, u1) = (
        (r[0] + 0.5) / size.0 as f32,
        (r[0] + r[2] - 0.5) / size.0 as f32,
    );
    let (v0, v1) = (
        (r[1] + 0.5) / size.1 as f32,
        (r[1] + r[3] - 0.5) / size.1 as f32,
    );
    uv.extend_from_slice(&[u0, v0, u1, v0, u1, v1, u0, v0, u1, v1, u0, v1]);
}

// In the main menu the focused tab is also the confirm target. Drawing the
// navigation hint *inside* that short tab obscures the native caption. Keep
// separate card, cancel and footer anchors independent on the other screens.
fn shared_tab(rect: [f32; 4], cancel: bool, navigation: Option<[f32; 4]>) -> bool {
    !cancel && navigation == Some(rect) && rect[3] < 64.0 && rect[1] > HEIGHT * 0.5
}

fn row_width(icons: &[Icon], height: f32, english: bool) -> f32 {
    icons.iter().map(|icon| icon.width(height, english) + 4.0).sum::<f32>() - 4.0
}

fn store_footer_anchor(rect: [f32; 4], size: (f32, f32)) -> (f32, f32) {
    let beside_button = rect[0] - size.0 - 4.0;
    let x = if beside_button >= 3.0 { beside_button } else { rect[0] + 3.0 };
    let y = (rect[1] + rect[3] - size.1 - 4.0).clamp(2.0, HEIGHT - size.1 - 2.0);
    (x, y)
}

pub(crate) fn geometry(viewport_size: (u32, u32)) -> (Vec<f32>, Vec<f32>) {
    let english = prompt_language() != PromptLanguage::Zh;
    let (_, atlas_size) = atlas(english);
    let layout = PromptLayout::new(viewport_size);
    let (controls, navigation) = ui::prompt_controls();
    let (mut vertices, mut uv) = (Vec::new(), Vec::new());
    let keyboard = ui::keyboard_hints();
    let store_page = ui::native_store_page();
    let confirm: &[Icon] = if keyboard { &[Icon::E, Icon::Enter] } else { &[Icon::A] };
    let cancel = if keyboard { Icon::Q } else { Icon::X };
    let direction = if keyboard { Icon::Arrows } else { Icon::Dpad };
    let mut row = |icons: &[Icon], height: f32, anchor: &dyn Fn((f32, f32)) -> (f32, f32)| {
        let gap = 4.0;
        let width = row_width(icons, height, english);
        let (mut x, y) = anchor(layout.size(width, height));
        for &icon in icons {
            let (w, h) = layout.size(icon.width(height, english), height);
            sprite(&mut vertices, &mut uv, icon, [x, y, w, h], english, atlas_size);
            x += w + layout.size(gap, 0.0).0;
        }
    };

    if ui::loading_active() {
        if ui::loading_prompt_visible() {
            let press = (!prompt_language().words()[1].is_empty()).then_some(Icon::Press);
            let icons: Vec<_> = press.into_iter()
                .chain(confirm.iter().copied())
                .chain(std::iter::once(Icon::Continue))
                .collect();
            row(&icons, 14.0, &|size| layout.bottom_center(10.0, size));
        }
    } else if ui::pause_menu() {
        // The host card already lists every resume action. Only draw the
        // compact fallback when its font was unavailable.
        if !crate::ds_host_overlay::has_pause_font() {
            row(&[if keyboard { Icon::Escape } else { Icon::Start }], 9.0,
                &|size| layout.bottom_center(3.0, size));
        }
        if let Some(rect) = navigation {
            let icons: Vec<_> = confirm.iter().copied().chain([direction, Icon::Select]).collect();
            row(&icons, 12.0, &|size| layout.action(rect, size));
        }
    } else {
        let mut navigation = navigation;
        for (rect, is_cancel) in controls {
            if shared_tab(rect, is_cancel, navigation) {
                let icons: &[Icon] = if keyboard {
                    &[direction, Icon::Select, Icon::E, Icon::Enter]
                } else {
                    &[direction, Icon::Select, Icon::A]
                };
                row(icons, 12.0, &|size| layout.action(rect, size));
                navigation = None;
                continue;
            }
            let icons = if is_cancel { std::slice::from_ref(&cancel) } else { confirm };
            if store_page {
                // Back and Purchase/Sell/Apply buttons sit in the bottom bar.
                // The default "above the button" anchor lands inside the last
                // native item rows and hides their localized label/price. Put
                // the same keycaps beside the buttons, inside that bar.
                row(icons, 14.0, &|size| store_footer_anchor(rect, size));
            } else {
                row(icons, 14.0, &|size| layout.action(rect, size));
            }
        }
        if let Some(rect) = ui::delete_rect() {
            row(&[if keyboard { Icon::Delete } else { Icon::Start }], 14.0,
                &|size| layout.action(rect, size));
        }
        if let Some(rect) = navigation {
            row(&[direction, Icon::Select], 12.0, &|size| layout.navigation(rect, size));
        }
    }
    (vertices, uv)
}

fn image(sheet: &'static [u8], size: (u32, u32)) -> Result<Image, String> {
    let external = std::env::var_os("TOUCHHLE_DS_INPUT_ATLAS")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|p| p.join("assets/input-prompts/atlas.png")))
        });
    if let Some(path) = external.filter(|p| p.metadata().is_ok_and(|m| m.len() <= 4 * 1024 * 1024))
    {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(image) = Image::from_bytes(&bytes) {
                if image.dimensions() == size {
                    return Ok(image);
                }
            }
        }
    }
    Image::from_bytes(sheet)
}

// Only update the text cells of the extended sheet. Derive sizes from actual
// glyph ink bounds, leaving two transparent pixels around each sprite.
fn write_prompt_labels(sheet: &mut Image, language: PromptLanguage) {
    use rusttype::Font;
    let bytes: &[u8] = match language {
        PromptLanguage::Ja => include_bytes!("../../touchHLE_fonts/NotoSansJP-Regular.otf"),
        PromptLanguage::Ko => include_bytes!("../../touchHLE_fonts/NotoSansKR-Regular.otf"),
        _ => include_bytes!("../../touchHLE_fonts/LiberationSans-Regular.ttf"),
    };
    let font = Font::try_from_bytes(bytes).expect("bundled prompt font");
    for (icon, word) in [Icon::Select, Icon::Press, Icon::Continue].into_iter().zip(language.words()) {
        if language == PromptLanguage::En && !matches!(icon, Icon::Select) {
            continue; // Preserve both original English loading sprites.
        }
        write_cell(sheet, icon.pixels(true), word, &font);
    }
}

fn write_playstation_buttons(sheet: &mut Image, english: bool) {
    let font = rusttype::Font::try_from_bytes(include_bytes!("../../touchHLE_fonts/NotoSansJP-Regular.otf"))
        .expect("bundled prompt font");
    write_cell(sheet, Icon::Start.pixels(english), "Options", &font);
    // The atlas cells are 96px square. A font's multiplication sign is much
    // smaller than its em square, so draw the two face buttons at cell scale.
    let stride = sheet.dimensions().0 as usize * 4;
    let pixels = sheet.pixels_mut();
    for icon in [Icon::A, Icon::X] {
        let [left, top, w, h] = icon.pixels(english).map(|v| v as usize);
        for y in 0..h {
            for x in 0..w {
                let dx = (x as f32 + 0.5 - w as f32 / 2.).abs();
                let dy = (y as f32 + 0.5 - h as f32 / 2.).abs();
                let radius = dx.hypot(dy);
                let symbol = match icon {
                    Icon::A => (dx - dy).abs() <= 3. && dx.max(dy) < 23.,
                    _ => (dx.max(dy) - 20.).abs() <= 3.,
                };
                let rgba = if symbol || (radius - 41.).abs() < 2.5 {
                    [183, 237, 243, 255]
                } else if radius < 41. {
                    [5, 17, 23, 240]
                } else {
                    [0; 4]
                };
                let offset = (top + y) * stride + (left + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&rgba);
            }
        }
    }
}

fn write_cell(sheet: &mut Image, bounds: [f32; 4], word: &str, font: &rusttype::Font<'_>) {
    use rusttype::{point, Scale};
    let stride = sheet.dimensions().0 as usize * 4;
    let pixels = sheet.pixels_mut();
    let [x, y, w, h] = bounds.map(|v| v as usize);
    let start = y * stride + x * 4;
    for row in 0..h {
        let at = start + row * stride;
        pixels[at..at + w * 4].fill(0);
    }
    if word.is_empty() { return; }
    let mut size = 60.0;
    while size >= 8.0 {
        let glyphs: Vec<_> = font.layout(word, Scale::uniform(size), point(0., 0.)).collect();
        let bounds = glyphs.iter().filter_map(|g| g.pixel_bounding_box()).reduce(|mut a, b| {
            a.min.x = a.min.x.min(b.min.x);
            a.min.y = a.min.y.min(b.min.y);
            a.max.x = a.max.x.max(b.max.x);
            a.max.y = a.max.y.max(b.max.y);
            a
        });
        let Some(bounds) = bounds else { break };
        if bounds.width() + 4 > w as i32 || bounds.height() + 4 > h as i32 {
            size -= 1.;
            continue;
        }
        let dx = (w as i32 - bounds.width()) / 2 - bounds.min.x;
        let dy = (h as i32 - bounds.height()) / 2 - bounds.min.y;
        for glyph in glyphs {
            if let Some(b) = glyph.pixel_bounding_box() {
                glyph.draw(|gx, gy, coverage| {
                    let col = (dx + b.min.x + gx as i32) as usize;
                    let row = (dy + b.min.y + gy as i32) as usize;
                    let at = start + row * stride + col * 4;
                    // GL_ONE expects premultiplied RGBA.
                    let rgba = [183., 237., 243., 255.].map(|c| (c * coverage).round() as u8);
                    pixels[at..at + 4].copy_from_slice(&rgba);
                });
            }
        }
        break;
    }
}

/// The caller owns one atlas cache per actual GL context.
pub(crate) unsafe fn ensure_atlas(gles: &mut dyn GLES, cached: &mut Option<u32>) -> Option<u32> {
    if let Some(texture) = *cached {
        return (texture != 0).then_some(texture);
    }
    let english = prompt_language() != PromptLanguage::Zh;
    let (sheet_bytes, sheet_size) = atlas(english);
    let mut image = match image(sheet_bytes, sheet_size) {
        Ok(image) => image,
        Err(error) => {
            *cached = Some(0);
            echo!("[DSinput-atlas] decode failed: {error}");
            return None;
        }
    };
    let mut binding = 0;
    if english {
        write_prompt_labels(&mut image, prompt_language());
    }
    if ui::prompt_style() == ui::PromptStyle::PlayStation {
        write_playstation_buttons(&mut image, english);
    }
    let mut unpack = 0;
    gles.GetIntegerv(gl::TEXTURE_BINDING_2D, &mut binding);
    gles.GetIntegerv(gl::UNPACK_ALIGNMENT, &mut unpack);
    gles.PixelStorei(gl::UNPACK_ALIGNMENT, 1);
    let mut texture = 0;
    gles.GenTextures(1, &mut texture);
    gles.BindTexture(gl::TEXTURE_2D, texture);
    for p in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
        gles.TexParameteri(gl::TEXTURE_2D, p, gl::LINEAR as _);
    }
    for p in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
        gles.TexParameteri(gl::TEXTURE_2D, p, gl::CLAMP_TO_EDGE as _);
    }
    gles.TexImage2D(
        gl::TEXTURE_2D,
        0,
        gl::RGBA as _,
        sheet_size.0 as _,
        sheet_size.1 as _,
        0,
        gl::RGBA,
        gl::UNSIGNED_BYTE,
        image.pixels().as_ptr().cast(),
    );
    let error = gles.GetError();
    gles.BindTexture(gl::TEXTURE_2D, binding as _);
    gles.PixelStorei(gl::UNPACK_ALIGNMENT, unpack);
    if texture == 0 || error != gl::NO_ERROR {
        gles.DeleteTextures(1, &texture);
        *cached = Some(0);
        echo!("[DSinput-atlas] upload failed error={error:#x}");
        return None;
    }
    *cached = Some(texture);
    echo!("[DSinput-atlas] cached {}x{} texture; native control anchors", sheet_size.0, sheet_size.1);
    Some(texture)
}

/// Existing present callers restore guest GL state.
pub(super) unsafe fn draw(gles: &mut dyn GLES, viewport_size: (u32, u32)) {
    let (vertices, uv) = geometry(viewport_size);
    if vertices.is_empty() {
        return;
    }
    let Some(mut cached) = gles.input_prompt_atlas().map(|slot| *slot) else {
        return;
    };
    let texture = ensure_atlas(gles, &mut cached);
    *gles.input_prompt_atlas().unwrap() = cached;
    let Some(texture) = texture else {
        return;
    };
    let mut binding = 0;
    gles.GetIntegerv(gl::TEXTURE_BINDING_2D, &mut binding);
    gles.BindTexture(gl::TEXTURE_2D, texture);
    gles.DisableClientState(gl::COLOR_ARRAY);
    gles.EnableClientState(gl::VERTEX_ARRAY);
    gles.EnableClientState(gl::TEXTURE_COORD_ARRAY);
    gles.Enable(gl::TEXTURE_2D);
    gles.Enable(gl::BLEND);
    gles.BlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
    gles.MatrixMode(gl::TEXTURE);
    gles.LoadIdentity();
    gles.MatrixMode(gl::MODELVIEW);
    let mode = [gl::MODULATE as i32];
    gles.TexEnviv(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, mode.as_ptr());
    gles.Color4f(1., 1., 1., 1.);
    gles.VertexPointer(2, gl::FLOAT, 0, vertices.as_ptr().cast());
    gles.TexCoordPointer(2, gl::FLOAT, 0, uv.as_ptr().cast());
    gles.DrawArrays(gl::TRIANGLES, 0, (vertices.len() / 2) as _);
    gles.BindTexture(gl::TEXTURE_2D, binding as _);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn store_footer_prompts_stay_below_rows_and_beside_native_buttons() {
        // Verified current-1.3.34 store rects at 480x320 logical points.
        for (rect, width) in [([30., 271., 60., 49.], 14.), ([310., 276., 145., 44.], 32.)] {
            let size = (width, 14.);
            let (x, y) = store_footer_anchor(rect, size);
            // Store rows are clipped to y < 263 (153 + 110); the footer begins below them.
            assert!(y >= 263., "prompt intrudes into the row list: {y}");
            assert!(y + size.1 <= HEIGHT - 2.0);
            assert!(x >= 3.0 && x + size.0 <= WIDTH - 3.0);
            // The legend sits next to its native button rather than on the button label.
            assert!(x + size.0 <= rect[0] || x >= rect[0] + rect[2]);
        }
    }
    #[test]
    fn select_uses_english_label_without_clipping_or_changing_adjacent_keys() {
        let mut image = Image::from_bytes(ATLAS_EN).unwrap();
        let original = image.pixels().to_vec();
        write_prompt_labels(&mut image, PromptLanguage::En);
        assert_ne!(Icon::Select.pixels(true), Icon::Select.pixels(false));
        let [x, y, w, h] = Icon::Select.pixels(true).map(|v| v as usize);
        let mut ink = 0;
        for (i, pixel) in image.pixels().chunks_exact(4).enumerate() {
            let (col, row) = (i % EN_SIZE.0 as usize, i / EN_SIZE.0 as usize);
            if (x..x + w).contains(&col) && (y..y + h).contains(&row) {
                if pixel[3] != 0 {
                    assert!(col > x && col + 1 < x + w && row > y && row + 1 < y + h);
                    assert!(pixel[..3].iter().all(|c| *c <= pixel[3]));
                    ink += 1;
                }
            } else {
                assert_eq!(pixel, &original[i * 4..i * 4 + 4]);
            }
        }
        assert!(ink > 500);
    }

    #[test]
    fn game_bank_controls_prompts_even_with_a_different_launcher_language() {
        use PromptLanguage::*;
        assert_eq!(PromptLanguage::resolve("zh-tieba", "en"), Zh);
        assert_eq!(PromptLanguage::resolve("native", "en"), En);
        assert_eq!(PromptLanguage::resolve("", "zh"), Zh);
        for (bank, lang) in [("en-original", En), ("FR_fr", Fr), ("de", De), ("it", It),
                             ("es", Es), ("ja-original", Ja), ("ko-original", Ko)] {
            assert_eq!(PromptLanguage::resolve(bank, "zh"), lang);
            let mut sheet = Image::from_bytes(ATLAS_EN).unwrap();
            write_prompt_labels(&mut sheet, lang);
            let stride = EN_SIZE.0 as usize;
            for (icon, word) in [Icon::Select, Icon::Press, Icon::Continue].into_iter().zip(lang.words()) {
                let [x,y,w,h] = icon.pixels(true).map(|v| v as usize);
                let mut ink = 0;
                for j in 0..h {
                    for i in 0..w {
                        let alpha = sheet.pixels()[4 * ((y + j) * stride + x + i) + 3];
                        if alpha != 0 {
                            if lang != En || matches!(icon, Icon::Select) {
                                assert!(i >= 2 && i + 2 < w && j >= 2 && j + 2 < h);
                            }
                            ink += 1;
                        }
                    }
                }
                if word.is_empty() { assert_eq!(ink, 0); } else { assert!(ink > 150, "{word}"); }
            }
        }
    }

    #[test]
    fn main_menu_hint_clears_entire_tab_in_both_languages() {
        let keys = [Icon::Arrows, Icon::Select, Icon::E, Icon::Enter];
        let pad = [Icon::Dpad, Icon::Select, Icon::A];
        for x in [8.435852, 99.54306, 264.88577, 356.83655] {
            let rect = [x, 268.0, 84.35853, 35.0];
            assert!(shared_tab(rect, false, Some(rect)));
            assert!(!shared_tab(rect, true, Some(rect)));
            assert!(!shared_tab(rect, false, Some([x, 128.0, 88.0, 88.0])));
            for viewport in [(1920, 1080), (1680, 720), (1024, 768)] {
                let layout = PromptLayout::new(viewport);
                for english in [false, true] {
                    for icons in [&keys[..], &pad[..]] {
                        let size = layout.size(row_width(icons, 12.0, english), 12.0);
                        let (left, top) = layout.action(rect, size);
                        assert!(left >= 0.0 && left + size.0 <= WIDTH);
                        assert!(top >= 0.0 && top + size.1 < rect[1]);
                    }
                }
            }
        }
    }

    #[test]
    fn playstation_cells_have_ink_and_leave_keyboard_unchanged() {
        for english in [false, true] {
            let (bytes, _) = atlas(english);
            let mut image = Image::from_bytes(bytes).unwrap();
            let before = image.pixels().to_vec();
            write_playstation_buttons(&mut image, english);
            for icon in [Icon::A, Icon::X, Icon::Start, Icon::E] {
                let [x, y, w, h] = icon.pixels(english).map(|v| v as usize);
                let mut changed = false;
                let mut ink = 0;
                for row in y..y+h {
                    let start = (row * 512 + x) * 4;
                    let range = start..start + 4*w;
                    changed |= image.pixels()[range.clone()] != before[range.clone()];
                    ink += image.pixels()[range].chunks_exact(4).filter(|px| px[3] > 0).count();
                }
                assert!(ink > 50);
                assert_eq!(changed, !matches!(icon, Icon::E));
            }
        }
    }

    #[test]
    fn embedded_atlas_and_sprite_coordinates_agree() {
        let icons = [
            Icon::E,
            Icon::Q,
            Icon::Escape,
            Icon::Enter,
            Icon::Alt,
            Icon::A,
            Icon::X,
            Icon::Arrows,
            Icon::Dpad,
            Icon::Select,
            Icon::Delete,
            Icon::Start,
            Icon::Press,
            Icon::Continue,
        ];
        for (english, bytes, size) in [(false, ATLAS, SIZE), (true, ATLAS_EN, EN_SIZE)] {
            assert_eq!(Image::from_bytes(bytes).unwrap().dimensions(), size);
            for icon in icons {
                let rect = icon.pixels(english);
                assert!(rect[0] + rect[2] <= size.0 as f32 && rect[1] + rect[3] <= size.1 as f32);
                let (mut vertices, mut uv) = (Vec::new(), Vec::new());
                sprite(
                    &mut vertices,
                    &mut uv,
                    icon,
                    [10., 20., 14. * rect[2] / rect[3], 14.],
                    english,
                    size,
                );
                assert_eq!(vertices.len(), uv.len());
                assert_eq!(vertices.len(), 12);
                assert!(uv.iter().all(|n| *n >= 0. && *n <= 1.));
            }
        }
    }
}
