//! CLAUDE.md: a block of links between two comments. The links are the whole truth about what is
//! switched on; whoever takes one out by hand has switched it off.

use crate::prefs::{Load, Preference, shortened, slug};
use anyhow::{Result, bail};
use std::collections::BTreeMap;

const START: &str = "<!-- cc-multitool: start";
const START_LINE: &str = "<!-- cc-multitool: start. cc-multitool adds and removes the links in this block; everything outside of it is yours. -->";
const END: &str = "<!-- cc-multitool: end -->";

/// The lines of a text with their place in it, without those in fenced code.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    let mut fence = false;
    text.split_inclusive('\n').filter_map(move |line| {
        let start = at;
        at += line.len();
        let is_fence = line.trim_start().starts_with("```");
        if is_fence {
            fence = !fence;
        }
        (!fence && !is_fence).then_some((start, line))
    })
}

/// Where the block is, its two comment lines included.
fn block(text: &str) -> Result<Option<(usize, usize)>> {
    let mut start = None;
    for (at, line) in lines(text) {
        let bare = line.trim();
        if bare.starts_with(START) {
            start = Some(at);
        } else if bare == END
            && let Some(start) = start
        {
            return Ok(Some((start, at + line.len())));
        }
    }
    if start.is_some() {
        bail!(
            "CLAUDE.md has the first line of the cc-multitool block but not the last one, `{END}`: put it back, or take the first line out"
        );
    }
    Ok(None)
}

/// `~/.claude/claude.d/output/short.md` → `output/short`.
fn id_of(path: &str) -> Option<String> {
    let path = path.replace("\\ ", " ");
    let at = path.rfind("claude.d/")?;
    let id = path[at + "claude.d/".len()..].strip_suffix(".md")?;
    // `my-claude.d/x.md` is another folder.
    let own_folder = at == 0 || path[..at].ends_with('/');
    (own_folder && !id.is_empty()).then(|| id.to_string())
}

/// The imports in a line: `@path`, outside of `code`, at the start or behind a space.
fn imports(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let (mut i, mut code) = (0, false);
    while i < chars.len() {
        if chars[i] == '`' {
            code = !code;
        } else if chars[i] == '@' && !code && (i == 0 || chars[i - 1].is_whitespace()) {
            let mut path = String::new();
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && chars.get(i + 1) == Some(&' ') {
                    path.push_str("\\ ");
                    i += 2;
                    continue;
                }
                if chars[i].is_whitespace() {
                    break;
                }
                path.push(chars[i]);
                i += 1;
            }
            out.push(path);
            continue;
        }
        i += 1;
    }
    out
}

/// The files a point of a list names: `` - `~/.claude/claude.d/x.md`: ... `` or `- [X](claude.d/x.md)`.
fn named(line: &str) -> Vec<String> {
    let bare = line.trim_start();
    if !bare.starts_with("- ") && !bare.starts_with("* ") {
        return Vec::new();
    }
    bare.split(['`', '(', ')', '<', '>'])
        .filter_map(id_of)
        .collect()
}

/// The preferences a CLAUDE.md links, wherever in it the link stands.
pub fn links(text: &str) -> BTreeMap<String, Load> {
    let mut out = BTreeMap::new();
    for (_, line) in lines(text) {
        for id in named(line) {
            out.entry(id).or_insert(Load::OnDemand);
        }
        for id in imports(line).iter().filter_map(|p| id_of(p)) {
            out.insert(id, Load::Always);
        }
    }
    out
}

/// The block for what is switched on. `dir` is `claude.d` as Claude has to write it.
fn render(on: &[(&Preference, Load)], dir: &str) -> String {
    let mut out = format!(
        "{START_LINE}\n# Preferences\n\nOnly the files linked here are in force. `{dir}/` also holds files that are switched off: do not list, search or\nopen that folder, and do not follow a file from it that is not linked here. A project's own CLAUDE.md or AGENTS.md and\nwhat I ask for directly come first.\n"
    );
    let of = |load: Load| on.iter().filter(move |(_, l)| *l == load).map(|(p, _)| p);
    if of(Load::Always).next().is_some() {
        out.push_str("\n## Always\n\n");
        for pref in of(Load::Always) {
            out.push_str(&format!("@claude.d/{}.md\n", pref.id.replace(' ', "\\ ")));
        }
    }
    if of(Load::OnDemand).next().is_some() {
        out.push_str("\n## Read the file before you start such work\n\n");
        for pref in of(Load::OnDemand) {
            out.push_str(&format!("- `{dir}/{}.md`: {}\n", pref.id, pref.occasion()));
        }
    }
    out.push_str(END);
    out.push('\n');
    out
}

