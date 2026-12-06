/// A fixed-point length representing 1/60th of a CSS pixel per unit.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AppUnit(i32);

impl AppUnit {
    pub const PER_PX: i32 = 60;
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(Self::PER_PX);
    pub const HALF: Self = Self(Self::PER_PX / 2);
    pub const THIRD: Self = Self(Self::PER_PX / 3);

    pub fn from_px(px: f64) -> Option<Self> {
        if !px.is_finite() {
            return None;
        }

        let initial = (px * AppUnit::PER_PX as f64).round();

        if initial < i32::MIN as f64 || initial > i32::MAX as f64 {
            return None;
        }

        let raw = initial as i32;
        Some(Self(raw))
    }

    #[inline]
    pub const fn scale(self, factor: i32) -> Self {
        Self(self.0.saturating_mul(factor))
    }

    pub fn to_px(&self) -> f64 {
        self.0 as f64 / AppUnit::PER_PX as f64
    }

    pub fn raw(&self) -> i32 {
        self.0
    }
}

impl core::ops::Mul<i32> for AppUnit {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: i32) -> Self::Output {
        self.scale(rhs)
    }
}

impl core::ops::MulAssign<i32> for AppUnit {
    #[inline]
    fn mul_assign(&mut self, rhs: i32) {
        *self = self.scale(rhs);
    }
}

impl core::ops::Mul<AppUnit> for i32 {
    type Output = AppUnit;

