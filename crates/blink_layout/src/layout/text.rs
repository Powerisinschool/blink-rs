#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontID(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontInstance {
    pub id: FontID,
    pub size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// Distance above the baseline (positive)
    pub ascent: f32,
    /// Distance below the baseline (negative)
    pub descent: f32,
    /// Suggested space between lines
    pub line_gap: f32,
}

impl FontMetrics {
    pub fn natural_line_height(&self) -> f32 {
        self.ascent - self.descent + self.line_gap
    }

    pub fn synthetic(font_size: f32) -> Self {
        FontMetrics {
            ascent: font_size * 0.75,
            descent: -font_size * 0.25,
            line_gap: 0.0,
        }
    }
}

pub trait TextMeasurer {
    fn measure(&self, text: &str, font: FontInstance) -> f32;
    fn metrics(&self, font: FontInstance) -> FontMetrics;
}

pub struct FixedWidth {}

impl TextMeasurer for FixedWidth {
    fn measure(&self, text: &str, font: FontInstance) -> f32 {
        let scale = font.size / 16.0;
        (text.chars().count() as f32) * 10.0 * scale
    }

    fn metrics(&self, font: FontInstance) -> FontMetrics {
        FontMetrics::synthetic(font.size)
    }
}

pub struct FontdueMeasurer {
    pub font: fontdue::Font,
}

impl TextMeasurer for FontdueMeasurer {
    fn measure(&self, text: &str, font: FontInstance) -> f32 {
        let mut width = 0.0;
        for ch in text.chars() {
            // Fetch the exact layout width advance defined by font due properties
            width += self.font.metrics(ch, font.size).advance_width;
        }
        width
    }

    fn metrics(&self, font: FontInstance) -> FontMetrics {
        if let Some(metrics) = self.font.horizontal_line_metrics(font.size) {
            FontMetrics {
                ascent: metrics.ascent,
                descent: metrics.descent,
                line_gap: metrics.line_gap,
            }
        } else {
            FontMetrics::synthetic(font.size)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fixed_width_metrics_scale_with_font_size() {
        let measurer = FixedWidth {};

        let font = FontInstance {
            id: FontID(0),
            size: 32.0,
        };

        let metrics = measurer.metrics(font);
        assert_eq!(metrics.natural_line_height(), 32.0);
    }
}
