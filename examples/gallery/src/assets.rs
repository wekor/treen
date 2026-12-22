//! The native app and headless previews share the same image directory.

use treen::gpui::AssetSource;

pub(crate) fn source() -> impl AssetSource {
    treen::assets!("assets")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use treen::gpui::{Image, ImageFormat, SvgRenderer};

    #[test]
    fn the_sidebar_mark_loads_from_the_application_directory() {
        let assets = Arc::new(source());
        let bytes = assets.load("mark.svg").unwrap().unwrap();
        let renderer = SvgRenderer::new(assets);
        let svg = renderer.parse_svg(&bytes).unwrap();
        renderer.render_parsed(&svg, 1.).unwrap();
    }

    #[test]
    fn svg_and_png_examples_decode_in_color() {
        let assets = Arc::new(source());
        for (path, format) in [("bloom.svg", ImageFormat::Svg), ("dawn.png", ImageFormat::Png)] {
            let bytes = assets.load(path).unwrap().unwrap();
            let image = Image::from_bytes(format, bytes.into_owned())
                .to_image_data(SvgRenderer::new(assets.clone()))
                .unwrap();
            // Check opaque pixels so antialiasing a monochrome mask cannot satisfy the test.
            let mut colors = std::collections::HashSet::new();
            let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
            for pixel in pixels {
                if pixel[3] == 255 && (pixel[0] != pixel[1] || pixel[1] != pixel[2]) {
                    colors.insert(pixel);
                    if colors.len() == 4 {
                        break;
                    }
                }
            }
            assert_eq!(colors.len(), 4, "{path}");
        }
    }
}
