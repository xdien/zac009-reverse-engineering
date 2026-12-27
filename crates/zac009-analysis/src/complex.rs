//! Minimal deterministic complex-number type used by the offline analysis
//! crate (no external dependencies).

use std::ops::{Add, Mul, Neg, Sub};

/// Complex number with `f64` real and imaginary parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

impl Complex {
    /// Construct a complex number from real and imaginary parts.
    #[must_use]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// Zero (`0 + 0i`).
    #[must_use]
    pub const fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    /// One (`1 + 0i`).
    #[must_use]
    pub const fn one() -> Self {
        Self { re: 1.0, im: 0.0 }
    }

    /// Construct from radius and phase in radians.
    #[must_use]
    pub fn from_polar(radius: f64, phase_rad: f64) -> Self {
        Self {
            re: radius * phase_rad.cos(),
            im: radius * phase_rad.sin(),
        }
    }

    /// True when both components are finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    /// Complex conjugate.
    #[must_use]
    pub const fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    /// Squared magnitude (`re^2 + im^2`).
    #[must_use]
    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Magnitude (`hypot(re, im)`), overflow-safe via `hypot`.
    #[must_use]
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// Principal phase in radians, in `(-pi, pi]` (`atan2(im, re)`).
    #[must_use]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    /// Scale by a real factor.
    #[must_use]
    pub fn scale(self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    /// Checked complex division. Returns `None` when the denominator is zero,
    /// non-finite, or the result is not finite.
    #[must_use]
    pub fn checked_div(self, rhs: Self) -> Option<Self> {
        let denom = rhs.norm_sqr();
        if denom == 0.0 || !denom.is_finite() {
            return None;
        }
        let re = (self.re * rhs.re + self.im * rhs.im) / denom;
        let im = (self.im * rhs.re - self.re * rhs.im) / denom;
        let out = Self { re, im };
        out.is_finite().then_some(out)
    }

    /// Magnitude in dB (`20 * log10(|z|)`); zero magnitude maps to `-inf`.
    #[must_use]
    pub fn magnitude_db(self) -> f64 {
        let magnitude = self.abs();
        if magnitude <= 0.0 {
            f64::NEG_INFINITY
        } else {
            20.0 * magnitude.log10()
        }
    }

    /// `(magnitude, phase_rad)` pair.
    #[must_use]
    pub fn to_polar(self) -> (f64, f64) {
        (self.abs(), self.arg())
    }
}

impl Add for Complex {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

impl Neg for Complex {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            re: -self.re,
            im: -self.im,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Complex;

    #[test]
    fn arithmetic_and_division_are_consistent() {
        let a = Complex::new(3.0, 4.0);
        let b = Complex::new(1.0, -2.0);
        assert!((a.abs() - 5.0).abs() < 1e-15);
        assert!((a.norm_sqr() - 25.0).abs() < 1e-15);
        let product = a * b;
        let quotient = product.checked_div(b).expect("nonzero denominator");
        assert!((quotient.re - a.re).abs() < 1e-12);
        assert!((quotient.im - a.im).abs() < 1e-12);
        assert!(a.checked_div(Complex::zero()).is_none());
        assert!(a.checked_div(Complex::new(f64::NAN, 0.0)).is_none());
        assert!(Complex::zero().magnitude_db().is_infinite());
        assert!(Complex::zero().magnitude_db().is_sign_negative());
    }

    #[test]
    fn polar_round_trip() {
        let z = Complex::from_polar(2.0, 0.5);
        assert!((z.abs() - 2.0).abs() < 1e-15);
        assert!((z.arg() - 0.5).abs() < 1e-15);
        let (mag, phase) = z.to_polar();
        assert!((mag - 2.0).abs() < 1e-15);
        assert!((phase - 0.5).abs() < 1e-15);
    }
}
