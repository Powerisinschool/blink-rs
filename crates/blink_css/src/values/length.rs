use crate::values::types::AbsoluteLengthUnit;
use blink_core::units::AppUnit;
use cssparser::{Parser, Token};
use std::str::FromStr;

pub enum AllowedNumericRange {
    Any,
    NonNegative,
}

/// Parses a CSS <length> value and returns the corresponding AppUnit if valid, or None if invalid.
pub fn parse_absolute_length(value: &str) -> Option<AppUnit> {
    let mut parser = Parser::new(value);

    let length = parse_absolute_length_token(&mut parser, AllowedNumericRange::Any)?;
    parser.expect_exhausted().ok()?;

    Some(length)
}

/// Parses a CSS <length> value and returns the corresponding AppUnit if valid *and non-negative*,
/// or None if invalid or negative.
pub fn parse_non_negative_absolute_length(value: &str) -> Option<AppUnit> {
    let mut parser = Parser::new(value);

    let length = parse_absolute_length_token(&mut parser, AllowedNumericRange::NonNegative)?;
    parser.expect_exhausted().ok()?;

    Some(length)
}

fn parse_absolute_length_token(
    parser: &mut Parser<'_>,
    range: AllowedNumericRange,
) -> Option<AppUnit> {
    let min_value = match range {
        AllowedNumericRange::Any => f64::NEG_INFINITY,
        AllowedNumericRange::NonNegative => 0.0,
    };

    match parser.next().ok()? {
        Token::Dimension { value, unit, .. } => {
            let unit = AbsoluteLengthUnit::from_str(unit).ok()?;
            let px_value = (*value as f64) * unit.px_per_unit();
            if px_value < min_value {
                return None;
            }
            AppUnit::from_px(px_value)
        }
        Token::Number { value, .. } if *value == 0.0 => Some(AppUnit::ZERO),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_absolute_length_units() {
        let cases = [
            ("1px", 60),
            ("1in", 5760),
            ("1cm", 2268),
            ("1mm", 227),
            ("1Q", 57),
            ("1pt", 80),
            ("1pc", 960),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_equivalent_absolute_lengths() {
        let cases = ["96px", "1in", "2.54cm", "25.4mm", "101.6Q", "72pt", "6pc"];

        let expected_value = AppUnit::from_px(96.0).expect("Failed to create AppUnit from px");
        for input in cases {
            assert_eq!(
                parse_absolute_length(input),
                Some(expected_value),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_fractional_and_signed_lengths() {
        let cases = [
            ("12.5px", 750),
            ("0.5in", 2880),
            ("0.1cm", 227),
            ("-2px", -120),
            ("-1in", -5760),
            ("+12pt", 960),
            (".5px", 30),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_invalid_absolute_lengths() {
        let invalid = [
            "",
            "px",
            "12",
            "12 px",
            "12\tpx",
            "12.px",
            "12foo",
            "12px/**/24px",
            "NaNpx",
            "infpx",
            "1e308in",
            "1e40px",
            "12px 24px",
            "12pxjunk",
            "0foo",
            "2em",
            "2rem",
            "50%",
            "auto",
            "calc(1px + 2px)",
        ];

        for input in invalid {
            assert!(
                parse_absolute_length(input).is_none(),
                "Unexpected valid length: {input:?}"
            );
        }
    }

    #[test]
    fn test_case_insensitive_units() {
        let cases = [
            ("16PX", 960),
            ("1IN", 5760),
            ("1Cm", 2268),
            ("1Mm", 227),
            ("1q", 57),
            ("12PT", 960),
            ("1Pc", 960),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_unitless_zero() {
        let cases = ["0", "0.0", "-0", "+0", ".0"];
        let expected = AppUnit::ZERO;

        for input in cases {
            assert_eq!(
                parse_absolute_length(input),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_non_negative_absolute_length() {
        let valid_cases = [("24px", 1440), ("0.001px", 0), ("0px", 0), ("-0px", 0)];

        for (input, expected) in valid_cases {
            assert_eq!(
                parse_non_negative_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_invalid_non_negative_absolute_length() {
        let invalid_cases = ["-24px", "-0.001in", "-0.0001cm", "-1in"];

        for input in invalid_cases {
            assert!(
                parse_non_negative_absolute_length(input).is_none(),
                "Unexpected valid non-negative length: {input:?}"
            );
        }
    }

    #[test]
    fn test_scientific_notation() {
        let cases = [
            ("1e2px", 6000),
            ("1E2px", 6000),
            ("1e-1px", 6),
            ("2.5e1pt", 2000),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_proper_conversion_order() {
        let cases = [("100cm", 226772)];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_whitespace_and_comments() {
        let cases = [
            (" 12px ", 720),
            ("12px /* comment */", 720),
            ("/* comment */ 12px", 720),
        ];

        for (input, expected) in cases {
            assert_eq!(
                parse_absolute_length(input).map(|au| au.raw()),
                Some(expected),
                "Incorrect conversion for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_parse_absolute_length_token_is_composable() {
        let input = "10px 2cm";
        let mut parser = Parser::new(input);

        assert_eq!(
            parse_absolute_length_token(&mut parser, AllowedNumericRange::Any).map(|au| au.raw()),
            Some(600),
            "Incorrect conversion for first token in input: {}",
            input
        );
        assert_eq!(
            parse_absolute_length_token(&mut parser, AllowedNumericRange::Any).map(|au| au.raw()),
            Some(4535),
            "Incorrect conversion for second token in input: {}",
            input
        );
        parser.expect_exhausted().ok();
    }
}
