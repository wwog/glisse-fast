//! Procedural static textures for the glass.
//!
//! GPUI 0.3.0 has no public element-level backdrop filter, so we cannot sample
//! what is behind a pane. These textures are the honest substitute: a cached
//! procedural grain/frost film, plus a reusable radial glow for the press
//! light. Nothing here touches the framebuffer.
//!
//! Generation is deterministic and CPU-only. `glass_render` wraps the RGBA
//! buffers in `gpui::RenderImage` once per size bucket and keeps them for the
//! life of the process.

#![deny(missing_debug_implementations)]

use glass_theme::ThemeMode;

/// An RGBA8 image ready to be uploaded as a GPUI `RenderImage`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TextureData {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width as usize) * (height as usize) * 4],
        }
    }

    pub fn len(&self) -> usize {
        self.rgba.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rgba.is_empty()
    }
}

/// Size buckets keep the cache bounded while staying visually continuous.
pub fn size_bucket(value: f32) -> u32 {
    let value = value.max(1.0).ceil() as u32;
    ((value + 15) / 16) * 16
}

#[derive(Clone, Copy, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u32(&mut self) -> u32 {
        // PCG-ish xorshift; deterministic across platforms.
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// Deterministic hash noise in `0..1` for a pixel coordinate.
fn hash2(x: i32, y: i32, seed: u64) -> f32 {
    let mut h = seed
        .wrapping_add((x as u64).wrapping_mul(0x9E37_79B9))
        .wrapping_add((y as u64).wrapping_mul(0x85EB_CA6B));
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Low-frequency frost clumping (bilinear value noise).
fn frost(x: f32, y: f32, seed: u64) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let tx = smooth(x - xi as f32);
    let ty = smooth(y - yi as f32);
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * ty
}

/// A grain + frost film sized to the requested pane.
///
/// `strength` is the theme token (roughly 0.2–1.0). Light glass uses dark and
/// light speckles; dark glass uses light speckles so the film reads on both.
/// The alpha stays deliberately low (max ~7%) so tint and rim dominate.
pub fn grain(width: u32, height: u32, mode: ThemeMode, strength: f32, seed: u64) -> TextureData {
    let width = width.max(1);
    let height = height.max(1);
    let mut out = TextureData::new(width, height);
    let strength = strength.clamp(0.0, 2.0);
    let mut rng = Rng::new(
        seed ^ match mode {
            ThemeMode::Light => 0xA11C_E5,
            ThemeMode::Dark => 0xDA12_C7,
        },
    );

    let white = matches!(mode, ThemeMode::Dark);
    // Keep the film at the edge of perception. GLISSE's real material is a
    // blurred backdrop, not television snow; large low-frequency clumps read
    // as dirty banding at 2x/3x device pixel ratios.
    let fine = 0.030 * strength;
    let clump = 0.009 * strength;
    let top_light = 0.008 * strength;

    for y in 0..height {
        let v = y as f32 / height as f32;
        // A faint vertical frost gradient: the top of a pane catches more
        // light, the bottom sits in its own shade.
        let vertical = (1.0 - v) * top_light - v * top_light * 0.55;
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let dither = rng.signed();
            let low = frost(x as f32 / 11.0, y as f32 / 11.0, seed) * 2.0 - 1.0;
            let speck = if rng.unit() > 0.986 {
                rng.signed() * 0.018 * strength
            } else {
                0.0
            };
            let amount = vertical + dither * fine + low * clump + speck;
            let amount = amount.clamp(-0.05, 0.06);

            let (r, g, b) = if white {
                (255.0, 255.0, 255.0)
            } else if amount < 0.0 {
                (0.0, 0.0, 0.0)
            } else {
                (255.0, 255.0, 255.0)
            };
            let alpha = (amount.abs() * 255.0).round().clamp(0.0, 255.0) as u8;
            out.rgba[i] = r as u8;
            out.rgba[i + 1] = g as u8;
            out.rgba[i + 2] = b as u8;
            out.rgba[i + 3] = alpha;
        }
    }
    out
}

/// A reusable gaussian press light. White with a soft edge; the renderer
/// scales and positions it, never regenerating it while the pointer moves.
pub fn press_glow(size: u32) -> TextureData {
    press_glow_strength(size, 1.0)
}

/// The same radial light at a quantized strength. The renderer keeps one
/// image per strength step so the press glow can fade without regenerating
/// a texture every frame.
pub fn press_glow_strength(size: u32, strength: f32) -> TextureData {
    let size = size.max(8);
    let strength = strength.clamp(0.0, 1.0);
    let mut out = TextureData::new(size, size);
    let centre = (size - 1) as f32 * 0.5;
    let sigma = size as f32 * 0.30;
    let inv = 1.0 / (2.0 * sigma * sigma);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - centre;
            let dy = y as f32 - centre;
            let g = (-(dx * dx + dy * dy) * inv).exp();
            // Window the gaussian to zero at the sprite edge, otherwise the
            // corners of the square texture read as a faint box.
            let radius = (dx * dx + dy * dy).sqrt() / centre.max(1.0);
            let window = (1.0 - radius * radius).max(0.0);
            let g = g * window * window;
            let i = ((y * size + x) * 4) as usize;
            let alpha = (g * strength * 255.0).round().clamp(0.0, 255.0) as u8;
            out.rgba[i] = 255;
            out.rgba[i + 1] = 255;
            out.rgba[i + 2] = 255;
            out.rgba[i + 3] = alpha;
        }
    }
    out
}

