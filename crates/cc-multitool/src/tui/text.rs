//! Texts for the menu: Markdown made to fit a width.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn dim() -> Style {
    Style::new().add_modifier(Modifier::DIM)
}

pub fn width(text: &str) -> usize {
    text.width()
}

/// The start of a text that fits, with `…` where it was cut.
pub fn cut(text: &str, max: usize) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let wide = c.width().unwrap_or(0);
        if used + wide + 1 > max {
            break;
        }
        used += wide;
        out.push(c);
    }
    if max > 0 {
        out.push('…');
    }
    out
}

/// A word: its parts can look different, as in "`cargo`,".
type Word = Vec<(String, Style)>;

/// The words of a line of Markdown. Code, bold text and links lose their marks.
fn words(text: &str, base: Style, code: Style) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut word: Word = Vec::new();
    let mut part = String::new();
    let (mut in_code, mut bold) = (false, false);
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    macro_rules! end_part {
        () => {
            if !part.is_empty() {
                let mut style = if in_code { code } else { base };
                if bold {
                    style = style.bold();
                }
                word.push((std::mem::take(&mut part), style));
            }
        };
    }
    while at < chars.len() {
        let c = chars[at];
        let rest = &chars[at..];
        if c == '`' {
            end_part!();
            in_code = !in_code;
        } else if !in_code && rest.starts_with(&['*', '*']) {
            end_part!();
            bold = !bold;
            at += 1;
        } else if c.is_whitespace() {
            end_part!();
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        } else if !in_code && c == '[' && link(rest).is_some() {
            let (name, long) = link(rest).unwrap_or_default();
            for inner in name.split_inclusive(' ') {
                part.push_str(inner.trim_end());
                if inner.ends_with(' ') {
                    end_part!();
                    out.push(std::mem::take(&mut word));
                }
            }
            at += long - 1;
        } else {
            part.push(c);
        }
        at += 1;
    }
    end_part!();
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// `[name](address)`: the name, and how long the whole is.
fn link(chars: &[char]) -> Option<(String, usize)> {
    let close = chars.iter().position(|c| *c == ']')?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = chars[close..].iter().position(|c| *c == ')')? + close;
    Some((chars[1..close].iter().collect(), end + 1))
}

/// Puts words into lines. The first line starts with `first`, the others with `rest`.
fn fill(words: Vec<Word>, max: usize, first: &str, rest: &str, out: &mut Vec<Line<'static>>) {
    let mut line = vec![Span::styled(first.to_string(), dim())];
    let mut used = width(first);
    let mut empty = true;
    for word in words {
        let long: usize = word.iter().map(|(t, _)| width(t)).sum();
        if !empty && used + 1 + long > max {
            out.push(Line::from(std::mem::take(&mut line)));
            line.push(Span::raw(rest.to_string()));
            used = width(rest);
            empty = true;
        }
        if !empty {
            // Between two words that look alike the space looks alike too.
            line.push(Span::raw(" "));
            used += 1;
        }
        for (text, style) in word {
            for c in text.chars() {
                let wide = c.width().unwrap_or(0);
                if used + wide > max && used > width(rest) {
                    out.push(Line::from(std::mem::take(&mut line)));
                    line.push(Span::raw(rest.to_string()));
                    used = width(rest);
                }
                // Not to what stands before the text, nor to the space between two words.
                let started = line.len() > 1;
                match line.last_mut() {
                    Some(span) if started && span.style == style && span.content != " " => {
                        span.content.to_mut().push(c)
                    }
                    _ => line.push(Span::styled(c.to_string(), style)),
                }
                used += wide;
            }
        }
        empty = false;
    }
    out.push(Line::from(line));
}

/// A plain text in lines of a width.
pub fn wrapped(text: &str, max: usize, style: Style) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let list = words(line, style, style);
        fill(list, max.max(4), "", "", &mut out);
    }
    out
}

