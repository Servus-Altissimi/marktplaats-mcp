use chrono::{Days, NaiveDate};

const MONTHS: [&str; 12] = ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"];

/// Reads the search API's Dutch display date relative to `today`: `Vandaag`,
/// `Gisteren`, `Eergisteren` or `8 okt 26`. `None` for any other form.
pub fn parse(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    match text {
        "Vandaag" => Some(today),
        "Gisteren" => today.checked_sub_days(Days::new(1)),
        "Eergisteren" => today.checked_sub_days(Days::new(2)),
        _ => {
            let mut parts = text.split(' ');
            let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
            if parts.next().is_some() || year.len() != 2 {
                return None;
            }
            let month = MONTHS.iter().position(|m| *m == month)? as u32 + 1;
            NaiveDate::from_ymd_opt(2000 + year.parse::<i32>().ok()?, month, day.parse().ok()?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn relative_words() {
        let today = day(2026, 3, 1);
        assert_eq!(parse("Vandaag", today), Some(today));
        assert_eq!(parse("Gisteren", today), Some(day(2026, 2, 28)));
        assert_eq!(parse("Eergisteren", today), Some(day(2026, 2, 27)));
    }

    #[test]
    fn short_dates() {
        let today = day(2026, 10, 11);
        assert_eq!(parse("8 okt 26", today), Some(day(2026, 10, 8)));
        assert_eq!(parse("28 jan 22", today), Some(day(2022, 1, 28)));
        assert_eq!(parse("25 mei 26", today), Some(day(2026, 5, 25)));
    }

    #[test]
    fn rejects_other() {
        let today = day(2026, 10, 11);
        for text in ["", "Morgen", "8 oct 26", "8 okt 2026", "32 okt 26", "2026-10-08T10:00:00"] {
            assert_eq!(parse(text, today), None, "{text}");
        }
    }
}
