//! Shared component palettes and a portable, local color library.
use crate::{help::HoverHelp, theme::AppTheme};
use eframe::egui::{self, Color32, FontId, Rect, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

const MAX_COLORS: usize = 8;
const MAX_SAVED: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Gradient {
    pub colors: [[u8; 3]; MAX_COLORS],
    #[serde(default = "opaque_stops")]
    pub alpha: [u8; MAX_COLORS],
    #[serde(deserialize_with = "valid_count")]
    pub count: u8,
    #[serde(default)]
    pub cyclic: bool,
    // Quantized positions keep palettes comparable and portable. Older palettes
    // omit this field and retain their original evenly spaced interpolation.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "valid_positions"
    )]
    pub positions: Option<[u16; MAX_COLORS]>,
}
fn opaque_stops() -> [u8; MAX_COLORS] {
    [255; MAX_COLORS]
}

fn valid_count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let n = u8::deserialize(d)?;
    if (2..=MAX_COLORS as u8).contains(&n) {
        Ok(n)
    } else {
        Err(serde::de::Error::custom("a gradient needs 2–8 colors"))
    }
}
fn valid_positions<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<[u16; MAX_COLORS]>, D::Error> {
    let positions = Option::<[u16; MAX_COLORS]>::deserialize(d)?;
    if positions.is_some_and(|values| values.windows(2).any(|pair| pair[0] > pair[1])) {
        return Err(serde::de::Error::custom(
            "gradient positions must be ordered",
        ));
    }
    Ok(positions)
}
impl Gradient {
    pub(crate) fn from_hex(colors: &[u32]) -> Self {
        let mut stops = [[0; 3]; MAX_COLORS];
        for (out, &c) in stops.iter_mut().zip(colors) {
            *out = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
        }
        Self {
            colors: stops,
            count: colors.len() as u8,
            alpha: [255; 8],
            cyclic: false,
            positions: None,
        }
    }
    pub fn color(self, t: f32) -> Color32 {
        let [r, g, b, a] = self.sample_rgba(t);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }
    fn sample_rgba(self, t: f32) -> [u8; 4] {
        let n = self.count.clamp(2, MAX_COLORS as u8) as usize;
        if let Some(positions) = self.positions {
            let p = positions.map(|v| f32::from(v) / f32::from(u16::MAX));
            let t = if self.cyclic {
                t.rem_euclid(1.0)
            } else {
                t.clamp(0.0, 1.0)
            };
            for i in 0..n - 1 {
                if t >= p[i] && t < p[i + 1] {
                    return self.interpolate(i, i + 1, (t - p[i]) / (p[i + 1] - p[i]));
                }
            }
            if self.cyclic {
                let from_last = if t < p[0] { t + 1.0 } else { t };
                let span = 1.0 + p[0] - p[n - 1];
                if span > 0.0 {
                    return self.interpolate(n - 1, 0, (from_last - p[n - 1]) / span);
                }
            }
            let stop = if t < p[0] { 0 } else { n - 1 };
            return self.interpolate(stop, stop, 0.0);
        }
        if self.cyclic {
            let x = t.rem_euclid(1.0) * n as f32;
            let i = x as usize;
            return self.interpolate(i % n, (i + 1) % n, x.fract());
        }
        let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
        let i = (x as usize).min(n - 2);
        self.interpolate(i, i + 1, x - i as f32)
    }
    fn interpolate(self, i: usize, j: usize, t: f32) -> [u8; 4] {
        let t = t.clamp(0.0, 1.0);
        std::array::from_fn(|channel| {
            let a = if channel == 3 {
                self.alpha[i]
            } else {
                self.colors[i][channel]
            };
            let b = if channel == 3 {
                self.alpha[j]
            } else {
                self.colors[j][channel]
            };
            (a as f32 + (b as f32 - a as f32) * t) as u8
        })
    }
    pub fn gpu(self) -> [[f32; 4]; MAX_COLORS] {
        std::array::from_fn(|i| {
            let c = self.colors[i];
            [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                self.alpha[i] as f32 / 255.0,
            ]
        })
    }
    fn stop_positions(self) -> [u16; MAX_COLORS] {
        self.positions.unwrap_or_else(|| {
            let n = self.count as usize;
            let segments = if self.cyclic { n } else { n - 1 };
            std::array::from_fn(|i| {
                ((i.min(segments) as f32 / segments as f32) * f32::from(u16::MAX)).round() as u16
            })
        })
    }
    pub fn gpu_positions(self) -> [[f32; 4]; 2] {
        let p = self.stop_positions();
        std::array::from_fn(|row| {
            std::array::from_fn(|col| f32::from(p[row * 4 + col]) / f32::from(u16::MAX))
        })
    }
    fn insert_stop(&mut self, position: u16) -> usize {
        let n = self.count as usize;
        let mut positions = self.stop_positions();
        let i = positions[..n].partition_point(|&p| p <= position);
        let sample = self.sample_rgba(f32::from(position) / f32::from(u16::MAX));
        positions.copy_within(i..n, i + 1);
        self.colors.copy_within(i..n, i + 1);
        self.alpha.copy_within(i..n, i + 1);
        positions[i] = position;
        self.colors[i] = [sample[0], sample[1], sample[2]];
        self.alpha[i] = sample[3];
        self.count += 1;
        self.positions = Some(positions);
        i
    }
    fn move_stop(&mut self, mut i: usize, position: u16) -> usize {
        let mut positions = self.stop_positions();
        if positions[i] == position {
            return i;
        }
        positions[i] = position;
        while i > 0 && positions[i] < positions[i - 1] {
            positions.swap(i, i - 1);
            self.colors.swap(i, i - 1);
            self.alpha.swap(i, i - 1);
            i -= 1;
        }
        while i + 1 < self.count as usize && positions[i] > positions[i + 1] {
            positions.swap(i, i + 1);
            self.colors.swap(i, i + 1);
            self.alpha.swap(i, i + 1);
            i += 1;
        }
        self.positions = Some(positions);
        i
    }
    fn remove_stop(&mut self, i: usize) {
        let n = self.count as usize;
        let mut positions = self.stop_positions();
        positions.copy_within(i + 1..n, i);
        self.colors.copy_within(i + 1..n, i);
        self.alpha.copy_within(i + 1..n, i);
        positions[n - 1] = u16::MAX;
        self.count -= 1;
        self.positions = Some(positions);
    }
    fn reverse(&mut self) {
        let n = self.count as usize;
        self.colors[..n].reverse();
        self.alpha[..n].reverse();
        if let Some(p) = &mut self.positions {
            p[..n].reverse();
            for position in &mut p[..n] {
                *position = u16::MAX - *position;
            }
        }
    }
    #[cfg(test)]
    fn resample(self, count: u8) -> Self {
        let mut next = self;
        next.count = count;
        next.positions = None;
        for i in 0..count as usize {
            let sample = self.sample_rgba(
                i as f32
                    / if self.cyclic {
                        count as f32
                    } else {
                        (count - 1) as f32
                    },
            );
            next.colors[i] = sample[..3].try_into().unwrap();
            next.alpha[i] = sample[3];
        }
        next
    }
}
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let c = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    let a = a.to_srgba_unmultiplied();
    let b = b.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(c(a[0], b[0]), c(a[1], b[1]), c(a[2], b[2]), c(a[3], b[3]))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Palette {
    #[default]
    Theme,
    Ember,
    Ocean,
    Heatmap,
    Spectrum,
    Ice,
    Lime,
    Pearl,
    Viridis,
    Magma,
    Inferno,
    Plasma,
    Aurora,
    MoonDust,
    Iridescence,
    Porcelain,
    TidalGlass,
    Afterglow,
    ClassicLed,
    PixelFire,
    Phosphor,
    AmberCrt,
    NeonNights,
    CandySunset,
    Ultraviolet,
    Monochrome,
    CopperPatina,
    Bioluminescence,
    Alpenglow,
    LiquidMetal,
    BlackLight,
    CoralReef,
    // Existing component presets retain their original names and colors.
    Solar,
    Ion,
    Kiln,
    Glacier,
    Custom(Gradient),
}
impl Palette {
    pub const FACTORY: [Self; 31] = [
        Self::CopperPatina,
        Self::Bioluminescence,
        Self::Alpenglow,
        Self::LiquidMetal,
        Self::BlackLight,
        Self::CoralReef,
        Self::MoonDust,
        Self::Iridescence,
        Self::Porcelain,
        Self::TidalGlass,
        Self::Afterglow,
        Self::Spectrum,
        Self::Ocean,
        Self::Ember,
        Self::Heatmap,
        Self::Viridis,
        Self::Magma,
        Self::Inferno,
        Self::Plasma,
        Self::Aurora,
        Self::Ice,
        Self::Lime,
        Self::Pearl,
        Self::ClassicLed,
        Self::PixelFire,
        Self::Phosphor,
        Self::AmberCrt,
        Self::NeonNights,
        Self::CandySunset,
        Self::Ultraviolet,
        Self::Monochrome,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => "Default colors",
            Self::Ember => "Ember",
            Self::Ocean => "Ocean",
            Self::Heatmap => "Heatmap",
            Self::Spectrum => "Spectrum",
            Self::Ice => "Ice",
            Self::Lime => "Electric lime",
            Self::Pearl => "Pearl",
            Self::Viridis => "Viridis",
            Self::Magma => "Magma",
            Self::Inferno => "Inferno",
            Self::Plasma => "Plasma",
            Self::Aurora => "Aurora",
            Self::MoonDust => "Moon dust",
            Self::Iridescence => "Iridescence",
            Self::Porcelain => "Porcelain",
            Self::TidalGlass => "Tidal glass",
            Self::Afterglow => "Afterglow",
            Self::ClassicLed => "Classic LED",
            Self::PixelFire => "Pixel fire",
            Self::Phosphor => "Phosphor green",
            Self::AmberCrt => "Amber CRT",
            Self::NeonNights => "Neon nights",
            Self::CandySunset => "Candy sunset",
            Self::Ultraviolet => "Ultraviolet",
            Self::Monochrome => "Monochrome",
            Self::CopperPatina => "Copper patina",
            Self::Bioluminescence => "Bioluminescence",
            Self::Alpenglow => "Alpenglow",
            Self::LiquidMetal => "Liquid metal",
            Self::BlackLight => "Black light",
            Self::CoralReef => "Coral reef",
            Self::Solar => "Solar",
            Self::Ion => "Ion",
            Self::Kiln => "Kiln",
            Self::Glacier => "Glacier",
            Self::Custom(_) => "Custom",
        }
    }
    pub fn gradient(self, theme: &AppTheme) -> Gradient {
        if let Self::Custom(g) = self {
            return g;
        }
        if self == Self::Theme {
            return Gradient {
                colors: [
                    theme.accent_alt.to_array()[..3].try_into().unwrap(),
                    theme.accent.to_array()[..3].try_into().unwrap(),
                    [0; 3],
                    [0; 3],
                    [0; 3],
                    [0; 3],
                    [0; 3],
                    [0; 3],
                ],
                count: 2,
                alpha: [255; 8],
                cyclic: false,
                positions: None,
            };
        }
        let mut gradient = Gradient::from_hex(match self {
            Self::Ember => &[0x8c2c46, 0xff8e41, 0xffb546],
            Self::Ocean => &[0x2d48ac, 0x268abf, 0x50e1d6],
            Self::Heatmap => &[
                0x2028a0, 0x2464f0, 0x00c8e6, 0x2dcd73, 0xf5e037, 0xff8c23, 0xf02d23,
            ],
            Self::Spectrum => &[0xffd441, 0xff7131, 0xd056ee, 0x5e67ff, 0x30e1e3, 0x9fe755],
            Self::Viridis => &[0x440154, 0x3b528b, 0x21918c, 0x5ec962, 0xfde725],
            Self::Magma => &[0x000004, 0x51127c, 0xb73779, 0xfb8761, 0xfcfdbf],
            Self::Inferno => &[0x000004, 0x57106e, 0xbc3754, 0xf98e09, 0xfcffa4],
            Self::Plasma => &[0x0d0887, 0x7e03a8, 0xcc4778, 0xf89540, 0xf0f921],
            Self::Aurora => &[0x092e44, 0x12a895, 0x9bf0c3, 0x837df4, 0xeb8fc3],
            Self::Iridescence => &[
                0x172955, 0x207eb8, 0x61d5ff, 0xd7faff, 0xffedff, 0xc39aff, 0x8652cf, 0x291454,
            ],
            Self::MoonDust => &[0x0b153a, 0x294c93, 0x568fe8, 0x98c6ff, 0xd6e9ff, 0xfffdf4],
            Self::Porcelain => &[0x600e25, 0xe72c20, 0xd6923c, 0xffdfa6, 0xfff1d4, 0xfffbf7],
            Self::TidalGlass => &[0x041830, 0x0c5267, 0x02acac, 0x53f8ce, 0xc1ffe5, 0xffebac],
            Self::Afterglow => &[0x170e45, 0x5832aa, 0xb751dd, 0xff5481, 0xff9d64, 0xffedc2],
            Self::ClassicLed => &[0x139c37, 0x52ec42, 0xd2f03b, 0xffc52b, 0xff493b],
            Self::PixelFire => &[0x9e1208, 0xe83908, 0xff8712, 0xffc822, 0xf5ed50],
            Self::Phosphor => &[0x0e4427, 0x20a951, 0x68ed8c, 0xd3ffb1],
            Self::AmberCrt => &[0x60300c, 0xd87516, 0xffb833, 0xffe59e],
            Self::NeonNights => &[0x4632c7, 0xa63cf0, 0xff3cbe, 0x37d8ff],
            Self::CandySunset => &[0x5f3ca9, 0xdf5bc2, 0xff8b9c, 0xffd08d],
            Self::Ultraviolet => &[0x241344, 0x673bd1, 0xa57bff, 0xe5d4ff],
            Self::Monochrome => &[0x42464c, 0x8c949f, 0xd3d9e0, 0xffffff],
            Self::CopperPatina => &[
                0x103838, 0x247b76, 0x74b9a8, 0x8f342b, 0xd85b31, 0xf6a05c, 0xffe9bd,
            ],
            Self::Bioluminescence => &[
                0x101b49, 0x4156ba, 0x7851d0, 0x18b8cf, 0x50f2d6, 0xbaffb6, 0xe9fff4,
            ],
            Self::Alpenglow => &[0x302957, 0x5353a3, 0xa66b98, 0xe67770, 0xfac08e, 0xffecc5],
            Self::LiquidMetal => &[0x23314c, 0x567793, 0xd7f2ef, 0xc1b29c, 0xf4d9a0, 0xffffff],
            Self::BlackLight => &[0x2d1769, 0x7639d8, 0xd349ed, 0xff76b3, 0x4bb8ff, 0xaefcff],
            Self::CoralReef => &[0x1a2454, 0x0c7492, 0x49d6c5, 0xfce2a0, 0xff976b, 0xe94e79],
            Self::Ice => &[0x16477a, 0x41dcff, 0xe5faff],
            Self::Lime => &[0x205530, 0x96ff23, 0xf1ffad],
            Self::Pearl => &[0x535b69, 0xb2bccb, 0xf2f5fa],
            Self::Solar => &[0xffef91, 0xffb32a, 0xff5d37, 0xe13d79, 0xfb823d, 0xffd55f],
            Self::Ion => &[0x6af7e9, 0x3da4ff, 0x5c53e8, 0xbb61fc, 0xe6acff, 0x5fdfff],
            Self::Kiln => &[0xe1daaa, 0xff4c32],
            Self::Glacier => &[0xa0e3f5, 0x4364fa],
            Self::Theme | Self::Custom(_) => unreachable!(),
        });
        gradient.cyclic = matches!(self, Self::Spectrum | Self::Solar | Self::Ion);
        gradient
    }
    pub fn color(self, value: f32, theme: &AppTheme) -> Color32 {
        // Retain the original analyzer mapping for existing palettes.
        if matches!(self, Self::Theme | Self::Ember | Self::Ocean) {
            let (low, high) = match self {
                Self::Theme => (theme.accent_alt, theme.accent),
                Self::Ember => (
                    Color32::from_rgb(140, 44, 70),
                    Color32::from_rgb(255, 181, 70),
                ),
                _ => (
                    Color32::from_rgb(45, 72, 172),
                    Color32::from_rgb(80, 225, 214),
                ),
            };
            if value < 0.4 {
                blend(theme.background, low, value / 0.4)
            } else if value < 0.85 {
                blend(low, high, (value - 0.4) / 0.45)
            } else {
                blend(high, theme.foreground, (value - 0.85) / 0.15)
            }
        } else {
            self.gradient(theme).color(value)
        }
    }
    pub fn cycle(self, t: f32, theme: &AppTheme) -> Color32 {
        // Flux's existing cyclic palettes keep a seamless last-to-first segment.
        if matches!(self, Self::Spectrum | Self::Solar | Self::Ion | Self::Theme) {
            let g = if self == Self::Theme {
                Gradient {
                    colors: [
                        theme.accent.to_array()[..3].try_into().unwrap(),
                        theme.accent_alt.to_array()[..3].try_into().unwrap(),
                        theme.foreground.to_array()[..3].try_into().unwrap(),
                        theme.accent_alt.to_array()[..3].try_into().unwrap(),
                        theme.accent.to_array()[..3].try_into().unwrap(),
                        theme.foreground.to_array()[..3].try_into().unwrap(),
                        [0; 3],
                        [0; 3],
                    ],
                    count: 6,
                    alpha: [255; 8],
                    cyclic: true,
                    positions: None,
                }
            } else {
                self.gradient(theme)
            };
            let x = t.rem_euclid(1.0) * g.count as f32;
            let i = x as usize;
            let [r, g, b, a] =
                g.interpolate(i % g.count as usize, (i + 1) % g.count as usize, x.fract());
            Color32::from_rgba_unmultiplied(r, g, b, a)
        } else {
            let g = self.gradient(theme);
            g.color(if g.cyclic {
                t
            } else {
                1.0 - (t.rem_euclid(1.0) * 2.0 - 1.0).abs()
            })
        }
    }
    pub fn cellular(self, t: f32, theme: &AppTheme) -> Color32 {
        match self {
            Self::Lime => Color32::from_rgb(150, 255, 35),
            Self::Ice => Color32::from_rgb(65, 220, 255),
            Self::Ember => Color32::from_rgb(255, 142, 65),
            Self::Theme => theme.accent,
            _ => self.gradient(theme).color(t),
        }
    }
    pub fn strata(self, t: f32, theme: &AppTheme) -> Color32 {
        match self {
            Self::Pearl => theme.foreground,
            Self::Theme => blend(theme.foreground, theme.accent, t),
            _ => self.gradient(theme).color(t),
        }
    }
    pub fn contrast_controls(self, ui: &mut egui::Ui, contrast: &mut f32) {
        if self == Self::Heatmap {
            ui.add(crate::parameter::Parameter::new(contrast, 0.25..=3.0, 1.0).text("Contrast"))
                .help_text("Color contrast only; signal levels and heights are unchanged.");
        }
    }
    pub fn color_with_contrast(self, t: f32, contrast: f32, theme: &AppTheme) -> Color32 {
        self.color(self.contrast_position(t, contrast), theme)
    }
    fn contrast_position(self, t: f32, contrast: f32) -> f32 {
        if self == Self::Heatmap {
            let t = t.clamp(0.0, 1.0);
            let a = t.powf(contrast);
            a / (a + (1.0 - t).powf(contrast))
        } else {
            t
        }
    }
    /// Resolve a palette once for renderers sampling thousands of vertices.
    pub fn color_sampler(self, contrast: f32, theme: &AppTheme) -> impl Fn(f32) -> Color32 + '_ {
        let gradient = self.gradient(theme);
        let legacy = matches!(self, Self::Theme | Self::Ember | Self::Ocean);
        move |t| {
            let t = self.contrast_position(t, contrast);
            if legacy {
                self.color(t, theme)
            } else {
                gradient.color(t)
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct NamedPalette {
    name: String,
    gradient: Gradient,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Swatch {
    name: String,
    color: [u8; 3],
    #[serde(default = "crate::color_picker::opaque")]
    alpha: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct LibraryData {
    #[serde(default = "library_version")]
    version: u32,
    palettes: Vec<NamedPalette>,
    swatches: Vec<Swatch>,
}
fn library_version() -> u32 {
    1
}
impl Default for LibraryData {
    fn default() -> Self {
        Self {
            version: 1,
            palettes: vec![],
            swatches: vec![],
        }
    }
}
struct Library {
    path: PathBuf,
    data: LibraryData,
    notice: Option<String>,
}
impl Library {
    fn load(path: PathBuf) -> Self {
        let mut library = Self {
            path,
            data: LibraryData::default(),
            notice: None,
        };
        match std::fs::read(&library.path) {
            Ok(bytes) => match Self::decode(&bytes) {
                Some(data) => library.data = data,
                None => {
                    library.notice = Some(
                        "Color library could not be read; the original file was retained.".into(),
                    );
                    let _ =
                        std::fs::copy(&library.path, library.path.with_extension("rejected.json"));
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => library.notice = Some(format!("Could not read colors: {e}")),
        };
        library
    }
    fn decode(bytes: &[u8]) -> Option<LibraryData> {
        if bytes.len() > 1_048_576 {
            return None;
        }
        let data: LibraryData = serde_json::from_slice(bytes).ok()?;
        let valid = |names: Vec<&str>| {
            names.len() <= MAX_SAVED
                && names
                    .iter()
                    .all(|n| !n.trim().is_empty() && n.chars().count() <= 40)
                && names
                    .iter()
                    .enumerate()
                    .all(|(i, a)| names.iter().skip(i + 1).all(|b| !a.eq_ignore_ascii_case(b)))
        };
        (data.version == 1
            && valid(data.palettes.iter().map(|p| p.name.as_str()).collect())
            && valid(data.swatches.iter().map(|s| s.name.as_str()).collect()))
        .then_some(data)
    }
    fn save(&mut self) -> bool {
        let result = serde_json::to_vec_pretty(&self.data)
            .map_err(std::io::Error::other)
            .and_then(|bytes| crate::workspace::atomic_write(&self.path, &bytes));
        if let Err(e) = result {
            self.notice = Some(format!("Could not save colors: {e}"));
            crate::issues::record("Color library", self.notice.as_deref().unwrap());
            false
        } else {
            self.notice = Some("Saved to color library".into());
            true
        }
    }
}
fn library(ctx: &egui::Context) -> Arc<Mutex<Library>> {
    let id = egui::Id::new("color-library");
    if let Some(library) = ctx.data(|d| d.get_temp::<Arc<Mutex<Library>>>(id)) {
        return library;
    }
    let library = Arc::new(Mutex::new(Library::load(
        crate::workspace::directory().join("colors.json"),
    )));
    ctx.data_mut(|d| d.insert_temp(id, library.clone()));
    library
}
#[derive(Clone)]
struct Editor {
    gradient: Gradient,
    source: Palette,
    name: String,
    swatch_name: String,
    selected: usize,
    dragging: bool,
}
#[derive(Clone)]
struct SwatchDraft {
    swatch: Swatch,
    focus_name: bool,
}

pub(crate) fn gradient_has_focus(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| {
        ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::new("focused-gradient"))) == Some(id)
    })
}

fn paint_gradient(ui: &egui::Ui, rect: Rect, g: Gradient) {
    if g.alpha[..g.count as usize].iter().any(|&a| a != 255) {
        let cell = 6.0;
        for y in 0..(rect.height() / cell).ceil() as usize {
            for x in 0..(rect.width() / cell).ceil() as usize {
                let min = rect.min + Vec2::new(x as f32 * cell, y as f32 * cell);
                ui.painter().rect_filled(
                    Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect),
                    0,
                    Color32::from_gray(if (x + y) % 2 == 0 { 72 } else { 104 }),
                );
            }
        }
    }
    let mut mesh = egui::Mesh::default();
    let mut points: Vec<f32> = (0..=64).map(|i| i as f32 / 64.0).collect();
    points.extend(
        g.stop_positions()[..g.count as usize]
            .iter()
            .map(|&p| f32::from(p) / f32::from(u16::MAX)),
    );
    points.sort_by(f32::total_cmp);
    points.dedup();
    for pair in points.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let base = mesh.vertices.len() as u32;
        // Sample each side of a boundary independently for coincident stops.
        let left = g.color(a);
        let right = g.color(if b == 1.0 && !g.cyclic {
            b
        } else {
            b.next_down()
        });
        for (x, y, c) in [
            (a, rect.top(), left),
            (b, rect.top(), right),
            (b, rect.bottom(), right),
            (a, rect.bottom(), left),
        ] {
            mesh.colored_vertex(egui::pos2(egui::lerp(rect.x_range(), x), y), c);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn palette_row(ui: &mut egui::Ui, name: &str, g: Gradient, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals();
    let accent = visuals.selection.bg_fill;
    if selected || response.hovered() {
        ui.painter()
            .rect_filled(rect, 3.0, visuals.widgets.hovered.bg_fill);
    }
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
            1.0,
            accent,
        );
    }
    let preview = Rect::from_min_size(
        rect.min + Vec2::new(7.0, 6.0),
        Vec2::new((rect.width() * 0.43).max(24.0), 18.0),
    );
    paint_gradient(ui, preview, g);
    let text_rect = Rect::from_min_max(
        egui::pos2(preview.right() + 8.0, rect.top()),
        rect.max - Vec2::new(5.0, 0.0),
    );
    let color = visuals.text_color();
    let galley = egui::WidgetText::from(name).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        text_rect.width(),
        FontId::proportional(12.0),
    );
    ui.painter_at(text_rect).galley(
        egui::pos2(
            text_rect.left(),
            text_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, name));
    response.help_text(name)
}

impl Editor {
    fn sync(&mut self, palette: Palette, theme: &AppTheme) {
        if self.source != palette {
            self.gradient = palette.gradient(theme);
            self.source = palette;
            self.selected = 0;
            self.dragging = false;
            self.name.clear();
        }
    }

    fn gradient_bar(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 48.0),
            Sense::click_and_drag(),
        );
        let bar = Rect::from_min_max(
            rect.min + Vec2::new(8.0, 3.0),
            egui::pos2(rect.right() - 8.0, rect.top() + 26.0),
        );
        let position_at = |x: f32| {
            (((x - bar.left()) / bar.width()).clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16
        };
        let stop_x = |p: u16| egui::lerp(bar.x_range(), f32::from(p) / f32::from(u16::MAX));
        let nearest = |x: f32, editor: &Editor| {
            let positions = editor.gradient.stop_positions();
            (0..editor.gradient.count as usize)
                .filter(|&i| (stop_x(positions[i]) - x).abs() <= 8.0)
                .min_by(|&a, &b| {
                    (stop_x(positions[a]) - x)
                        .abs()
                        .total_cmp(&(stop_x(positions[b]) - x).abs())
                        .then_with(|| (b == editor.selected).cmp(&(a == editor.selected)))
                })
        };
        let select_or_add = |editor: &mut Editor, pos: egui::Pos2| -> bool {
            if let Some(i) = nearest(pos.x, editor) {
                editor.selected = i;
                true
            } else if bar.contains(pos) && editor.gradient.count < MAX_COLORS as u8 {
                editor.selected = editor.gradient.insert_stop(position_at(pos.x));
                true
            } else {
                false
            }
        };
        if response.drag_started() {
            if let Some(pos) = ui.input(|i| i.pointer.press_origin()) {
                self.dragging = select_or_add(self, pos);
            }
            response.request_focus();
        }
        if response.dragged()
            && self.dragging
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.selected = self.gradient.move_stop(self.selected, position_at(pos.x));
        }
        if response.drag_stopped() {
            self.dragging = false;
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            select_or_add(self, pos);
            response.request_focus();
        }
        if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(egui::Id::new("focused-gradient"), response.id));
            if self.gradient.count > 2
                && ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                })
            {
                self.remove_selected();
            }
        }
        paint_gradient(ui, bar, self.gradient);
        let positions = self.gradient.stop_positions();
        for i in (0..self.gradient.count as usize)
            .filter(|&i| i != self.selected)
            .chain(std::iter::once(self.selected))
        {
            let x = stop_x(positions[i]);
            let y = bar.bottom();
            let rgb = self.gradient.colors[i];
            let selected = i == self.selected;
            let outline = if selected {
                ui.visuals().selection.bg_fill
            } else {
                Color32::from_gray(150)
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, y - 2.0),
                    egui::pos2(x + 6.0, y + 5.0),
                    egui::pos2(x + 6.0, y + 16.0),
                    egui::pos2(x - 6.0, y + 16.0),
                    egui::pos2(x - 6.0, y + 5.0),
                ],
                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                Stroke::new(if selected { 2.0 } else { 1.0 }, outline),
            ));
        }
        if response.hovered() {
            let over_stop = response
                .hover_pos()
                .is_some_and(|p| nearest(p.x, self).is_some());
            ui.ctx().set_cursor_icon(if self.dragging {
                egui::CursorIcon::Grabbing
            } else if over_stop {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(ui.id().with("gradient-bar"), bar));
        response.help_text("Click the gradient to add a color. Drag a stop to move it. Select a stop to edit its color or press Delete to remove it.");
    }

    fn remove_selected(&mut self) {
        self.gradient.remove_stop(self.selected);
        self.selected = self.selected.min(self.gradient.count as usize - 1);
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        self.gradient_bar(ui);
        ui.horizontal(|ui| {
            let position = self.gradient.stop_positions()[self.selected];
            let mut percent = f32::from(position) / f32::from(u16::MAX) * 100.0;
            let width = (ui.available_width() - 69.0 - ui.spacing().item_spacing.x).max(86.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    ui.push_id(self.selected, |ui| {
                        crate::color_picker::color_edit_button_srgba(
                            ui,
                            &mut self.gradient.colors[self.selected],
                            &mut self.gradient.alpha[self.selected],
                        );
                    });
                },
            );
            if ui
                .add_sized(
                    [62.0, 22.0],
                    egui::DragValue::new(&mut percent)
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .fixed_decimals(1)
                        .suffix("%"),
                )
                .help_text("Selected stop position")
                .changed()
            {
                self.selected = self.gradient.move_stop(
                    self.selected,
                    (percent / 100.0 * f32::from(u16::MAX)).round() as u16,
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.gradient.count > 2, egui::Button::new("− Stop").small())
                .help_text("Remove the selected stop")
                .clicked()
            {
                self.remove_selected();
            }
            if ui.small_button("Reverse").clicked() {
                self.gradient.reverse();
                self.selected = self.gradient.count as usize - self.selected - 1;
            }
            if ui
                .small_button("Solid")
                .help_text("Use the selected color for the entire gradient")
                .clicked()
            {
                let color = self.gradient.colors[self.selected];
                let alpha = self.gradient.alpha[self.selected];
                self.gradient.colors.fill(color);
                self.gradient.alpha.fill(alpha);
                self.gradient.count = 2;
                self.gradient.cyclic = false;
                self.gradient.positions = None;
                self.selected = 0;
            }
            let was_cyclic = self.gradient.cyclic;
            if ui
                .checkbox(&mut self.gradient.cyclic, "Cyclic")
                .help_text("Blend the last stop back to the first.")
                .changed()
                && !was_cyclic
                && let Some(mut positions) = self.gradient.positions
            {
                let n = self.gradient.count as usize;
                if positions[0] == 0 && positions[n - 1] == u16::MAX {
                    // Reserve a wrap interval while retaining relative spacing.
                    for p in &mut positions[..n] {
                        *p = (u32::from(*p) * (n as u32 - 1) / n as u32) as u16;
                    }
                    self.gradient.positions = Some(positions);
                }
            }
        });
    }
}

