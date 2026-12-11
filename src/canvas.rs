//! CPU port of the Svelte canvas thumbnail renderer.
//! Output is a tightly packed RGBA8 buffer (BASE_WIDTH x BASE_HEIGHT), fully opaque.

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

pub const BASE_WIDTH: u32 = 192 * 2;
pub const BASE_HEIGHT: u32 = 108 * 2;

const RANGE_UNISANS: [f32; 6] = [17.85, 20.25, 22.0, 23.8, 26.0, 27.1];
const RANGE_ANTON: [f32; 6] = [18.8, 21.6, 23.3, 25.2, 27.8, 29.1];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Typeface {
    UniSans,
    Anton,
}
// export type TemplateLine = { id: number, text: string, scale: number, font_size?: number, font_height?: number, italic: boolean, include: boolean, };

#[derive(Clone, Debug)]
pub struct TemplateLine {
    pub text: String,
    pub scale: usize,
    pub include: bool,
    pub italic: bool,
}

/// Fonts are embedded by the caller, e.g.
/// `FontRef::try_from_slice(include_bytes!("../assets/UniSans-Heavy.ttf"))`
pub struct Fonts<'a> {
    pub uni_sans: FontRef<'a>,
    /// Falls back to `uni_sans` (upright) when `None`.
    pub uni_sans_italic: Option<FontRef<'a>>,
    pub anton: FontRef<'a>,
}

// ---------------------------------------------------------------- canvas ---

pub struct Canvas {
    w: u32,
    h: u32,
    pub px: Vec<u8>, // working buffer
    base: Vec<u8>,   // background + grid, built once
}

impl Canvas {
    pub fn new(w: u32, h: u32, bg: [u8; 3]) -> Self {
        let mut c = Self {
            w,
            h,
            px: Vec::new(),
            base: Vec::new(),
        };
        for _ in 0..(w * h) {
            c.px.extend_from_slice(&[bg[0], bg[1], bg[2], 255]);
        }
        c.draw_grid(16, 0.063); // grid drawn into px once...
        c.base = c.px.clone(); // ...then cached
        c
    }

    pub fn clear(&mut self) {
        self.px.copy_from_slice(&self.base);
    }

    #[inline]
    fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || a <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let a = a.min(1.0);
        for c in 0..3 {
            let dst = self.px[i + c] as f32;
            self.px[i + c] = (dst + (rgb[c] as f32 - dst) * a).round() as u8;
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, rgb, 1.0);
            }
        }
    }

    /// Same look as a 1px canvas stroke centred on an integer coordinate:
    /// coverage is split 50/50 over the two neighbouring pixel rows/columns.
    pub fn draw_grid(&mut self, resolution: u32, alpha: f32) {
        let white = [255, 255, 255];
        let half = alpha * 0.5;
        let mut x = 0;
        while x < self.w {
            for y in 0..self.h as i32 {
                self.blend(x as i32 - 1, y, white, half);
                self.blend(x as i32, y, white, half);
            }
            x += resolution;
        }
        let mut y = 0;
        while y < self.h {
            for x in 0..self.w as i32 {
                self.blend(x, y as i32 - 1, white, half);
                self.blend(x, y as i32, white, half);
            }
            y += resolution;
        }
    }
}

// ------------------------------------------------------------------ text ---

/// Canvas `font-size` is the em size; ab_glyph's PxScale is the full line
/// height (ascent - descent). Convert so sizes match the browser.
fn em_scale<F: Font>(font: &F, em_px: f32) -> PxScale {
    let upem = font.units_per_em().unwrap_or(1000.0);
    PxScale::from(em_px * font.height_unscaled() / upem)
}

fn text_width<F: Font>(font: &F, em_px: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(em_scale(font, em_px));
    let mut width = 0.0;
    let mut prev: Option<GlyphId> = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            width += scaled.kern(p, id);
        }
        width += scaled.h_advance(id);
        prev = Some(id);
    }
    width
}

