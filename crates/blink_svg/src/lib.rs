use blink_layout::geom::PhysicalOffset;
use blink_layout::layout::{FragmentArena, FragmentKind, LayoutFragment};
use blink_layout::style::{BorderSide, Color, EdgeSizes, StyleCache};
use blink_layout::walker::{FragmentWalker, Renderer};
use std::fmt::Write;

pub struct SvgRenderer<'a> {
    pub style_cache: &'a StyleCache,
    pub svg_content: String,
    pub font_family: String,
    pub font_size: f32,
}

pub struct RenderState {}

impl<'a> SvgRenderer<'a> {
    pub fn new(
        width: u32,
        height: u32,
        font_family: &str,
        font_size: f32,
        style_cache: &'a StyleCache,
    ) -> Self {
        // Initialize the SVG wrapper with the viewport dimensions
        let header = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{}" height="{}">"#,
            width, height, width, height
        );

        Self {
            svg_content: header,
            font_family: font_family.to_string(),
            font_size,
            style_cache,
        }
    }

    fn paint_text(&mut self, origin: PhysicalOffset, text: &str, color: Color) {
        let escaped_text = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let (r, g, b) = color.to_rgb();
        let opacity = f32::from(color.alpha()) / 255.0;

        write!(
            self.svg_content,
            "\n  <text x=\"{x}\" y=\"{y}\" font-family=\"{family}\" font-size=\"{size}px\" fill=\"rgb({r}, {g}, {b})\" fill-opacity=\"{opacity}\" dominant-baseline=\"hanging\">{escaped_text}</text>",
            x = origin.x,
            y = origin.y,
            family = self.font_family,
            size = self.font_size,
        )
            .expect("writing to a String cannot fail");
    }

    fn paint_borders(
        &mut self,
        origin: PhysicalOffset,
        width: f32,
        height: f32,
        borders: EdgeSizes<BorderSide>,
        current_color: Color,
    ) {
        if width <= 0.0 || height <= 0.0 {
            return;
        }

        let x = origin.x;
        let y = origin.y;
        let widths = borders.widths();
        let side_y = y + widths.top;
        let side_height = height - widths.top - widths.bottom;

        for (x, y, width, height, side) in [
            (x, y, width, widths.top, borders.top),
            (
                x + width - widths.right,
                side_y,
                widths.right,
                side_height,
                borders.right,
            ),
            (
                x,
                y + height - widths.bottom,
                width,
                widths.bottom,
                borders.bottom,
            ),
            (x, side_y, widths.left, side_height, borders.left),
        ] {
            if width <= 0.0 || height <= 0.0 {
                continue;
            }

            let color = side.color.resolve(current_color);
            let (r, g, b) = color.to_rgb();
            let opacity = f32::from(color.alpha()) / 255.0;
            write!(
                self.svg_content,
                "\n  <rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"rgb({r}, {g}, {b})\" fill-opacity=\"{opacity}\" />",
            )
                .expect("writing to a String cannot fail");
        }
    }

    pub fn finish(mut self) -> String {
        self.svg_content.push_str("\n</svg>");
        self.svg_content
    }
}

impl Renderer for SvgRenderer<'_> {
    type Context = RenderState;

    fn begin_fragment(
        &mut self,
        _fragment: &LayoutFragment,
        _abs_origin: PhysicalOffset,
        _ctx: &Self::Context,
    ) -> Self::Context {
        RenderState {}
    }

    fn paint_fragment(
        &mut self,
        fragment: &LayoutFragment,
        abs_origin: PhysicalOffset,
        _ctx: &Self::Context,
    ) {
        let width = fragment.width();
        let height = fragment.height();
        let style = fragment.style_id().and_then(|id| self.style_cache.get(id));

        match &fragment.kind {
            FragmentKind::Box => {
                if let Some(style) = style {
                    self.paint_borders(abs_origin, width, height, style.border, style.color);
                }
            }
            FragmentKind::Line => {}
            FragmentKind::Text(text) => {
                let color = style.map_or(Color::BLACK, |s| s.color);
                self.paint_text(abs_origin, text, color);
            }
        }
    }

    fn end_fragment(
        &mut self,
        _fragment: &LayoutFragment,
        _abs_origin: PhysicalOffset,
        _ctx: &Self::Context,
    ) {
    }
}

pub fn render_to_svg(
    arena: &FragmentArena,
    style_cache: &StyleCache,
    width: u32,
    height: u32,
    font_family: &str,
    font_size: f32,
) -> Result<String, String> {
    let mut renderer = SvgRenderer::new(width, height, font_family, font_size, style_cache);

    let Some(root_id) = arena.get_root() else {
        return Err("Failed to create root fragment ID".to_string());
    };

    FragmentWalker::walk(
        arena,
        root_id,
        &mut renderer,
        &RenderState {},
        PhysicalOffset::new(0.0, 0.0),
    );

    Ok(renderer.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_layout::style::{BorderStyle, SpecifiedColor};

    #[test]
    fn paints_border_sides_with_resolved_color_and_opacity() {
        let cache = StyleCache::default();
        let mut renderer = SvgRenderer::new(30, 30, "sans-serif", 16.0, &cache);
        let mut borders = EdgeSizes::all(BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            color: SpecifiedColor::CurrentColor,
        });
        borders.left.width = 3.0;
        borders.left.color = SpecifiedColor::Color(Color::new(255, 0, 0, 128));
        borders.right.style = BorderStyle::None;

        renderer.paint_borders(
            PhysicalOffset::new(4.0, 5.0),
            20.0,
            12.0,
            borders,
            Color::new(128, 0, 128, 255),
        );

        let svg = renderer.finish();
        let rects: Vec<_> = svg
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("<rect"))
            .collect();
        let alpha = 128.0_f32 / 255.0;
        let left = format!(
            r#"<rect x="4" y="7" width="3" height="8" fill="rgb(255, 0, 0)" fill-opacity="{alpha}" />"#,
        );
        assert_eq!(
            rects,
            [
                r#"<rect x="4" y="5" width="20" height="2" fill="rgb(128, 0, 128)" fill-opacity="1" />"#,
                r#"<rect x="4" y="15" width="20" height="2" fill="rgb(128, 0, 128)" fill-opacity="1" />"#,
                left.as_str(),
            ],
        );
    }

    #[test]
    fn paints_text_with_resolved_color_opacity_and_escaping() {
        let cache = StyleCache::default();
        let mut renderer = SvgRenderer::new(100, 40, "sans-serif", 16.0, &cache);

        renderer.paint_text(
            PhysicalOffset::new(8.0, 4.0),
            "a < b & c",
            Color::new(255, 0, 0, 255),
        );
        renderer.paint_text(
            PhysicalOffset::new(8.0, 20.0),
            "half",
            Color::new(0, 0, 128, 128),
        );

        let svg = renderer.finish();
        let texts: Vec<_> = svg
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("<text"))
            .collect();
        let alpha = 128.0_f32 / 255.0;
        let half = format!(
            r#"<text x="8" y="20" font-family="sans-serif" font-size="16px" fill="rgb(0, 0, 128)" fill-opacity="{alpha}" dominant-baseline="hanging">half</text>"#,
        );
        assert_eq!(
            texts,
            [
                r#"<text x="8" y="4" font-family="sans-serif" font-size="16px" fill="rgb(255, 0, 0)" fill-opacity="1" dominant-baseline="hanging">a &lt; b &amp; c</text>"#,
                half.as_str(),
            ],
        );
    }
}