fn swatch_chips(ui: &mut egui::Ui, editor: &mut Editor, library: &mut Library) {
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (i, swatch) in library.data.swatches.iter().enumerate() {
            ui.push_id(("saved-swatch", &swatch.name), |ui| {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                if swatch.alpha != 255 {
                    for y in 0..4 {
                        for x in 0..4 {
                            let pos = rect.min + Vec2::new(x as f32, y as f32) * 5.5;
                            ui.painter().rect_filled(
                                Rect::from_min_size(pos, Vec2::splat(5.5)),
                                0.0,
                                Color32::from_gray(if (x + y) % 2 == 0 { 72 } else { 104 }),
                            );
                        }
                    }
                }
                ui.painter().rect_filled(
                    rect,
                    3.0,
                    Color32::from_rgba_unmultiplied(
                        swatch.color[0],
                        swatch.color[1],
                        swatch.color[2],
                        swatch.alpha,
                    ),
                );
                ui.painter().rect_stroke(
                    rect,
                    3.0,
                    ui.visuals().widgets.inactive.bg_stroke,
                    egui::StrokeKind::Inside,
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &swatch.name)
                });
                if response.clicked() {
                    editor.gradient.colors[editor.selected] = swatch.color;
                    editor.gradient.alpha[editor.selected] = swatch.alpha;
                }
                response
                    .clone()
                    .help_text(format!("{} · Apply to selected stop", swatch.name));
                crate::dropdown::context_popup(ui, egui::Popup::context_menu(&response)).show(
                    |ui| {
                        ui.label(&swatch.name);
                        if ui.button("Delete swatch").clicked() {
                            remove = Some(i);
                            ui.close();
                        }
                    },
                );
            });
        }
    });
    if let Some(i) = remove {
        library.data.swatches.remove(i);
        library.save();
    }
}

