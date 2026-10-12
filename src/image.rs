/// Makes a protocol-relative image URL (`//images...`) absolute and swaps its
/// `$_NN.` size code (or the listing page's `$_#.` placeholder); a URL without
/// a size code keeps its size.
///
/// Known codes: 14 small (~200px), 82 medium, 83 640x480, 84 large (~1024px), 85 xlarge.
pub fn sized(url: &str, size_code: u32) -> String {
    let url = match url.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    };
    if let Some((head, after)) = url.rsplit_once("$_")
        && let Some((num, ext)) = after.split_once('.')
        && (num == "#" || (!num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())))
    {
        return format!("{head}$_{size_code}.{ext}");
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_code() {
        assert_eq!(
            sized("//images.marktplaats.com/api/v1/x/images/ab?rule=ecg_mp_eps$_82.jpg", 84),
            "https://images.marktplaats.com/api/v1/x/images/ab?rule=ecg_mp_eps$_84.jpg"
        );
    }

    #[test]
    fn fills_placeholder() {
        assert_eq!(
            sized("//images.marktplaats.com/x?rule=ecg_mp_eps$_#.jpg", 84),
            "https://images.marktplaats.com/x?rule=ecg_mp_eps$_84.jpg"
        );
    }

    #[test]
    fn keeps_other() {
        assert_eq!(sized("https://x/y.jpg", 84), "https://x/y.jpg");
        assert_eq!(sized("https://x/$_ab.jpg", 84), "https://x/$_ab.jpg");
    }
}
