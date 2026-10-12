/// Plain text from a fragment of seller-written HTML: `<br>` and block ends
/// become newlines, other tags are dropped, common entities are decoded.
pub fn text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            // A stray '<' with no tag after it is text.
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let tag = rest[open + 1..open + close].trim_start_matches('/').to_ascii_lowercase();
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
        if matches!(name, "br" | "p" | "div" | "li") {
            out.push('\n');
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    let decoded = decode(&out);
    let lines: Vec<&str> = decoded.lines().map(str::trim).collect();
    let mut text = lines.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim().to_string()
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let entity = rest[1..].find(';').filter(|end| *end <= 10).map(|end| &rest[1..=end]);
        let decoded = entity.and_then(|e| match e {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let code = e.strip_prefix('#')?;
                let number = match code.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => code.parse().ok()?,
                };
                char::from_u32(number)
            }
        });
        match (entity, decoded) {
            (Some(e), Some(c)) => {
                out.push(c);
                rest = &rest[e.len() + 2..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tags() {
        assert_eq!(
            text("<strong>GRATIS</strong> bezorgd!<br /><br />Fietsplan <a href=\"/x\">mogelijk</a>.<br/>Klaar"),
            "GRATIS bezorgd!\n\nFietsplan mogelijk.\nKlaar"
        );
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(
            text("caf&eacute; &amp; fiets &lt;3 &#8364;5 &#x20AC;6 &nbsp;x"),
            "caf&eacute; & fiets <3 \u{20ac}5 \u{20ac}6  x"
        );
    }

    #[test]
    fn keeps_stray_brackets() {
        assert_eq!(text("a < b & c"), "a < b & c");
        assert_eq!(text("3 > 2"), "3 > 2");
    }

    #[test]
    fn collapses_blank_lines() {
        assert_eq!(text("<p>a</p><p></p><p></p><p>b</p>"), "a\n\nb");
    }
}