/// Draws `text` with its alphabetic baseline at `baseline`. Returns advance.
pub fn draw_text<F: Font>(
    canvas: &mut Canvas,
    font: &F,
    em_px: f32,
    x: f32,
    baseline: f32,
    text: &str,
    rgb: [u8; 3],
) -> f32 {
    let scale = em_scale(font, em_px);
    let scaled = font.as_scaled(scale);
    let mut cursor = x;
    let mut prev: Option<GlyphId> = None;

    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            cursor += scaled.kern(p, id);
        }
        let glyph = id.with_scale_and_position(scale, point(cursor, baseline));
        cursor += scaled.h_advance(id);
        prev = Some(id);

        if let Some(outlined) = font.outline_glyph(glyph) {
            let b = outlined.px_bounds();
            let (ox, oy) = (b.min.x as i32, b.min.y as i32);
            outlined.draw(|gx, gy, cov| {
                canvas.blend(ox + gx as i32, oy + gy as i32, rgb, cov);
            });
        }
    }
    cursor - x
}

// ----------------------------------------------------------------- render ---

pub fn scale_for(index: usize, typeface: Typeface) -> f32 {
    match typeface {
        Typeface::UniSans => RANGE_UNISANS[index],
        Typeface::Anton => RANGE_ANTON[index],
    }
}

pub fn draw_scale_legend(canvas: &mut Canvas, fonts: &Fonts, scales: &[usize]) {
    const FONT_SIZE: f32 = 28.0;
    const W: i32 = 35;
    const H: i32 = 35;
    const GAP: i32 = 43;

    let font = &fonts.uni_sans;
    let scaled = font.as_scaled(em_scale(font, FONT_SIZE));
    // textBaseline = "middle": centre the ascent..descent box on the square.
    let baseline_off = (scaled.ascent() + scaled.descent()) * 0.5;

    let mut x = 0;
    for &s in scales {
        canvas.fill_rect(x, 0, W, H, [0xac, 0x3e, 0x31]);
        let label = (s + 1).to_string();
        let w = text_width(font, FONT_SIZE, &label);
        let tx = x as f32 + W as f32 / 2.0 - w / 2.0; // textAlign = "center"
        let baseline = H as f32 / 2.0 + baseline_off;
        draw_text(canvas, font, FONT_SIZE, tx, baseline, &label, [0, 0, 0]);
        x += GAP;
    }
}

#[derive(Clone)]
pub struct LineData<'a> {
    words: Vec<String>,
    font_size: f32,
    line_height: f32,
    word_gap: f32,
    font: &'a FontRef<'a>,
}

pub fn linedata<'a>(
    lines: &Vec<TemplateLine>,
    fonts: &'a Fonts,
    typeface: Typeface,
) -> Vec<LineData<'a>> {
    let is_anton = typeface == Typeface::Anton;
    lines
        .iter()
        .filter(|l| l.include)
        .map(|l| {
            let font_size = (BASE_HEIGHT as f32 / 169.0) * scale_for(l.scale, typeface);
            let font = match typeface {
                Typeface::Anton => &fonts.anton,
                Typeface::UniSans if l.italic => {
                    fonts.uni_sans_italic.as_ref().unwrap_or(&fonts.uni_sans)
                }
                Typeface::UniSans => &fonts.uni_sans,
            };
            LineData {
                words: l.text.split(' ').map(|w| w.to_uppercase()).collect(),
                font_size,
                line_height: if is_anton { font_size } else { font_size * 0.9 },
                word_gap: font_size * 0.05,
                font,
            }
        })
        .collect()
}

