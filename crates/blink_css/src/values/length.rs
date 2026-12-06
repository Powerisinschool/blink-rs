use crate::values::types::{
    AbsoluteLengthUnit, AllowedNumericRange, RelativeLengthUnit, SpecifiedLength,
};
use blink_core::units::AppUnit;
use cssparser::{ParseError, Parser, Token};
use std::str::FromStr;

/// Convenience wrapper for parsing a CSS <length> value and returning the
/// corresponding AppUnit if valid, or None if invalid.
pub fn parse_absolute_length(value: &str) -> Option<AppUnit> {
    parse_length(value, AllowedNumericRange::Any)?.as_absolute()
}

/// Convenience wrapper for parsing a CSS <length> value and returning the
/// corresponding AppUnit if valid and non-negative, or None if invalid or negative.
pub fn parse_non_negative_absolute_length(value: &str) -> Option<AppUnit> {
    parse_length(value, AllowedNumericRange::NonNegative)?.as_absolute()
}

/// General entry point for parsing a CSS <length> value (relative or absolute)
/// Returns a corresponding SpecifiedLength if valid, or None if invalid.
pub fn parse_length(value: &str, range: AllowedNumericRange) -> Option<SpecifiedLength> {
    let mut parser = Parser::new(value);

    let length = parse_length_token(&mut parser, range).ok()?;
    parser.expect_exhausted().ok()?;

    Some(length)
}

#[derive(Clone, Debug, PartialEq)]
pub enum LengthParseError<'a> {
    OutOfRange,
    InvalidAbsoluteValue,
    InvalidUnit,
    UnexpectedToken(Token<'a>),
}

pub(super) fn parse_length_token<'a>(
    parser: &mut Parser<'a>,
    range: AllowedNumericRange,
) -> Result<SpecifiedLength, ParseError<LengthParseError<'a>>> {
    match parser.next()? {
        Token::Dimension { value, unit, .. } => {
            if !range.allows(*value) {
                Err(ParseError::custom(LengthParseError::OutOfRange))
            } else if let Ok(unit) = AbsoluteLengthUnit::from_str(unit) {
                unit.to_app_units(*value)
                    .map(SpecifiedLength::Absolute)
                    .ok_or(ParseError::custom(LengthParseError::InvalidAbsoluteValue))
            } else if let Ok(unit) = RelativeLengthUnit::from_str(unit) {
                let length = match unit {
                    RelativeLengthUnit::Em => SpecifiedLength::Em(*value),
                    RelativeLengthUnit::Rem => SpecifiedLength::Rem(*value),
                };
                Ok(length)
            } else {
                Err(ParseError::custom(LengthParseError::InvalidUnit))
            }
        }
        Token::Number { value, .. } if *value == 0.0 => {
            Ok(SpecifiedLength::Absolute(AppUnit::ZERO))
        }
        token => Err(ParseError::custom(LengthParseError::UnexpectedToken(
            token.clone(),
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::AllowedNumericRange::{Any, NonNegative};
    use crate::values::SpecifiedLength::{Em, Rem};
    use cssparser::ParseErrorKind;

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
    fn test_relative_lengths() {
        let cases = [
            ("2em", Any, Em(2.0)),
            ("1.5REM", Any, Rem(1.5)),
            ("-2em", Any, Em(-2.0)),
            ("-2rem", Any, Rem(-2.0)),
            ("2em", NonNegative, Em(2.0)),
            ("0em", NonNegative, Em(0.0)),
            ("0rem", NonNegative, Rem(0.0)),
        ];

        for (input, range, expected) in cases {
            assert_eq!(
                parse_length(input, range),
                Some(expected),
                "Incorrect conversion for input: {} \nwith range {:?}",
                input,
                range
            );
        }
    }
    #[test]
    fn test_invalid_non_negative_lengths() {
        let cases = ["-0.001px", "-2em", "-2rem"];

        for input in cases {
            assert!(
                parse_length(input, AllowedNumericRange::NonNegative).is_none(),
                "Unexpected valid non-negative length: {input:?}"
            );
        }
    }
    #[test]
    fn test_invalid_general_lengths() {
        let cases = ["1e40em", "1e40rem", "2em 3rem", "150%", "2vw"];

        for input in cases {
            assert!(
                parse_length(input, AllowedNumericRange::Any).is_none(),
                "Unexpected valid length: {input:?}"
            );
        }
    }

    #[test]
    fn test_error_contract() {
        let cases = [
            ("-2em", NonNegative, LengthParseError::OutOfRange),
            ("1e20px", Any, LengthParseError::InvalidAbsoluteValue),
            ("2foo", Any, LengthParseError::InvalidUnit),
            (
                "150%",
                Any,
                LengthParseError::UnexpectedToken(Token::Percentage {
                    has_sign: false,
                    unit_value: 1.5,
                    int_value: Some(150),
                }),
            ),
            (
                "auto",
                Any,
                LengthParseError::UnexpectedToken(Token::Ident("auto".into())),
            ),
        ];
        for (input, range, expected) in cases {
            let parser = &mut Parser::new(input);
            assert_eq!(
                parse_length_token(parser, range).err().map(|e| e.kind),
                Some(ParseErrorKind::Custom(expected)),
                "Incorrect error for input: {}",
                input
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
    fn test_parse_length_token_is_composable() {
        let input = "10px 2cm 1.5em 2rem";
        let mut parser = Parser::new(input);

        assert_eq!(
            parse_length_token(&mut parser, AllowedNumericRange::Any)
                .ok()
                .and_then(|au| au.as_absolute())
                .map(|au| au.raw()),
            Some(600),
            "Incorrect conversion for first token in input: {}",
            input
        );
        assert_eq!(
            parse_length_token(&mut parser, AllowedNumericRange::Any)
                .ok()
                .and_then(|au| au.as_absolute())
                .map(|au| au.raw()),
            Some(4535),
            "Incorrect conversion for second token in input: {}",
            input
        );
        assert_eq!(
            parse_length_token(&mut parser, AllowedNumericRange::Any).ok(),
            Some(SpecifiedLength::Em(1.5)),
            "Incorrect conversion for third token in input: {}",
            input
        );
        assert_eq!(
            parse_length_token(&mut parser, AllowedNumericRange::Any).ok(),
            Some(SpecifiedLength::Rem(2.0)),
            "Incorrect conversion for fourth token in input: {}",
            input
        );
        assert!(parser.expect_exhausted().is_ok());
    }
}
