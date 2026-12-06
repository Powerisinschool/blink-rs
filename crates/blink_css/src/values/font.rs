use super::length::{LengthParseError, parse_length_token};
use super::{AllowedNumericRange, SpecifiedLength};
use cssparser::{ParseErrorKind, Token};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecifiedFontSize {
    Length(SpecifiedLength),
    /// Stores a percentage value as a float multiplier (e.g., 150% is stored as 1.5).
    Percentage(f32),
}

pub fn parse_font_size(value: &str) -> Option<SpecifiedFontSize> {
    let mut parser = cssparser::Parser::new(value);
    let font_size = parse_length_token(&mut parser, AllowedNumericRange::NonNegative);
    parser.expect_exhausted().ok()?;
    match font_size {
        Ok(length) => Some(SpecifiedFontSize::Length(length)),
        Err(cssparser::ParseError {
            kind:
                ParseErrorKind::Custom(LengthParseError::UnexpectedToken(Token::Percentage {
                    unit_value: value,
                    ..
                })),
        }) => AllowedNumericRange::NonNegative
            .allows(value)
            .then_some(SpecifiedFontSize::Percentage(value)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::SpecifiedFontSize::Percentage;
    use crate::values::SpecifiedLength::{Em, Rem};

    #[test]
    fn test_parse_absolute_font_sizes() {
        let cases = [("24px", 1440), ("12pt", 960), ("0", 0)];

        for (input, expected) in cases {
            assert_eq!(
                parse_font_size(input).and_then(|size| match size {
                    SpecifiedFontSize::Length(SpecifiedLength::Absolute(au)) => Some(au.raw()),
                    _ => None,
                }),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_parse_relative_font_sizes() {
        let cases = [("2em", Em(2.0)), ("1.5rem", Rem(1.5))];

        for (input, expected) in cases {
            assert_eq!(
                parse_font_size(input).and_then(|size| match size {
                    SpecifiedFontSize::Length(val) => Some(val),
                    _ => None,
                }),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_parse_percentage_font_sizes() {
        let cases = [
            ("150%", 1.5),
            ("200%", 2.0),
            ("50%", 0.5),
            ("0%", 0.0),
            ("-0%", 0.0),
            (".5%", 0.005),
            ("1e40%", 1e38),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_font_size(input),
                Some(Percentage(expected)),
                "Incorrect percentage conversion for {input:?}"
            );
        }
    }

    #[test]
    fn test_parse_invalid_font_sizes() {
        let cases = [
            "-0.001px",
            "-2em",
            "-2rem",
            "-50%",
            "1e40em",
            "1e40rem",
            "1e41%",
            "12px 2em",
            "150% 12px",
            "auto",
            "12",
            "",
        ];

        for input in cases {
            assert!(
                parse_font_size(input).is_none(),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }
}