pub fn draw_text_block<'a>(
    canvas: &mut Canvas,
    fonts: &'a Fonts,
    lines: &[TemplateLine],
    typeface: Typeface,
) {
    let is_anton = typeface == Typeface::Anton;

    let data: Vec<LineData> = lines
        .iter()
        .filter(|l| l.include)
        .map(|l| {
            let font_size = (BASE_HEIGHT as f32 / 169.0) * scale_for(l.scale, typeface);
            let font = match typeface {
                Typeface::Anton => &fonts.anton,
                Typeface::UniSans if l.italic => {
                    fonts.uni_sans_italic.as_ref().unwrap_or(&fonts.uni_sans)
                }
                Typeface::UniSans => &fonts.uni_sans,
            };
            LineData {
                words: l.text.split(' ').map(|w| w.to_uppercase()).collect(),
                font_size,
                line_height: if is_anton { font_size } else { font_size * 0.9 },
                word_gap: font_size * 0.05,
                font,
            }
        })
        .collect();

    let total_height: f32 = data.iter().map(|d| d.line_height).sum();
    let mut current_y = BASE_HEIGHT as f32 - total_height;

    for d in &data {
        let total_width: f32 = d
            .words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                text_width(d.font, d.font_size, w)
                    + if i + 1 < d.words.len() {
                        d.word_gap
                    } else {
                        0.0
                    }
            })
            .sum();

        let mut x = if is_anton {
            (BASE_WIDTH as f32 - total_width) / 2.0
        } else {
            4.0
        };

        // textBaseline = "top" drawn at (current_y - 5)
        let ascent = d.font.as_scaled(em_scale(d.font, d.font_size)).ascent();
        let baseline = current_y - 5.0 + ascent;

        for w in &d.words {
            let adv = draw_text(canvas, d.font, d.font_size, x, baseline, w, [255, 255, 255]);
            x += adv + d.word_gap;
        }
        current_y += d.line_height;
    }
}

// Renders the thumbnail and returns an opaque RGBA8 buffer.
pub fn render_thumbnail(fonts: &Fonts, lines: &[TemplateLine], typeface: Typeface) -> Vec<u8> {
    let mut canvas = Canvas::new(BASE_WIDTH, BASE_HEIGHT, [0x12, 0x12, 0x12]);
    canvas.draw_grid(16, 0.063);

    let scales: Vec<usize> = lines
        .iter()
        .filter(|l| l.include)
        .map(|l| l.scale)
        .collect();
    draw_scale_legend(&mut canvas, fonts, &scales);
    draw_text_block(&mut canvas, fonts, lines, typeface);

    canvas.px
}

// Equivalent of `canvas.toDataURL("image/png")` (minus the base64 part).
// pub fn encode_png(rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
//     let mut out = Vec::new();
//     {
//         let mut enc = png::Encoder::new(&mut out, BASE_WIDTH, BASE_HEIGHT);
//         enc.set_color(png::ColorType::Rgba);
//         enc.set_depth(png::BitDepth::Eight);
//         enc.write_header()?.write_image_data(rgba)?;
//     }
//     Ok(out)
// }

// ---------------------------------------------------------------- example ---
//
// let fonts = Fonts {
//     uni_sans: FontRef::try_from_slice(include_bytes!("../assets/UniSans-Heavy.ttf"))?,
//     uni_sans_italic: FontRef::try_from_slice(include_bytes!("../assets/UniSans-HeavyItalic.ttf")).ok(),
//     anton: FontRef::try_from_slice(include_bytes!("../assets/Anton-Regular.ttf"))?,
// };
// let lines = vec![TemplateLine { text: "hello world".into(), scale: 3, include: true, italic: false }];
// let rgba = render_thumbnail(&fonts, &lines, Typeface::UniSans);
// std::fs::write("thumb.png", encode_png(&rgba)?)?;
//
// wgpu upload: create a `Rgba8Unorm` (or `Rgba8UnormSrgb`) 384x216 texture and
// `queue.write_texture(..., &rgba, ImageDataLayout { bytes_per_row: Some(384 * 4), .. })`.
// thumb.set_lines(new_lines);          // on edit
// if thumb.update() {
//     queue.write_texture(
//         texture.as_image_copy(),
//         thumb.rgba(),
//         wgpu::TexelCopyBufferLayout {
//             offset: 0,
//             bytes_per_row: Some(BASE_WIDTH * 4),
//             rows_per_image: Some(BASE_HEIGHT),
//         },
//         wgpu::Extent3d { width: BASE_WIDTH, height: BASE_HEIGHT, depth_or_array_layers: 1 },
//     );
// }
