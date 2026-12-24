//! Dates and times without a calendar library.

/// A moment in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Moment {
    /// Some seconds after 1970 began.
    pub fn of(seconds: u64) -> Self {
        let (days, rest) = (seconds / 86_400, seconds % 86_400);
        // Years are counted from March, so that the day that leap years add comes last.
        let z = days + 719_468;
        let (era, of_era) = (z / 146_097, z % 146_097);
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let m = (5 * of_year + 2) / 153;
        let month = if m < 10 { m + 3 } else { m - 9 };
        Moment {
            year: (year + era * 400 + u64::from(month <= 2)) as u16,
            month: month as u8,
            day: (of_year - (153 * m + 2) / 5 + 1) as u8,
            hour: (rest / 3600) as u8,
            minute: (rest / 60 % 60) as u8,
            second: (rest % 60) as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Moment;

    #[test]
    fn days() {
        let day = |days: u64| {
            let m = Moment::of(days * 86_400 + 86_399);
            assert_eq!((m.hour, m.minute, m.second), (23, 59, 59));
            (m.year, m.month, m.day)
        };
        assert_eq!(day(0), (1970, 1, 1));
        assert_eq!(day(11_016), (2000, 2, 29));
        assert_eq!(day(11_017), (2000, 3, 1));
        assert_eq!(day(20_454), (2026, 1, 1));
        assert_eq!(day(20_818), (2026, 12, 31));
    }
}