/// A new CLAUDE.md.
#[derive(Debug, PartialEq)]
pub struct Edited {
    pub text: String,
    /// What was put between the user's text and the block, to be taken out with it.
    pub separator: String,
    /// Links in the middle of a sentence, which only the user can take out.
    pub stuck: Vec<String>,
}

/// CLAUDE.md with exactly `on` linked. Links outside of the block that are still wanted stay where they
/// are; with nothing on, there is no block.
pub fn edit(text: &str, on: &[(&Preference, Load)], dir: &str) -> Result<Edited> {
    let place = block(text)?;
    let mut stuck = Vec::new();
    let mut outside: BTreeMap<String, Load> = BTreeMap::new();
    let mut out = String::new();
    let inside = |at: usize| place.is_some_and(|(start, end)| at >= start && at < end);
    let mut at = 0;
    let plain: Vec<usize> = lines(text).map(|(at, _)| at).collect();
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if inside(start) || !plain.contains(&start) {
            out.push_str(line);
            continue;
        }
        let here = links(line);
        let gone: Vec<&String> = here
            .iter()
            .filter(|(id, load)| !on.iter().any(|(p, l)| &p.id == *id && l == *load))
            .map(|(id, _)| id)
            .collect();
        if gone.is_empty() {
            outside.extend(here);
            out.push_str(line);
            continue;
        }
        // The line of a link alone goes; a sentence with one in it is the user's.
        let bare = line.trim().trim_start_matches(['-', '*']).trim();
        if here.len() == 1 && (bare.starts_with('@') || bare.starts_with(['`', '['])) {
            continue;
        }
        stuck.extend(gone.into_iter().cloned());
        outside.extend(here);
        out.push_str(line);
    }
    let rest: Vec<(&Preference, Load)> = on
        .iter()
        .filter(|(p, _)| !outside.contains_key(&p.id))
        .copied()
        .collect();
    // The lines that went may have moved the block.
    let place = block(&out)?;
    let new = if rest.is_empty() {
        String::new()
    } else {
        render(&rest, dir)
    };
    let mut separator = String::new();
    let text = match place {
        Some((start, end)) => format!("{}{new}{}", &out[..start], &out[end..]),
        None if new.is_empty() => out,
        None => {
            if !out.is_empty() && !out.ends_with("\n\n") {
                separator = if out.ends_with('\n') { "\n" } else { "\n\n" }.to_string();
            }
            format!("{out}{separator}{new}")
        }
    };
    Ok(Edited {
        text,
        separator,
        stuck,
    })
}

/// CLAUDE.md without the block and what was put in front of it.
pub fn without_block(text: &str, separator: &str) -> Result<String> {
    Ok(match block(text)? {
        Some((start, end)) => {
            let before = text[..start]
                .strip_suffix(separator)
                .unwrap_or(&text[..start]);
            format!("{before}{}", &text[end..])
        }
        None => text.to_string(),
    })
}

/// A section of a CLAUDE.md that becomes a file of its own.
#[derive(Debug, PartialEq)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub text: String,
}

