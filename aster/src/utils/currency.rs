use num_format::{Locale, ToFormattedString};

pub fn format_inr(amount: f64) -> String {
    let cents = (amount.abs() * 100.0).round() as u64;
    let whole = cents / 100;
    let decimals = cents % 100;
    let sign = if amount < 0.0 && cents > 0 { "-" } else { "" };

    format!(
        "{}₹{}.{:02}",
        sign,
        whole.to_formatted_string(&Locale::en_IN),
        decimals
    )
}

pub fn format_paise(amount_paise: i64) -> String {
    format_inr(amount_paise as f64 / 100.0)
}

#[cfg(test)]
mod tests {
    use super::{format_inr, format_paise};

    #[test]
    fn negative_zero_is_displayed_as_zero() {
        assert_eq!(format_inr(-0.001), format_inr(0.0));
        assert_eq!(format_paise(0), format_inr(0.0));
    }
}