fn swatch_library(ui: &mut egui::Ui, editor: &mut Editor, library: &mut Library) {
    let id = ui.id().with("new-color-swatch");
    let mut draft = ui.data(|d| d.get_temp::<SwatchDraft>(id));
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Swatches").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(draft.is_none(), egui::Button::new("+ New swatch"))
                .help_text("Save a color for use in any visualizer or gradient.")
                .clicked()
            {
                draft = Some(SwatchDraft {
                    swatch: Swatch {
                        name: String::new(),
                        color: editor.gradient.colors[editor.selected],
                        alpha: editor.gradient.alpha[editor.selected],
                    },
                    focus_name: true,
                });
            }
        });
    });
    if let Some(new) = &mut draft {
        let swatch = &mut new.swatch;
        let name = ui.add(
            egui::TextEdit::singleline(&mut swatch.name)
                .hint_text("Swatch name")
                .char_limit(40)
                .desired_width(ui.available_width()),
        );
        if new.focus_name {
            name.request_focus();
            new.focus_name = false;
        }
        crate::color_picker::color_edit_button_srgba(ui, &mut swatch.color, &mut swatch.alpha);
        let existing = library
            .data
            .swatches
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(swatch.name.trim()));
        let available = library.data.swatches.len() < MAX_SAVED;
        if existing.is_some() {
            ui.weak("Update the existing named swatch.");
        } else if !available {
            ui.weak("Swatch library is full");
        }
        let valid = (available || existing.is_some()) && !swatch.name.trim().is_empty();
        let enter = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut save = enter && valid;
        let mut cancel = false;
        ui.horizontal(|ui| {
            save |= ui
                .add_enabled(
                    valid,
                    egui::Button::new(if existing.is_some() {
                        "Update swatch"
                    } else {
                        "Save swatch"
                    }),
                )
                .clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if save {
            let mut saved = swatch.clone();
            saved.name = saved.name.trim().into();
            let previous = existing
                .map(|index| std::mem::replace(&mut library.data.swatches[index], saved.clone()));
            if existing.is_none() {
                library.data.swatches.push(saved);
            }
            if library.save() {
                draft = None;
            } else if let Some(previous) = previous {
                library.data.swatches[existing.unwrap()] = previous;
            } else {
                library.data.swatches.pop();
            }
        } else if cancel {
            draft = None;
        }
    }
    if !library.data.swatches.is_empty() {
        swatch_chips(ui, editor, library);
    }
    if let Some(notice) = &library.notice {
        ui.small(notice);
    }
    ui.data_mut(|d| {
        if let Some(draft) = draft {
            d.insert_temp(id, draft);
        } else {
            d.remove::<SwatchDraft>(id);
        }
    });
}

