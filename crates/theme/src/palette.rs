//! [Tailwind v4 color scales] used by shadcn/ui, converted from OKLCH to 8-bit sRGB.
//!
//! [Tailwind v4 color scales]: https://github.com/tailwindlabs/tailwindcss/blob/main/packages/tailwindcss/theme.css

use gpui::{Hsla, rgb};

/// Color scales for tinted icons, badges and status indicators.
/// Each family runs from 50 (lightest) to 950 (darkest).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ColorName {
    /// Cool neutral grays.
    Gray,
    /// Red tones.
    Red,
    /// Orange tones between red and amber.
    Orange,
    /// Golden tones used for the default warning colors.
    Amber,
    /// Green tones used for the default success colors.
    Green,
    /// Blue-green tones.
    Cyan,
    /// Light blues between cyan and blue.
    Sky,
    /// Blue tones used for the default information colors.
    Blue,
    /// Blue-leaning purples.
    Violet,
    /// Pink and magenta tones.
    Pink,
}

impl ColorName {
    /// An unknown level falls back to 500.
    pub fn scale(self, level: u32) -> Hsla {
        const LEVELS: [u32; 11] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
        let shades: &[u32; LEVELS.len()] = match self {
            Self::Gray => &[
                0xf9fafb, 0xf3f4f6, 0xe5e7eb, 0xd1d5dc, 0x99a1af, 0x6a7282, 0x4a5565, 0x364153, 0x1e2939, 0x101828,
                0x030712,
            ],
            Self::Red => &[
                0xfef2f2, 0xffe2e2, 0xffc9c9, 0xffa2a2, 0xff6467, 0xfb2c36, 0xe7000b, 0xc10007, 0x9f0712, 0x82181a,
                0x460809,
            ],
            Self::Orange => &[
                0xfff7ed, 0xffedd4, 0xffd6a7, 0xffb86a, 0xff8904, 0xff6900, 0xf54900, 0xca3500, 0x9f2d00, 0x7e2a0c,
                0x441306,
            ],
            Self::Amber => &[
                0xfffbeb, 0xfef3c6, 0xfee685, 0xffd230, 0xffb900, 0xfe9a00, 0xe17100, 0xbb4d00, 0x973c00, 0x7b3306,
                0x461901,
            ],
            Self::Green => &[
                0xf0fdf4, 0xdcfce7, 0xb9f8cf, 0x7bf1a8, 0x05df72, 0x00c950, 0x00a63e, 0x008236, 0x016630, 0x0d542b,
                0x032e15,
            ],
            Self::Cyan => &[
                0xecfeff, 0xcefafe, 0xa2f4fd, 0x53eafd, 0x00d3f2, 0x00b8db, 0x0092b8, 0x007595, 0x005f78, 0x104e64,
                0x053345,
            ],
            Self::Sky => &[
                0xf0f9ff, 0xdff2fe, 0xb8e6fe, 0x74d4ff, 0x00bcff, 0x00a6f4, 0x0084d1, 0x0069a8, 0x00598a, 0x024a70,
                0x052f4a,
            ],
            Self::Blue => &[
                0xeff6ff, 0xdbeafe, 0xbedbff, 0x8ec5ff, 0x51a2ff, 0x2b7fff, 0x155dfc, 0x1447e6, 0x193cb8, 0x1c398e,
                0x162456,
            ],
            Self::Violet => &[
                0xf5f3ff, 0xede9fe, 0xddd6ff, 0xc4b4ff, 0xa684ff, 0x8e51ff, 0x7f22fe, 0x7008e7, 0x5d0ec0, 0x4d179a,
                0x2f0d68,
            ],
            Self::Pink => &[
                0xfdf2f8, 0xfce7f3, 0xfccee8, 0xfda5d5, 0xfb64b6, 0xf6339a, 0xe60076, 0xc6005c, 0xa3004c, 0x861043,
                0x510424,
            ],
        };
        let index = LEVELS.binary_search(&level).unwrap_or(5);
        rgb(shades[index]).into()
    }
}
