use time::macros::format_description;
use time::Date;

/// A date-only value must be a real calendar date in canonical `YYYY-MM-DD` form.
/// Missing and blank values clear the stored date.
pub(crate) fn normalize_date_only(value: Option<&str>) -> Result<Option<String>, InvalidDate> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let format = format_description!("[year]-[month]-[day]");
    if trimmed.len() != 10 {
        return Err(InvalidDate);
    }
    let date = Date::parse(trimmed, format).map_err(|_| InvalidDate)?;
    let canonical = date.format(format).map_err(|_| InvalidDate)?;
    if canonical != trimmed {
        return Err(InvalidDate);
    }
    Ok(Some(canonical))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InvalidDate;

#[cfg(test)]
mod tests {
    use super::normalize_date_only;

    #[test]
    fn only_real_canonical_calendar_dates_are_accepted() {
        assert_eq!(
            normalize_date_only(Some(" 2024-02-29 ")).expect("leap day"),
            Some("2024-02-29".to_owned())
        );
        assert_eq!(normalize_date_only(Some("")).expect("blank clears"), None);
        assert_eq!(normalize_date_only(None).expect("missing clears"), None);
        assert_eq!(
            normalize_date_only(Some("   ")).expect("spaces clear"),
            None
        );
        for invalid in [
            "2023-02-29",
            "2023-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-1-1",
            "2026-11-31",
            "not-a-date",
            "2026-11-30T00:00:00Z",
        ] {
            assert!(
                normalize_date_only(Some(invalid)).is_err(),
                "{invalid} was accepted"
            );
        }
    }
}