    #[inline]
    fn mul(self, rhs: AppUnit) -> Self::Output {
        rhs.scale(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_px() {
        let app_unit = AppUnit::from_px(0.0).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), 0, "AppUnit from 0.0px should be 0");

        let app_unit = AppUnit::from_px(1.0).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), 60, "AppUnit from 1.0px should be 60");

        let app_unit = AppUnit::from_px(16.0).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), 960, "AppUnit from 16.0px should be 960");

        let app_unit = AppUnit::from_px(12.5).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), 750, "AppUnit from 12.5px should be 750");

        let app_unit = AppUnit::from_px(-2.5).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), -150, "AppUnit from -2.5px should be -150");

        let app_unit = AppUnit::from_px(0.1).expect("Failed to create AppUnit from px");
        assert_eq!(app_unit.raw(), 6, "AppUnit from 0.1px should be 6");

        let app_unit = AppUnit::from_px(35791395.0);
        assert!(
            app_unit.is_none(),
            "AppUnit from 35791395.0px (out of range) should be rejected"
        );
    }

    #[test]
    fn test_to_px() {
        let cases = [
            (0, 0.0),
            (60, 1.0),
            (960, 16.0),
            (750, 12.5),
            (6, 0.1),
            (30, 0.5),
            (1, 1.0 / 60.0),
            (-60, -1.0),
            (-150, -2.5),
            (-1, -1.0 / 60.0),
            (i32::MIN, i32::MIN as f64 / 60.0),
            (i32::MAX, i32::MAX as f64 / 60.0),
        ];

        for (raw, expected) in cases {
            assert_eq!(
                AppUnit(raw).to_px(),
                expected,
                "{raw} AppUnits should convert to {expected}px"
            );
        }
    }

    #[test]
    fn test_app_unit_round_trip() {
        let cases = [
            i32::MIN,
            -100_000,
            -960,
            -150,
            -1,
            0,
            1,
            150,
            960,
            100_000,
            i32::MAX,
        ];

        for raw in cases {
            let original = AppUnit(raw);
            let restored = AppUnit::from_px(original.to_px());

            assert_eq!(
                restored,
                Some(original),
                "Round trip should preserve {raw} AppUnits"
            );
        }
    }

    #[test]
    fn test_rounding() {
        let cases = [
            (0.01, 1),
            (0.001, 0),
            (0.333, 20),
            (-0.01, -1),
            (-0.001, 0),
            (-0.333, -20),
            (0.125, 8),
            (-0.125, -8),
            (1024.32, 61_459),
            (-1024.32, -61_459),
        ];

        for (px, expected) in cases {
            assert_eq!(
                AppUnit::from_px(px),
                Some(AppUnit(expected)),
                "{px}px should round to {expected} AppUnits"
            );
        }
    }

    #[test]
    fn test_invalid_values() {
        let app_unit = AppUnit::from_px(f64::NAN);
        assert!(app_unit.is_none(), "AppUnit from NaN should be rejected");

        let app_unit = AppUnit::from_px(f64::INFINITY);
        assert!(
            app_unit.is_none(),
            "AppUnit from infinity should be rejected"
        );

        let app_unit = AppUnit::from_px(f64::NEG_INFINITY);
        assert!(
            app_unit.is_none(),
            "AppUnit from negative infinity should be rejected"
        );
    }

    #[test]
    fn test_range_boundaries() {
        let scale = AppUnit::PER_PX as f64;

        let min_px = i32::MIN as f64 / scale;
        let max_px = i32::MAX as f64 / scale;

        // Exact representable boundaries.
        assert_eq!(AppUnit::from_px(min_px), Some(AppUnit(i32::MIN)));

        assert_eq!(AppUnit::from_px(max_px), Some(AppUnit(i32::MAX)));

        // One AppUnit beyond each boundary.
        assert!(AppUnit::from_px((i32::MAX as f64 + 1.0) / scale).is_none());

        assert!(AppUnit::from_px((i32::MIN as f64 - 1.0) / scale).is_none());

        // Finite inputs whose scaled values overflow.
        assert!(AppUnit::from_px(f64::MAX).is_none());
        assert!(AppUnit::from_px(f64::MIN).is_none());
    }

    #[test]
    fn test_rounding_at_range_boundaries() {
        let scale = AppUnit::PER_PX as f64;
        let max = i32::MAX as f64;
        let min = i32::MIN as f64;

        // Rounds back into the representable range.
        assert_eq!(
            AppUnit::from_px((max + 0.25) / scale),
            Some(AppUnit(i32::MAX))
        );

        assert_eq!(
            AppUnit::from_px((min - 0.25) / scale),
            Some(AppUnit(i32::MIN))
        );

        // Rounds outside the representable range.
        assert!(AppUnit::from_px((max + 0.5) / scale).is_none());

        assert!(AppUnit::from_px((min - 0.5) / scale).is_none());
    }

    #[test]
    fn test_minimum_app_unit() {
        let px = i32::MIN as f64 / 60.0;

        let unit = AppUnit::from_px(px).unwrap();

        assert_eq!(unit.raw(), i32::MIN);
    }

    #[test]
    fn test_constants() {
        assert_eq!(AppUnit::PER_PX, 60);
        assert_eq!(AppUnit::ZERO.raw(), 0);
        assert_eq!(AppUnit::ZERO.to_px(), 0.0);

        assert_eq!(AppUnit::from_px(1.0), Some(AppUnit(AppUnit::PER_PX)));
    }

    #[test]
    fn test_default_is_zero() {
        assert_eq!(AppUnit::default(), AppUnit::ZERO);
    }

    #[test]
    fn test_base_constants() {
        assert_eq!(AppUnit::ONE.raw(), 60);
        assert_eq!(AppUnit::ONE.to_px(), 1.0);

        assert_eq!(AppUnit::HALF.raw(), 30);
        assert_eq!(AppUnit::HALF.to_px(), 0.5);

        assert_eq!(AppUnit::THIRD.raw(), 20);
        assert_eq!(AppUnit::THIRD.to_px(), 1.0 / 3.0);
    }

    #[test]
    fn test_scale() {
        assert_eq!(AppUnit::ONE.scale(0), AppUnit::ZERO);
        assert_eq!(AppUnit::ONE.scale(1), AppUnit::ONE);
        assert_eq!(AppUnit::ONE.scale(16), AppUnit(960));
        assert_eq!(AppUnit::HALF.scale(3), AppUnit(90));
        assert_eq!(AppUnit::THIRD.scale(3), AppUnit::ONE);
        assert_eq!(AppUnit::ONE.scale(-4), AppUnit(-240));
    }

    #[test]
    fn test_scale_saturation() {
        assert_eq!(AppUnit::ONE.scale(i32::MAX), AppUnit(i32::MAX));
        assert_eq!(AppUnit::ONE.scale(i32::MIN), AppUnit(i32::MIN));
        assert_eq!(AppUnit(i32::MAX).scale(2), AppUnit(i32::MAX));
        assert_eq!(AppUnit(i32::MIN).scale(2), AppUnit(i32::MIN));
        assert_eq!(AppUnit(i32::MIN).scale(-1), AppUnit(i32::MAX));
    }

    #[test]
    fn test_mul_operators() {
        assert_eq!(AppUnit::ONE * 10, AppUnit(600));
        assert_eq!(10 * AppUnit::ONE, AppUnit(600));
        assert_eq!(AppUnit::HALF * -3, AppUnit(-90));
        assert_eq!(-3 * AppUnit::HALF, AppUnit(-90));
        assert_eq!(AppUnit::ONE * i32::MAX, AppUnit(i32::MAX));
        assert_eq!(i32::MIN * AppUnit::ONE, AppUnit(i32::MIN));
    }

    #[test]
    fn test_mul_assign() {
        let mut unit = AppUnit::ONE;
        unit *= 16;
        assert_eq!(unit, AppUnit(960));

        unit *= -2;
        assert_eq!(unit, AppUnit(-1920));

        unit *= i32::MAX;
        assert_eq!(unit, AppUnit(i32::MIN));
    }
}