fn palette_library(
    ui: &mut egui::Ui,
    selected: &mut Palette,
    theme: &AppTheme,
    library: &mut Library,
    popup: bool,
    filter: &str,
    mut cursor: Option<&mut crate::workspace_ui::BrowserCursor>,
) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let filter = filter.trim().to_lowercase();
    let matches = |name: &str| name.to_lowercase().contains(&filter);
    let mut remove = None;
    let mut found = false;
    if library.data.palettes.iter().any(|p| matches(&p.name)) {
        ui.weak("Saved palettes");
        for (i, p) in library
            .data
            .palettes
            .iter()
            .enumerate()
            .filter(|(_, p)| matches(&p.name))
        {
            found = true;
            let palette = Palette::Custom(p.gradient);
            let row = ui
                .push_id(("saved-gradient", &p.name), |ui| {
                    palette_row(ui, &p.name, p.gradient, *selected == palette)
                })
                .inner;
            if cursor.as_deref_mut().is_some_and(|c| c.palette(&row)) || row.clicked() {
                *selected = palette;
                if popup {
                    ui.close();
                }
            }
            crate::dropdown::context_popup(ui, egui::Popup::context_menu(&row)).show(|ui| {
                if ui.button("Delete saved palette").clicked() {
                    remove = Some(i);
                    ui.close();
                }
            });
        }
        ui.separator();
    }
    if let Some(i) = remove {
        library.data.palettes.remove(i);
        library.save();
    }
    let palettes = std::iter::once(Palette::Theme)
        .chain(Palette::FACTORY)
        .chain([
            Palette::Solar,
            Palette::Ion,
            Palette::Kiln,
            Palette::Glacier,
        ])
        .filter(|p| matches(p.label()));
    if palettes.clone().next().is_some() {
        ui.weak("All gradients");
    }
    for palette in palettes {
        found = true;
        let row = ui
            .push_id(("factory-gradient", palette.label()), |ui| {
                palette_row(
                    ui,
                    palette.label(),
                    palette.gradient(theme),
                    *selected == palette,
                )
            })
            .inner;
        if cursor.as_deref_mut().is_some_and(|c| c.palette(&row)) || row.clicked() {
            *selected = palette;
            if popup {
                ui.close();
            }
        }
    }
    if !found {
        ui.weak("No matching gradients");
    }
}
impl Palette {
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        self.editor(ui, false, None);
    }
    pub fn editor(
        &mut self,
        ui: &mut egui::Ui,
        expanded: bool,
        browser: Option<(&mut crate::workspace_ui::BrowserCursor, &str)>,
    ) {
        let theme = ui
            .ctx()
            .data(|d| d.get_temp::<AppTheme>(egui::Id::new("component-color-theme")))
            .unwrap_or_default();
        let shared = library(ui.ctx());
        let mut library = shared.lock().unwrap_or_else(|e| e.into_inner());
        let name = if let Self::Custom(g) = self {
            library
                .data
                .palettes
                .iter()
                .find(|p| p.gradient == *g)
                .map(|p| p.name.as_str())
                .unwrap_or("Custom")
        } else {
            self.label()
        }
        .to_string();
        if !expanded {
            crate::modules::property_row(ui, "Palette", |ui| {
                let query_key = ui.id().with("palette-search");
                let query = ui.data(|d| d.get_temp::<String>(query_key));
                let focus_search = query.is_none();
                let mut query = query.unwrap_or_default();
                let height = (ui.ctx().content_rect().height() * 0.65).clamp(130.0, 460.0);
                let picker = crate::dropdown::ComboBox::from_id_salt("component-palette")
                    .width(ui.available_width())
                    .truncate()
                    .height(height)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .selected_text(&name)
                    .show_ui(ui, |ui| {
                        ui.set_width(282.0_f32.min(ui.ctx().content_rect().width() - 32.0));
                        let search = ui.add(
                            egui::TextEdit::singleline(&mut query)
                                .hint_text("Search gradients…")
                                .desired_width(ui.available_width()),
                        );
                        if focus_search {
                            search.request_focus();
                        }
                        ui.separator();
                        let mut results = egui::ScrollArea::vertical()
                            .id_salt("palette-results")
                            .auto_shrink([false, false])
                            .max_height(height - 38.0);
                        if search.changed() || focus_search {
                            results = results.vertical_scroll_offset(0.0);
                        }
                        results.show(ui, |ui| {
                            palette_library(ui, self, &theme, &mut library, true, &query, None);
                        });
                    });
                let field = picker.response.rect;
                let strip = Rect::from_min_max(
                    field.left_bottom() + Vec2::new(3., -3.),
                    field.right_bottom() - Vec2::new(3., 1.),
                );
                paint_gradient(ui, strip, self.gradient(&theme));
                if picker.inner.is_some() {
                    ui.data_mut(|d| d.insert_temp(query_key, query));
                } else {
                    ui.data_mut(|d| d.remove::<String>(query_key));
                }
            });
        }
        let id = ui.id().with("gradient-editor");
        let mut editor = ui
            .data(|d| d.get_temp::<Editor>(id))
            .unwrap_or_else(|| Editor {
                gradient: self.gradient(&theme),
                source: *self,
                name: String::new(),
                swatch_name: String::new(),
                selected: 0,
                dragging: false,
            });
        editor.sync(*self, &theme);
        let mut changed = false;
        let before = editor.gradient;
        let edit =
            |ui: &mut egui::Ui, editor: &mut Editor, library: &mut Library, changed: &mut bool| {
                editor.controls(ui);
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let width =
                        (ui.available_width() - 89.0 - ui.spacing().item_spacing.x).max(60.0);
                    ui.add_sized(
                        [width, 22.0],
                        egui::TextEdit::singleline(&mut editor.name)
                            .hint_text("Palette name")
                            .char_limit(40),
                    );
                    let existing = library
                        .data
                        .palettes
                        .iter()
                        .position(|p| p.name.eq_ignore_ascii_case(editor.name.trim()));
                    if ui
                        .add_enabled(
                            !editor.name.trim().is_empty()
                                && (existing.is_some() || library.data.palettes.len() < MAX_SAVED),
                            egui::Button::new(if existing.is_some() {
                                "Update palette"
                            } else {
                                "Save palette"
                            })
                            .small(),
                        )
                        .clicked()
                    {
                        let p = NamedPalette {
                            name: editor.name.trim().into(),
                            gradient: editor.gradient,
                        };
                        if let Some(i) = existing {
                            library.data.palettes[i] = p;
                        } else {
                            library.data.palettes.push(p);
                        }
                        library.save();
                        *changed = true;
                    }
                });
                if !expanded {
                    egui::CollapsingHeader::new("Swatches").show_unindented(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.swatch_name)
                                .hint_text("Swatch name")
                                .char_limit(40)
                                .desired_width(ui.available_width()),
                        );
                        let existing =
                            library.data.swatches.iter().position(|s| {
                                s.name.eq_ignore_ascii_case(editor.swatch_name.trim())
                            });
                        if ui
                            .add_enabled(
                                !editor.swatch_name.trim().is_empty()
                                    && (existing.is_some()
                                        || library.data.swatches.len() < MAX_SAVED),
                                egui::Button::new(if existing.is_some() {
                                    "Update swatch"
                                } else {
                                    "Save selected color"
                                })
                                .small(),
                            )
                            .clicked()
                        {
                            let s = Swatch {
                                name: editor.swatch_name.trim().into(),
                                color: editor.gradient.colors[editor.selected],
                                alpha: editor.gradient.alpha[editor.selected],
                            };
                            if let Some(i) = existing {
                                library.data.swatches[i] = s;
                            } else {
                                library.data.swatches.push(s);
                            }
                            library.save();
                        }
                        swatch_chips(ui, editor, library);
                    });
                }
                if !expanded && let Some(notice) = &library.notice {
                    ui.small(notice);
                }
            };
        if expanded {
            swatch_library(ui, &mut editor, &mut library);
            ui.separator();
            egui::CollapsingHeader::new(format!("Edit · {name}"))
                .id_salt("library-gradient-edit")
                .default_open(ui.clip_rect().height() >= 500.0)
                .show_unindented(ui, |ui| {
                    edit(ui, &mut editor, &mut library, &mut changed);
                });
        } else {
            egui::CollapsingHeader::new("Edit gradient & swatches")
                .id_salt("gradient-customize")
                .show_unindented(ui, |ui| edit(ui, &mut editor, &mut library, &mut changed));
        }
        if changed || before != editor.gradient {
            *self = Self::Custom(editor.gradient);
            editor.source = *self;
        }
        if expanded {
            ui.add_space(5.0);
            ui.separator();
            let (cursor, query) = match browser {
                Some((cursor, query)) => (Some(cursor), query),
                None => (None, ""),
            };
            palette_library(ui, self, &theme, &mut library, false, query, cursor);
            editor.sync(*self, &theme);
        }
        ui.data_mut(|d| d.insert_temp(id, editor));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolved_palette_matches_direct_sampling() {
        let theme = AppTheme::default();
        let mut custom = Gradient::from_hex(&[0x112233, 0xabcd56, 0xef3467]);
        custom.positions = Some([0, 13_000, 65_535, 65_535, 65_535, 65_535, 65_535, 65_535]);
        custom.alpha[1] = 127;
        custom.cyclic = true;
        for palette in Palette::FACTORY.into_iter().chain([
            Palette::Theme,
            Palette::Solar,
            Palette::Ion,
            Palette::Kiln,
            Palette::Glacier,
            Palette::Custom(custom),
        ]) {
            for contrast in [0.25, 1.0, 3.0] {
                let sample = palette.color_sampler(contrast, &theme);
                for step in -2..=102 {
                    let t = step as f32 / 100.0;
                    assert_eq!(sample(t), palette.color_with_contrast(t, contrast, &theme));
                }
            }
        }
    }
    #[test]
    fn compact_picker_filters_at_narrow_sizes_and_resets_after_closing() {
        let ctx = egui::Context::default();
        let theme = AppTheme::default();
        let mut selected = Palette::Theme;
        let draw = |selected: &mut Palette, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(290.0, 310.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::workspace_ui::inspector_controls_style(ui, &theme);
                    selected.controls(ui);
                },
            );
            output.textures_delta.clear();
            output
        };
        let position = |out: &egui::FullOutput, title: &str| {
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == title => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
        };
        let click = |selected: &mut Palette, at| {
            let pointer = |pressed| egui::Event::PointerButton {
                pos: at,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            draw(selected, vec![egui::Event::PointerMoved(at), pointer(true)]);
            draw(selected, vec![pointer(false)]);
            draw(selected, vec![])
        };
        draw(&mut selected, vec![]);
        let out = draw(&mut selected, vec![]);
        click(&mut selected, position(&out, "Default colors").unwrap());
        let out = draw(
            &mut selected,
            vec![egui::Event::Text("no-such-gradient".into())],
        );
        assert!(position(&out, "No matching gradients").is_some());
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        draw(&mut selected, vec![key(egui::Key::Escape)]);
        let out = draw(&mut selected, vec![]);
        click(&mut selected, position(&out, "Default colors").unwrap());
        let out = draw(&mut selected, vec![egui::Event::Text("oCeAn".into())]);
        assert!(position(&out, "No matching gradients").is_none());
        let at = position(&out, "Ocean").expect("Ocean visible after search");
        assert!(at.y > 0. && at.y < 310.0 && at.x > 0. && at.x < 290.0);
        click(&mut selected, at);
        assert_eq!(selected, Palette::Ocean);
    }

    #[test]
    fn custom_gradients_are_self_contained_and_keep_flux_cycles() {
        let theme = AppTheme::default();
        for palette in Palette::FACTORY {
            let saved = Palette::Custom(palette.gradient(&theme));
            let restored: Palette =
                serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
            for i in 0..100 {
                let t = i as f32 / 100.0;
                assert_eq!(
                    saved.gradient(&theme).color(t),
                    restored.gradient(&theme).color(t)
                );
                if palette == Palette::Spectrum {
                    assert_eq!(palette.cycle(t, &theme), saved.cycle(t, &theme));
                }
            }
        }
        let mut bad =
            serde_json::to_value(Palette::Custom(Palette::Ocean.gradient(&theme))).unwrap();
        bad["Custom"]["count"] = 9.into();
        assert!(serde_json::from_value::<Palette>(bad).is_err());
    }
    #[test]
    fn saved_palettes_and_swatches_survive_reload_and_bad_files_are_retained() {
        let dir = std::env::temp_dir().join(format!(
            "symphos-colors-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("colors.json");
        let mut library = Library::load(path.clone());
        library.data.palettes.push(NamedPalette {
            name: "My set".into(),
            gradient: Palette::Aurora.gradient(&AppTheme::default()),
        });
        library.data.swatches.push(Swatch {
            name: "Accent".into(),
            color: [20, 180, 210],
            alpha: 255,
        });
        library.save();
        let restored = Library::load(path.clone());
        assert_eq!(
            restored.data.palettes[0].gradient,
            library.data.palettes[0].gradient
        );
        assert_eq!(restored.data.swatches[0].color, [20, 180, 210]);
        std::fs::write(&path, b"bad").unwrap();
        let rejected = Library::load(path.clone());
        assert!(rejected.notice.is_some());
        assert_eq!(
            std::fs::read(path.with_extension("rejected.json")).unwrap(),
            b"bad"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn library_rejects_duplicate_names_and_unbounded_data() {
        let p = NamedPalette {
            name: "Mine".into(),
            gradient: Palette::Ice.gradient(&AppTheme::default()),
        };
        let mut data = LibraryData {
            version: 1,
            palettes: vec![p.clone()],
            swatches: vec![],
        };
        assert!(Library::decode(&serde_json::to_vec(&data).unwrap()).is_some());
        data.version = 2;
        assert!(Library::decode(&serde_json::to_vec(&data).unwrap()).is_none());
        data.version = 1;
        let mut duplicate = p.clone();
        duplicate.name = "MINE".into();
        data.palettes.push(duplicate);
        assert!(Library::decode(&serde_json::to_vec(&data).unwrap()).is_none());
        data.palettes = vec![p; MAX_SAVED + 1];
        assert!(Library::decode(&serde_json::to_vec(&data).unwrap()).is_none());
        data.palettes.clear();
        data.swatches.push(Swatch {
            name: " ".into(),
            color: [0; 3],
            alpha: 255,
        });
        assert!(Library::decode(&serde_json::to_vec(&data).unwrap()).is_none());
    }
    #[test]
    fn direct_editor_inserts_moves_and_deletes_stops_without_resampling_other_colors() {
        let ctx = egui::Context::default();
        let original = Gradient::from_hex(&[0xff0000, 0x0000ff]);
        let mut editor = Editor {
            gradient: original,
            source: Palette::Custom(original),
            name: String::new(),
            swatch_name: String::new(),
            selected: 0,
            dragging: false,
        };
        let draw = |editor: &mut Editor, events| {
            let mut bar = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(280.0, 200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    editor.gradient_bar(ui);
                    bar = ui
                        .data(|d| d.get_temp(ui.id().with("gradient-bar")))
                        .unwrap();
                },
            );
            output.textures_delta.clear();
            bar
        };
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let bar = draw(&mut editor, vec![]);
        draw(&mut editor, vec![]);
        let p = |t: f32, y: f32| egui::pos2(egui::lerp(bar.x_range(), t), y);
        let at = p(0.25, bar.center().y);
        for pressed in [true, false] {
            draw(
                &mut editor,
                vec![egui::Event::PointerMoved(at), pointer(at, pressed)],
            );
        }
        assert_eq!(editor.gradient.count, 3);
        assert_eq!(editor.selected, 1);
        let color = editor.gradient.colors[1];
        let start = p(0.25, bar.bottom() + 8.0);
        let finish = p(0.78, bar.bottom() + 8.0);
        draw(
            &mut editor,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        draw(&mut editor, vec![egui::Event::PointerMoved(finish)]);
        draw(&mut editor, vec![pointer(finish, false)]);
        let gradient = editor.gradient;
        assert!((f32::from(gradient.stop_positions()[1]) / 65535.0 - 0.78).abs() < 0.01);
        assert_eq!(
            gradient.colors[..3],
            [original.colors[0], color, original.colors[1]]
        );
        assert_eq!(
            gradient.sample_rgba(f32::from(gradient.stop_positions()[1]) / 65535.0)[..3],
            color
        );
        let roundtrip: Gradient =
            serde_json::from_value(serde_json::to_value(gradient).unwrap()).unwrap();
        assert_eq!(roundtrip, gradient);
        assert_eq!(
            roundtrip.gpu_positions()[0][1],
            f32::from(gradient.stop_positions()[1]) / 65535.0
        );
        draw(
            &mut editor,
            vec![egui::Event::Key {
                key: egui::Key::Delete,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(editor.gradient.count, 2);
        assert_eq!(editor.gradient.colors[..2], original.colors[..2]);
        assert_eq!(editor.gradient.stop_positions()[..2], [0, u16::MAX]);
    }

    #[test]
    fn uneven_stops_support_crossing_reversal_alpha_and_cyclic_wrap() {
        let mut gradient = Gradient::from_hex(&[0xff0000, 0x00ff00, 0x0000ff]);
        gradient.alpha[1] = 127;
        let index = gradient.move_stop(1, 12000);
        assert_eq!(index, 1);
        assert_eq!(gradient.sample_rgba(12000.0 / 65535.0), [0, 255, 0, 127]);
        let index = gradient.move_stop(0, 45000);
        assert_eq!(index, 1);
        assert_eq!(gradient.colors[1], [255, 0, 0]);
        gradient.cyclic = true;
        let sample = gradient.sample_rgba(0.0);
        assert_eq!(sample, gradient.sample_rgba(1.0));
        assert_eq!(sample, [0, 0, 255, 255]);
        gradient.reverse();
        assert_eq!(gradient.stop_positions()[..3], [0, 20535, 53535]);
        assert_eq!(gradient.alpha[2], 127);
        let mut bad = serde_json::to_value(gradient).unwrap();
        bad["positions"][0] = 65535.into();
        assert!(serde_json::from_value::<Gradient>(bad).is_err());
    }

    #[test]
    fn colors_drawer_creates_and_cancels_swatches_with_gradient_editor_closed() {
        let dir =
            std::env::temp_dir().join(format!("symphos-swatch-drawer-{}", std::process::id()));
        let path = dir.join("colors.json");
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let theme = AppTheme::default();
        let shared = Arc::new(Mutex::new(Library {
            path: path.clone(),
            data: LibraryData::default(),
            notice: None,
        }));
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("color-library"), shared.clone()));
        let mut palette = Palette::Spectrum;
        let original = palette;
        let render = |palette: &mut Palette, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(240.0, 470.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::workspace_ui::sidebar_style(ui, &theme);
                    egui::ScrollArea::vertical().show(ui, |ui| palette.editor(ui, true, None));
                },
            );
            output.textures_delta.clear();
            output
        };
        let label = |out: &egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.job.text == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let click = |palette: &mut Palette, pos| {
            let pointer = |pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            render(palette, vec![egui::Event::PointerMoved(pos), pointer(true)]);
            render(palette, vec![pointer(false)]);
            render(palette, vec![])
        };
        render(&mut palette, vec![]);
        let out = render(&mut palette, vec![]);
        assert!(label(&out, "+ New swatch").y < 45.0);
        click(&mut palette, label(&out, "+ New swatch"));
        let out = render(&mut palette, vec![egui::Event::Text("Warm sand".into())]);
        let hex = format!(
            "{:02X}{:02X}{:02X}",
            original.gradient(&theme).colors[0][0],
            original.gradient(&theme).colors[0][1],
            original.gradient(&theme).colors[0][2]
        );
        let pos = label(&out, &hex);
        click(&mut palette, pos);
        let out = render(
            &mut palette,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Text("C9A37580".into()),
            ],
        );
        let out = click(&mut palette, label(&out, "Save swatch"));
        assert_eq!(palette, original);
        let restored = Library::load(path.clone());
        assert_eq!(restored.data.swatches.len(), 1);
        assert_eq!(restored.data.swatches[0].name, "Warm sand");
        assert_eq!(restored.data.swatches[0].color, [201, 163, 117]);
        assert_eq!(restored.data.swatches[0].alpha, 128);

        click(&mut palette, label(&out, "+ New swatch"));
        let out = render(&mut palette, vec![egui::Event::Text("Discard".into())]);
        click(&mut palette, label(&out, "Cancel"));
        assert_eq!(Library::load(path.clone()).data.swatches.len(), 1);
        assert_eq!(palette, original);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn color_editor_saves_a_named_palette_and_swatch_from_ui() {
        let dir = std::env::temp_dir().join(format!("symphos-color-ui-{}", std::process::id()));
        let path = dir.join("colors.json");
        let ctx = egui::Context::default();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.animation_time = 0.0);
        }
        let shared = Arc::new(Mutex::new(Library {
            path: path.clone(),
            data: LibraryData::default(),
            notice: None,
        }));
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("color-library"), shared.clone()));
        let mut palette = Palette::Spectrum;
        let render = |palette: &mut Palette, events| {
            let mut id = egui::Id::NULL;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(320.0, 1800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::workspace_ui::sidebar_style(ui, &AppTheme::default());
                    id = ui.id().with("gradient-editor");
                    palette.controls(ui);
                },
            );
            output.textures_delta.clear();
            (output, id)
        };
        let locate = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (output, id) = render(&mut palette, vec![]);
        render(&mut palette, vec![]);
        let pos = locate(&output, "Edit gradient & swatches");
        for pressed in [true, false] {
            render(
                &mut palette,
                vec![egui::Event::PointerMoved(pos), pointer(pos, pressed)],
            );
        }
        let mut editor = ctx.data(|d| d.get_temp::<Editor>(id)).unwrap();
        editor.name = "Stage colors".into();
        editor.swatch_name = "Warm white".into();
        editor.gradient.colors[0] = [240, 238, 220];
        ctx.data_mut(|d| d.insert_temp(id, editor));
        let (output, _) = render(&mut palette, vec![]);
        let pos = locate(&output, "Save palette");
        // The button and group label share text; choose the last (button) occurrence.
        let pos = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Save palette" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .next_back()
            .unwrap_or(pos);
        for pressed in [true, false] {
            render(
                &mut palette,
                vec![egui::Event::PointerMoved(pos), pointer(pos, pressed)],
            );
        }
        assert_eq!(shared.lock().unwrap().data.palettes[0].name, "Stage colors");
        let (output, _) = render(&mut palette, vec![]);
        let pos = locate(&output, "Swatches");
        for pressed in [true, false] {
            render(
                &mut palette,
                vec![egui::Event::PointerMoved(pos), pointer(pos, pressed)],
            );
        }
        let (output, _) = render(&mut palette, vec![]);
        let pos = locate(&output, "Save selected color");
        for pressed in [true, false] {
            render(
                &mut palette,
                vec![egui::Event::PointerMoved(pos), pointer(pos, pressed)],
            );
        }
        let restored = Library::load(path);
        assert_eq!(restored.data.swatches[0].color, [240, 238, 220]);
        assert_eq!(restored.data.swatches[0].name, "Warm white");
        assert_eq!(palette, Palette::Custom(restored.data.palettes[0].gradient));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod opacity_tests {
    use super::*;
    #[test]
    fn gradient_opacity_reaches_cpu_gpu_resampling_and_saved_palettes() {
        let mut gradient = Gradient::from_hex(&[0xff0000, 0x0000ff]);
        gradient.alpha[0] = 0;
        gradient.alpha[1] = 128;
        assert_eq!(gradient.color(0.0).a(), 0);
        assert_eq!(gradient.color(1.0).a(), 128);
        assert_eq!(gradient.gpu()[0][3], 0.0);
        assert_eq!(gradient.gpu()[1][3], 128.0 / 255.0);
        let resized = gradient.resample(4);
        assert_eq!((resized.alpha[0], resized.alpha[3]), (0, 128));
        assert_eq!(
            resized.colors[0],
            [255, 0, 0],
            "transparent stops retain their RGB color"
        );
        let midpoint = gradient.sample_rgba(0.5);
        assert_eq!(midpoint, [127, 0, 127, 64]);
        let mut saved = serde_json::to_value(gradient).unwrap();
        assert_eq!(
            serde_json::from_value::<Gradient>(saved.clone()).unwrap(),
            gradient
        );
        saved.as_object_mut().unwrap().remove("alpha");
        assert_eq!(
            serde_json::from_value::<Gradient>(saved).unwrap().alpha,
            [255; 8]
        );
        let swatch: Swatch = serde_json::from_str(r#"{"name":"Old","color":[1,2,3]}"#).unwrap();
        assert_eq!(swatch.alpha, 255);
    }
}
