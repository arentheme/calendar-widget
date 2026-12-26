use resvg::tiny_skia;
use resvg::usvg::{self, TreeParsing};

pub const APP_SVG: &[u8] = include_bytes!("../assets/icon.svg");

pub fn render(svg: &[u8], size: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let tree = resvg::Tree::from_usvg(&tree);
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size.width().max(tree.size.height());
    tree.render(tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(pixmap)
}

pub fn rgba(size: u32) -> Vec<u8> {
    let Some(pixmap) = render(APP_SVG, size) else {
        return vec![0; (size * size * 4) as usize];
    };
    let mut px = pixmap.data().to_vec();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    px
}

pub fn png(size: u32) -> Option<Vec<u8>> {
    render(APP_SVG, size)?.encode_png().ok()
}