/// How a line of Markdown starts a point of a list: what stands before its text, and how long that is.
fn point(line: &str) -> Option<(String, usize)> {
    let indent = line.len() - line.trim_start().len();
    let text = line.trim_start();
    if text.starts_with("- ") || text.starts_with("* ") {
        return Some((format!("{}- ", " ".repeat(indent)), indent + 2));
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && text[digits..].starts_with(". ") {
        return Some((
            format!("{}{}. ", " ".repeat(indent), &text[..digits]),
            indent + digits + 2,
        ));
    }
    None
}

/// Markdown in lines of a width. The first heading is left out: the title stands above the text.
pub fn markdown(text: &str, max: usize, code: Style) -> Vec<Line<'static>> {
    let max = max.max(8);
    let mut out: Vec<Line<'static>> = Vec::new();
    // The paragraph or point that is being read: its start, its text.
    let mut open: Option<(String, String)> = None;
    let mut fence = false;
    let mut titled = false;
    let close = |open: &mut Option<(String, String)>, out: &mut Vec<Line<'static>>| {
        if let Some((start, text)) = open.take() {
            let rest = " ".repeat(width(&start));
            fill(words(&text, Style::new(), code), max, &start, &rest, out);
        }
    };
    for line in text.lines() {
        let bare = line.trim();
        if bare.starts_with("```") {
            close(&mut open, &mut out);
            fence = !fence;
            continue;
        }
        if fence {
            out.push(Line::styled(cut(&format!("  {line}"), max), code));
            continue;
        }
        if bare.is_empty() {
            close(&mut open, &mut out);
            if out.last().is_some_and(|l| l.width() > 0) {
                out.push(Line::default());
            }
            continue;
        }
        if bare.starts_with('#') {
            close(&mut open, &mut out);
            let heading = bare.trim_start_matches('#').trim();
            if bare.starts_with("# ") && !titled {
                titled = true;
                continue;
            }
            fill(
                words(heading, Style::new().bold(), code),
                max,
                "",
                "",
                &mut out,
            );
            continue;
        }
        if bare.starts_with('|') {
            close(&mut open, &mut out);
            let cells: Vec<&str> = bare.trim_matches('|').split('|').map(str::trim).collect();
            if cells.iter().all(|c| c.chars().all(|c| "-: ".contains(c))) {
                continue;
            }
            let row = cells.join(" · ");
            fill(words(&row, Style::new(), code), max, "", "  ", &mut out);
            continue;
        }
        if let Some((start, from)) = point(line) {
            close(&mut open, &mut out);
            open = Some((start, line[from..].to_string()));
            continue;
        }
        match &mut open {
            Some((_, text)) => {
                text.push(' ');
                text.push_str(bare);
            }
            None => open = Some((String::new(), bare.to_string())),
        }
    }
    close(&mut open, &mut out);
    while out.last().is_some_and(|l| l.width() == 0) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn markdown_is_put_into_lines_anew() {
        let text = "# Title\n\nOne two\nthree four.\n\n- a point that is\n  long\n1. first\n\n## More\n| a | b |\n|---|---|\n| `c` | [d e](http://x) |\n\n```sh\nmake  -j\n```\n";
        assert_eq!(
            plain(&markdown(text, 12, Style::new())),
            [
                "One two",
                "three four.",
                "",
                "- a point",
                "  that is",
                "  long",
                "1. first",
                "",
                "More",
                "a · b",
                "c · d e",
                "",
                "  make  -j"
            ]
        );
    }

    #[test]
    fn words_keep_their_looks() {
        let code = Style::new().italic();
        let line = &markdown("Use `cargo test`, **not** `x`", 80, code)[0];
        let looks: Vec<(&str, bool)> = line
            .spans
            .iter()
            .filter(|s| !s.content.trim().is_empty())
            .map(|s| (s.content.as_ref(), s.style == code))
            .collect();
        assert_eq!(
            looks,
            [
                ("Use", false),
                ("cargo", true),
                ("test", true),
                (",", false),
                ("not", false),
                ("x", true)
            ]
        );
    }

    #[test]
    fn nothing_is_wider_than_it_may_be() {
        let text = "- averyveryverylongwordthatdoesnotfit and 日本語日本語日本語 more\n";
        for max in 8..30 {
            for line in markdown(text, max, Style::new()) {
                assert!(line.width() <= max, "{max}: {line}");
            }
            assert!(width(&cut(text, max)) <= max);
        }
        assert_eq!(cut("abcdef", 4), "abc…");
        assert_eq!(cut("abc", 3), "abc");
    }
}