/// A 1 x N vertical sheen band. Cached once and stretched; used only when a
/// component wants a static specular wash without a path gradient.
pub fn sheen(height: u32, mode: ThemeMode) -> TextureData {
    let height = height.max(2);
    let mut out = TextureData::new(1, height);
    for y in 0..height {
        let v = y as f32 / (height - 1) as f32;
        let alpha = match mode {
            ThemeMode::Light => (1.0 - v).powf(1.7) * 0.16,
            ThemeMode::Dark => (1.0 - v).powf(2.2) * 0.10,
        };
        let i = (y * 4) as usize;
        out.rgba[i] = 255;
        out.rgba[i + 1] = 255;
        out.rgba[i + 2] = 255;
        out.rgba[i + 3] = (alpha * 255.0).round() as u8;
    }
    out
}

/// Editable identity for cached textures. The cache key must include every
/// input that changes pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureKind {
    Grain,
    Glow,
    Sheen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureKey {
    pub kind: TextureKind,
    pub width: u32,
    pub height: u32,
    pub mode: ThemeMode,
    pub strength_bucket: u8,
    pub seed: u64,
}

impl TextureKey {
    pub fn grain(width: f32, height: f32, mode: ThemeMode, strength: f32, seed: u64) -> Self {
        Self {
            kind: TextureKind::Grain,
            width: size_bucket(width),
            height: size_bucket(height),
            mode,
            strength_bucket: (strength.clamp(0.0, 2.0) * 16.0).round() as u8,
            seed,
        }
    }

    pub fn glow(size: u32, mode: ThemeMode, strength: f32) -> Self {
        Self {
            kind: TextureKind::Glow,
            width: size,
            height: size,
            mode,
            strength_bucket: (strength.clamp(0.0, 1.0) * 16.0).round() as u8,
            seed: 0,
        }
    }

    pub fn sheen(height: u32, mode: ThemeMode) -> Self {
        Self {
            kind: TextureKind::Sheen,
            width: 1,
            height,
            mode,
            strength_bucket: 0,
            seed: 0,
        }
    }
}

impl TextureKey {
    /// Generate the pixels for this key. The renderer only calls this on a
    /// cache miss, never per frame.
    pub fn generate(self) -> TextureData {
        match self.kind {
            TextureKind::Grain => grain(
                self.width,
                self.height,
                self.mode,
                self.strength_bucket as f32 / 16.0,
                self.seed,
            ),
            TextureKind::Glow => {
                press_glow_strength(self.width.max(32), self.strength_bucket as f32 / 16.0)
            }
            TextureKind::Sheen => sheen(self.height, self.mode),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_is_deterministic_and_alpha_is_subtle() {
        let a = grain(32, 24, ThemeMode::Light, 0.6, 7);
        let b = grain(32, 24, ThemeMode::Light, 0.6, 7);
        assert_eq!(a, b);
        assert_eq!(a.rgba.len(), 32 * 24 * 4);
        let max_alpha = a.rgba.chunks(4).map(|px| px[3]).max().unwrap();
        assert!(max_alpha <= 31, "grain too strong: {max_alpha}");
        assert!(max_alpha > 0);
    }

    #[test]
    fn grain_differs_by_mode_and_seed() {
        let light = grain(16, 16, ThemeMode::Light, 0.6, 7);
        let dark = grain(16, 16, ThemeMode::Dark, 0.6, 7);
        let other = grain(16, 16, ThemeMode::Light, 0.6, 9);
        assert_ne!(light, dark);
        assert_ne!(light, other);
    }

    #[test]
    fn glow_is_symmetric_and_fades_to_zero() {
        let glow = press_glow(33);
        let at = |x: u32, y: u32| glow.rgba[((y * 33 + x) * 4 + 3) as usize];
        assert!(at(16, 16) > 240);
        assert_eq!(at(0, 0), 0);
        assert_eq!(at(0, 16), at(32, 16));
    }

    #[test]
    fn size_buckets_are_stable_and_bounded() {
        assert_eq!(size_bucket(1.0), 16);
        assert_eq!(size_bucket(16.0), 16);
        assert_eq!(size_bucket(17.0), 32);
        assert_eq!(size_bucket(200.0), 208);
    }

    #[test]
    fn key_generation_matches_direct_generation() {
        let key = TextureKey::grain(20.0, 20.0, ThemeMode::Dark, 0.5, 3);
        let generated = key.generate();
        let direct = grain(32, 32, ThemeMode::Dark, 8.0 / 16.0, 3);
        assert_eq!(generated, direct);
    }
}
