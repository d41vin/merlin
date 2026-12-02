use crate::error::{AppError, AppErrorCode};

/// Amounts are stored as canonical decimal text and compared with fixed-point
/// integer arithmetic. Floating-point values are never stored or compared.
const SCALE: i128 = 1_000_000;
const MAX_INTEGER_DIGITS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FixedAmount(i128);

impl FixedAmount {
    pub(crate) fn parse(value: &str) -> Result<Self, AppError> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(invalid_amount());
        }
        let (whole, fraction) = match trimmed.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (trimmed, None),
        };
        if whole.is_empty()
            || whole.len() > MAX_INTEGER_DIGITS
            || !whole.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(invalid_amount());
        }
        let fraction = match fraction {
            Some(fraction) => {
                if fraction.is_empty()
                    || fraction.len() > 6
                    || !fraction.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(invalid_amount());
                }
                fraction
            }
            None => "",
        };
        let whole = whole.parse::<i128>().map_err(|_| invalid_amount())?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            let digits = fraction.parse::<i128>().map_err(|_| invalid_amount())?;
            digits * 10_i128.pow((6 - fraction.len()) as u32)
        };
        let scaled = whole
            .checked_mul(SCALE)
            .and_then(|value| value.checked_add(fraction))
            .ok_or_else(invalid_amount)?;
        Ok(Self(scaled))
    }

    pub(crate) fn canonical_text(self) -> String {
        let whole = self.0 / SCALE;
        let fraction = (self.0 % SCALE) as u32;
        if fraction == 0 {
            return whole.to_string();
        }
        let fraction = format!("{fraction:06}");
        let fraction = fraction.trim_end_matches('0');
        format!("{whole}.{fraction}")
    }

    pub(crate) fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
}

pub(crate) fn normalize_amount(
    value: Option<&str>,
    label: &str,
) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    FixedAmount::parse(value)
        .map(|amount| Some(amount.canonical_text()))
        .map_err(|_| invalid_amount_label(label))
}

fn invalid_amount() -> AppError {
    AppError::new(AppErrorCode::InvalidResource, "allowance amount is invalid")
}

fn invalid_amount_label(label: &str) -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        format!("{label} must be a non-negative decimal with at most 6 decimal places"),
    )
}

#[cfg(test)]
mod tests {
    use super::{normalize_amount, FixedAmount};

    #[test]
    fn canonical_decimal_text_rejects_float_forms_and_negative_values() {
        for (input, expected) in [
            ("0", "0"),
            ("000", "0"),
            ("000.5000", "0.5"),
            ("10", "10"),
            ("10.000000", "10"),
            ("10.500000", "10.5"),
            ("10.000001", "10.000001"),
            (" 42.2500 ", "42.25"),
        ] {
            assert_eq!(
                normalize_amount(Some(input), "amount").expect("valid amount"),
                Some(expected.to_owned()),
                "{input}"
            );
        }
        assert_eq!(
            normalize_amount(Some("   "), "amount").expect("blank is unknown"),
            None
        );
        assert_eq!(
            normalize_amount(None, "amount").expect("missing is unknown"),
            None
        );
        for invalid in [
            "-1",
            "+1",
            "1e3",
            ".5",
            "1.",
            "1.2345678",
            "1,5",
            "abc",
            "--1",
            "1.2.3",
        ] {
            assert!(
                normalize_amount(Some(invalid), "amount").is_err(),
                "{invalid} was accepted"
            );
        }
    }

    #[test]
    fn fixed_point_comparison_never_approximates() {
        let small = FixedAmount::parse("9.999999").expect("small");
        let large = FixedAmount::parse("10.50").expect("large");
        assert!(large > small);
        assert_eq!(
            FixedAmount::parse("10.500000").expect("same"),
            FixedAmount::parse("10.5").expect("same")
        );
        assert_eq!(
            FixedAmount::parse("0.000001")
                .expect("tiny")
                .canonical_text(),
            "0.000001"
        );
        assert_eq!(FixedAmount::parse("0").expect("zero").canonical_text(), "0");
    }
}
