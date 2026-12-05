use blink_core::units::AppUnit;
use cssparser::match_ignore_ascii_case;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsoluteLengthUnit {
    Px,
    Pt,
    Pc,
    Mm,
    Cm,
    In,
    Q,
}

impl FromStr for AbsoluteLengthUnit {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match_ignore_ascii_case! {
            s,
            "px" => Ok(AbsoluteLengthUnit::Px),
            "pt" => Ok(AbsoluteLengthUnit::Pt),
            "pc" => Ok(AbsoluteLengthUnit::Pc),
            "mm" => Ok(AbsoluteLengthUnit::Mm),
            "cm" => Ok(AbsoluteLengthUnit::Cm),
            "in" => Ok(AbsoluteLengthUnit::In),
            "q" => Ok(AbsoluteLengthUnit::Q), // cssparser needs it to be lowercase for Q unit
            _ => Err(()),
        }
    }
}

impl AbsoluteLengthUnit {
    pub fn px_per_unit(self) -> f64 {
        match self {
            AbsoluteLengthUnit::Px => 1.0,
            AbsoluteLengthUnit::Pt => 96.0 / 72.0,
            AbsoluteLengthUnit::Pc => 16.0,
            AbsoluteLengthUnit::Mm => 96.0 / 25.4,
            AbsoluteLengthUnit::Cm => 96.0 / 2.54,
            AbsoluteLengthUnit::In => 96.0,
            AbsoluteLengthUnit::Q => 96.0 / (25.4 * 4.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecifiedLength {
    Absolute(AppUnit),
    Em(f32),
    Rem(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecifiedFontSize {
    Length(SpecifiedLength),
    Percentage(f32),
}