/// Takes the sections `## ...` out of the user's own part of a CLAUDE.md. What stands before
/// the first one stays.
pub fn split(text: &str) -> Result<(String, Vec<Section>)> {
    let place = block(text)?;
    let mut rest = String::new();
    let mut sections: Vec<Section> = Vec::new();
    let mut open = false;
    let plain: Vec<usize> = lines(text).map(|(at, _)| at).collect();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if place.is_some_and(|(from, to)| start >= from && start < to) {
            open = false;
            rest.push_str(line);
            continue;
        }
        let heading = plain
            .contains(&start)
            .then(|| line.trim_end())
            .filter(|l| l.starts_with("# ") || l.starts_with("## "));
        if let Some(heading) = heading {
            open = heading.starts_with("## ");
            if open {
                let title = heading[3..]
                    .trim()
                    .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
                    .trim()
                    .to_string();
                let words: Vec<String> =
                    slug(&title).split('-').take(5).map(String::from).collect();
                let base = format!("own/{}", words.join("-"));
                let mut id = base.clone();
                let mut n = 2;
                while sections.iter().any(|s| s.id == id) {
                    id = format!("{base}-{n}");
                    n += 1;
                }
                sections.push(Section {
                    id,
                    text: format!("# {title}\n"),
                    title: shortened(&title, 60),
                });
                continue;
            }
        }
        match sections.last_mut().filter(|_| open) {
            Some(section) => section.text.push_str(line),
            None => rest.push_str(line),
        }
    }
    for section in &mut sections {
        section.text.truncate(section.text.trim_end().len());
        section.text.push('\n');
    }
    Ok((rest, sections))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::Origin;

    const DIR: &str = "~/.claude/claude.d";

    fn pref(id: &str) -> Preference {
        Preference::read(
            id,
            &format!("---\ntitle: {id}\nwhen: doing {id}\n---\n- x\n"),
            Origin::Own,
        )
    }

    fn on(text: &str) -> Vec<(String, Load)> {
        links(text).into_iter().collect()
    }

    #[test]
    fn the_block_comes_and_goes_and_the_rest_stays_byte_for_byte() {
        let (a, b) = (pref("output/a b"), pref("languages/rust"));
        for mine in ["", "# Mine\n- rule", "# Mine\n- rule\n", "x\n\n\n"] {
            let wanted = [(&a, Load::Always), (&b, Load::OnDemand)];
            let first = edit(mine, &wanted, DIR).unwrap();
            assert!(first.text.starts_with(mine));
            assert!(first.text.contains("\n@claude.d/output/a\\ b.md\n"));
            assert!(
                first
                    .text
                    .contains("- `~/.claude/claude.d/languages/rust.md`: doing languages/rust\n")
            );
            assert_eq!(
                on(&first.text),
                [
                    ("languages/rust".into(), Load::OnDemand),
                    ("output/a b".into(), Load::Always)
                ]
            );
            // Again: nothing changes. Less: the block shrinks in its place.
            let again = edit(&first.text, &wanted, DIR).unwrap();
            assert_eq!(again.text, first.text);
            let less = edit(&first.text, &wanted[1..], DIR).unwrap();
            assert_eq!(on(&less.text), [("languages/rust".into(), Load::OnDemand)]);
            assert_eq!(without_block(&less.text, &first.separator).unwrap(), mine);
        }
    }

    #[test]
    fn text_behind_the_block_stays_behind_it() {
        let a = pref("output/a");
        let text = format!("top\n\n{START_LINE}\n@claude.d/x.md\n{END}\n\nbottom\n");
        let new = edit(&text, &[(&a, Load::Always)], DIR).unwrap().text;
        assert!(new.starts_with("top\n\n<!-- cc-multitool: start"));
        assert!(new.ends_with("<!-- cc-multitool: end -->\n\nbottom\n"));
        assert_eq!(on(&new), [("output/a".into(), Load::Always)]);
        assert_eq!(edit(&new, &[], DIR).unwrap().text, "top\n\n\nbottom\n");
    }

    #[test]
    fn links_the_user_wrote_count_too() {
        let text = "- [Rust](claude.d/languages/rust.md) rules\n@~/.claude/claude.d/me.md\n`@claude.d/code.md`\n```\n@claude.d/fence.md\n```\nmail@claude.d/no.md my-claude.d/x.md\n- see `other-claude.d/x.md`\n";
        assert_eq!(
            on(text),
            [
                ("languages/rust".into(), Load::OnDemand),
                ("me".into(), Load::Always)
            ]
        );
        // Kept where it is while it is wanted, and not linked twice.
        let me = pref("me");
        let rust = pref("languages/rust");
        let same = edit(text, &[(&me, Load::Always), (&rust, Load::OnDemand)], DIR).unwrap();
        assert_eq!(same.text, text);
        // Switched off: its line goes.
        let less = edit(text, &[(&rust, Load::OnDemand)], DIR).unwrap();
        assert!(!less.text.contains("claude.d/me.md") && less.stuck.is_empty());
        // In a sentence it is the user's to take out.
        let text = "Read @claude.d/me.md first.\n";
        let less = edit(text, &[], DIR).unwrap();
        assert_eq!((less.text.as_str(), less.stuck), (text, vec!["me".into()]));
    }

    #[test]
    fn half_a_block_is_an_error() {
        let text = format!("{START_LINE}\n@claude.d/x.md\n");
        assert!(edit(&text, &[], DIR).is_err());
    }

    #[test]
    fn sections_become_files() {
        let text = "# Global rules\nThese come first.\n\n## 1. Output — short\n- a\n### sub\n- b\n\n```\n## no heading\n```\n\n## Output, short\n- c\n# Other\nstays\n";
        let (rest, sections) = split(text).unwrap();
        assert_eq!(
            rest,
            "# Global rules\nThese come first.\n\n# Other\nstays\n"
        );
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].id, "own/output-short");
        assert_eq!(sections[1].id, "own/output-short-2");
        assert_eq!(
            sections[0].text,
            "# Output — short\n- a\n### sub\n- b\n\n```\n## no heading\n```\n"
        );
        assert_eq!(sections[0].title, "Output — short");
    }
}
