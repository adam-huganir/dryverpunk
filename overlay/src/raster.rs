//! SVG to pixels with resvg.

use std::path::Path;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, FontdbResolver, fontdb};

pub struct Rasterizer {
    fonts: FontdbResolver,
    options: usvg::Options,
    scale: f32,
    pub width: u32,
    pub height: u32,
}

impl Rasterizer {
    /// Draws an SVG of `svg_w` × `svg_h` units at `scale` pixels per unit. The size is rounded up
    /// to even pixels, which video encoders want. `fonts` adds a folder of fonts to the system's.
    pub fn new(svg_w: f32, svg_h: f32, scale: f32, fonts: Option<&Path>) -> Self {
        let dir = fonts.map(Path::to_path_buf);
        let fonts = FontdbResolver::new(move || {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            if let Some(dir) = dir {
                db.load_fonts_dir(dir);
            }
            db
        });
        let even = |v: f32| ((v * scale).ceil() as u32).next_multiple_of(2);
        Rasterizer {
            fonts,
            options: usvg::Options::default(),
            scale,
            width: even(svg_w),
            height: even(svg_h),
        }
    }

    pub fn render(&self, svg: &str) -> Result<Pixmap, String> {
        let resolvers = usvg::Resolvers {
            font: &self.fonts,
            ..usvg::Resolvers::default()
        };
        let tree = usvg::Tree::from_str(svg, &self.options, &resolvers)
            .map_err(|e| format!("overlay SVG: {e}"))?;
        let mut pixmap = Pixmap::new(self.width, self.height).ok_or("overlay size is zero")?;
        resvg::render(
            &tree,
            Transform::from_scale(self.scale, self.scale),
            &mut pixmap.as_mut(),
        );
        Ok(pixmap)
    }

    /// A transparent frame, for video time outside the recording.
    pub fn blank(&self) -> Pixmap {
        Pixmap::new(self.width, self.height).expect("non-zero size checked in render")
    }
}

/// The pixels as straight (not premultiplied) RGBA, what ffmpeg's `rgba` input expects.
pub fn straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    let mut out = pixmap.data().to_vec();
    for px in out.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_rgba_undoes_premultiplying() {
        let mut pixmap = Pixmap::new(2, 1).unwrap();
        pixmap
            .data_mut()
            .copy_from_slice(&[64, 32, 0, 128, 10, 20, 30, 255]);
        assert_eq!(
            straight_rgba(&pixmap),
            vec![128, 64, 0, 128, 10, 20, 30, 255]
        );
    }

    #[test]
    fn size_rounds_up_to_even_pixels() {
        let r = Rasterizer::new(958.0, 300.0, 1.5, None);
        assert_eq!((r.width, r.height), (1438, 450));
    }
}
