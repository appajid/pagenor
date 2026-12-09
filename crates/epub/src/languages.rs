//! Declared text languages for EPUB, without guessing a language from font or script.
use super::*;

pub(super) fn text_tag(language: &str) -> String {
    if language.len() > 256 {
        return "und".into();
    }
    match pagenor_doc::language_tag(language) {
        Some(tag) => tag.to_owned(),
        None => super::language_tag(language).to_owned(),
    }
}
/// Nonempty explicit options retain their existing BCP 47 validation.
pub(super) fn main_language(doc: &Document, opts: &EpubOptions) -> String {
    if !opts.language.is_empty() {
        return super::language_tag(&opts.language).to_owned();
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for block in reading_order(doc) {
        let Block::Story(sid) = block else { continue };
        let Some(st) = doc.story(sid) else { continue };
        let ranges = st.para_ranges();
        for (rr, format) in st.runs() {
            if format.over.conditions.as_deref().is_some_and(|c| doc.conditions_hide(c))
                || format.over.change == Some(pagenor_doc::ChangeMark::Deleted)
            {
                continue;
            }
            let mut pi = ranges.partition_point(|r| r.end <= rr.start);
            while let Some(range) = ranges.get(pi).filter(|r| r.start < rr.end) {
                let a = rr.start.max(range.start);
                let b = rr.end.min(range.end);
                if let Some(text) = st.text.get(a..b).filter(|_| a < b)
                    && let Some(pf) = st.paras.get(pi)
                {
                    let (_, base) = doc.styles.resolve_para(pf);
                    let props = doc.styles.resolve_char(&base, format);
                    let n = text.chars().filter(|c| !c.is_control() && !c.is_whitespace() && !('\u{E000}'..='\u{E1FF}').contains(c)).count();
                    if n > 0 {
                        let count = counts.entry(text_tag(&props.language)).or_default();
                        *count = count.saturating_add(n);
                    }
                }
                pi += 1;
            }
        }
    }
    let fallback = text_tag(&doc.styles.resolve_para_style(story::BASIC_PARAGRAPH).1.language);
    let mut best = None;
    for (language, count) in counts {
        if best.as_ref().is_none_or(|(old, n): &(String, usize)| count > *n || count == *n && language == fallback && old != &fallback) {
            best = Some((language, count));
        }
    }
    best.map(|(language, _)| language).unwrap_or(fallback)
}
pub(super) fn attributes(language: &str, parent: &str) -> String {
    if language.eq_ignore_ascii_case(parent) {
        String::new()
    } else {
        format!(" xml:lang=\"{}\" lang=\"{}\"", xml_attr(language), xml_attr(language))
    }
}
