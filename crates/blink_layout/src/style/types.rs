use crate::layout::text::FontMetrics;

// https://drafts.csswg.org/css-display/#the-display-properties
// https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/display
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayOutside {
    Block,
    Inline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayInside {
    Flow,
    FlowRoot,
    Table,
    Flex,
    Grid,
    GridLanes,
    Ruby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    None,
    Box {
        outside: DisplayOutside,
        inside: DisplayInside,
        list_item: bool,
    },
}

impl Default for Display {
    fn default() -> Self {
        Display::INLINE
    }
}

impl Display {
    pub const BLOCK: Self = Display::Box {
        outside: DisplayOutside::Block,
        inside: DisplayInside::Flow,
        list_item: false,
    };
    pub const INLINE: Self = Display::Box {
        outside: DisplayOutside::Inline,
        inside: DisplayInside::Flow,
        list_item: false,
    };
    pub const INLINE_BLOCK: Self = Display::Box {
        outside: DisplayOutside::Inline,
        inside: DisplayInside::FlowRoot,
        list_item: false,
    };

    pub fn outside(self) -> Option<DisplayOutside> {
        match self {
            Display::Box { outside, .. } => Some(outside),
            _ => None,
        }
    }

    pub fn inside(self) -> Option<DisplayInside> {
        match self {
            Display::Box { inside, .. } => Some(inside),
            _ => None,
        }
    }

    pub fn is_none(self) -> bool {
        self == Display::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255, 255);
    pub const BLACK: Self = Self::new(0, 0, 0, 255);

    pub fn is_transparent(&self) -> bool {
        self.a == 0
    }

    pub fn red(&self) -> u8 {
        self.r
    }

    pub fn green(&self) -> u8 {
        self.g
    }

    pub fn blue(&self) -> u8 {
        self.b
    }

    pub fn alpha(&self) -> u8 {
        self.a
    }

    pub fn to_rgb(&self) -> (u8, u8, u8) {
        (self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecifiedColor {
    CurrentColor,
    Color(Color),
}

impl SpecifiedColor {
    pub fn resolve(self, current_color: Color) -> Color {
        match self {
            SpecifiedColor::CurrentColor => current_color,
            SpecifiedColor::Color(color) => color,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSide {
    pub color: SpecifiedColor,
    pub width: f32,
    pub style: BorderStyle,
}

impl Default for BorderSide {
    fn default() -> Self {
        BorderSide {
            color: SpecifiedColor::CurrentColor,
            width: f32::NAN,
            style: BorderStyle::None,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct EdgeSizes<T = f32> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T: Copy> EdgeSizes<T> {
    pub fn all(value: T) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }
}

impl EdgeSizes<f32> {
    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

impl<T: std::ops::Add<Output = T>> std::ops::Add for EdgeSizes<T> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            top: self.top + rhs.top,
            right: self.right + rhs.right,
            bottom: self.bottom + rhs.bottom,
            left: self.left + rhs.left,
        }
    }
}

impl EdgeSizes<BorderSide> {
    pub fn widths(self) -> EdgeSizes<f32> {
        let effective = |s: BorderSide| {
            if s.style == BorderStyle::None || s.width.is_nan() {
                0.0
            } else {
                s.width
            }
        };

        EdgeSizes {
            top: effective(self.top),
            right: effective(self.right),
            bottom: effective(self.bottom),
            left: effective(self.left),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontStyle {
    pub size: f32,
    pub line_height: LineHeight,
    pub families: Vec<FontFamily>,
}

impl Default for FontStyle {
    fn default() -> Self {
        Self {
            size: 16.0,
            line_height: LineHeight::Normal,
            families: vec![FontFamily::Generic(GenericFontFamily::SansSerif)],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    Normal,
    Number(f32),
    Length(f32),
}

impl LineHeight {
    pub fn resolve(self, font_size: f32, metrics: FontMetrics) -> f32 {
        match self {
            LineHeight::Normal => metrics.natural_line_height(),
            LineHeight::Number(n) => n * font_size,
            LineHeight::Length(l) => l,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Named(String),
    Generic(GenericFontFamily),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenericFontFamily {
    Serif,
    SansSerif,
    Monospace,
    Cursive,
    Fantasy,
}

#[derive(Debug, Clone)]
pub struct ComputedStyle {
    // Structural properties
    pub display: Display,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub margin: EdgeSizes,
    pub padding: EdgeSizes,
    // Visual properties
    pub color: Color,
    pub border: EdgeSizes<BorderSide>,
    pub font: FontStyle,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self {
            display: Display::default(),
            width: None,
            height: None,
            margin: EdgeSizes::default(),
            padding: EdgeSizes::default(),
            color: Color::BLACK,
            border: EdgeSizes::default(),
            font: FontStyle::default(),
        }
    }
}

impl ComputedStyle {
    pub fn new(display: Display, width: Option<f32>, height: Option<f32>) -> Self {
        ComputedStyle {
            display,
            width,
            height,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edge_sizes_helpers() {
        let uniform = EdgeSizes::all(12.0);
        assert_eq!(uniform.horizontal(), 24.0);
        assert_eq!(uniform.vertical(), 24.0);

        let asymmetric = EdgeSizes {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0,
        };
        assert_eq!(asymmetric.horizontal(), 6.0);
        assert_eq!(asymmetric.vertical(), 4.0);

        let borders = EdgeSizes {
            top: BorderSide {
                color: SpecifiedColor::CurrentColor,
                width: 5.0,
                style: BorderStyle::Solid,
            },
            right: BorderSide {
                color: SpecifiedColor::CurrentColor,
                width: 8.0,
                style: BorderStyle::None,
            },
            bottom: BorderSide::default(),
            left: BorderSide {
                color: SpecifiedColor::CurrentColor,
                width: 2.5,
                style: BorderStyle::Solid,
            },
        };

        assert_eq!(
            borders.widths(),
            EdgeSizes {
                top: 5.0,
                right: 0.0,
                bottom: 0.0,
                left: 2.5,
            }
        );
    }

    #[test]
    fn test_default_color_is_opaque_black() {
        assert_eq!(ComputedStyle::default().color, Color::BLACK);
        assert_eq!(
            ComputedStyle::new(Display::BLOCK, None, None).color,
            Color::BLACK
        );
    }

    #[test]
    fn test_default_typography() {
        let font = ComputedStyle::default().font;
        assert_eq!(font, FontStyle::default());
        assert_eq!(font.size, 16.0);
        assert_eq!(font.line_height, LineHeight::Normal);
        assert_eq!(
            font.families.first(),
            Some(&FontFamily::Generic(GenericFontFamily::SansSerif))
        );
    }

    #[test]
    fn test_specified_color_resolve() {
        let red = Color::new(255, 0, 0, 255);
        let navy = Color::new(0, 0, 128, 255);
        assert_eq!(SpecifiedColor::CurrentColor.resolve(red), red);
        assert_eq!(SpecifiedColor::Color(navy).resolve(red), navy);
    }
}
