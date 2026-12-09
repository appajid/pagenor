//! Extended grapheme movement; Backspace deliberately retains code-point correction.
use pagenor_doc::story::floor_char_boundary;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// End of the cluster in the whole story, including when Backspace left the caret
/// inside one. GraphemeCursor reads around the caret rather than scanning its prefix.
pub fn next_char(s: &str, i: usize) -> usize {
    let i = floor_char_boundary(s, i.min(s.len()));
    // Structural markers stay independently editable, even before combining marks.
    if let Some(c) = s[i..].chars().next().filter(|&c| is_story_marker(c)) {
        return i + c.len_utf8();
    }
    GraphemeCursor::new(i, s.len(), true).next_boundary(s, 0).ok().flatten().unwrap_or(s.len())
}

fn cluster_start(s: &str, i: usize) -> usize {
    let mut cursor = GraphemeCursor::new(i, s.len(), true);
    if cursor.is_boundary(s, 0).unwrap_or(true) { i } else { cursor.prev_boundary(s, 0).ok().flatten().unwrap_or(0) }
}

/// Start of the preceding cluster, using whole-text regional-indicator context.
pub fn prev_char(s: &str, i: usize) -> usize {
    let i = floor_char_boundary(s, i.min(s.len()));
    GraphemeCursor::new(i, s.len(), true).prev_boundary(s, 0).ok().flatten().unwrap_or(0)
}

pub(super) fn prev_code_point(s: &str, i: usize) -> usize {
    let i = floor_char_boundary(s, i.min(s.len()));
    s[..i].chars().next_back().map(|c| i - c.len_utf8()).unwrap_or(0)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '’')
}
fn is_story_marker(c: char) -> bool {
    ('\u{E000}'..='\u{E1FF}').contains(&c)
}
fn is_prepend(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{605}' | '\u{6DD}' | '\u{70F}' | '\u{890}' | '\u{891}' | '\u{8E2}')
}
fn is_word_cluster(g: &str) -> bool {
    g.chars().find(|&c| !is_prepend(c)).is_some_and(is_word)
}

pub fn next_word(s: &str, i: usize) -> usize {
    let i = floor_char_boundary(s, i.min(s.len()));
    let mut at = cluster_start(s, i);
    let mut cursor = GraphemeCursor::new(at, s.len(), true);
    let mut seen = false;
    while let Ok(Some(end)) = cursor.next_boundary(s, 0) {
        if is_word_cluster(&s[at..end]) {
            seen = true;
        } else if seen {
            return at.max(i);
        }
        at = end;
    }
    s.len()
}

pub fn prev_word(s: &str, i: usize) -> usize {
    let i = floor_char_boundary(s, i.min(s.len()));
    let mut seen = false;
    for (at, g) in s[..i].grapheme_indices(true).rev() {
        if is_word_cluster(g) {
            seen = true;
        } else if seen {
            return at + g.len();
        }
    }
    0
}

/// Word or space run under a double click; punctuation/emoji selects its cluster.
/// At a paragraph boundary, select what ends that paragraph, as before.
pub(super) fn word_or_spaces_at(s: &str, i: usize) -> (usize, usize) {
    let i = floor_char_boundary(s, i.min(s.len()));
    let at = |i: usize| s.get(i..).and_then(|r| r.chars().next()).filter(|c| *c != '\n');
    let i = if at(i).is_none() && i > 0 { prev_char(s, i) } else { cluster_start(s, i) };
    let Some(c) = at(i) else { return (i, i) };
    let end = next_char(s, i);
    let space = |c: char| c.is_whitespace() && c != '\n';
    if is_word_cluster(&s[i..end]) {
        (prev_word(s, end), next_word(s, i))
    } else if space(c) {
        let a = s[..i].char_indices().rev().take_while(|(_, c)| space(*c)).last().map_or(i, |(k, _)| k);
        let e = s[i..].char_indices().find(|(_, c)| !space(*c)).map_or(s.len(), |(k, _)| i + k);
        (a, e)
    } else {
        (i, end)
    }
}
#[cfg(test)]
mod thai_caret_tests {
    use serde_json::json;

    use super::{next_char, next_word};
    use crate::Session;

    #[test]
    fn next_char_ends_the_cluster_of_the_whole_text() {
        // Backspace removed the second flag letter, leaving a caret between `A` and `C`, which now
        // pair up: Delete takes the `C` alone, the rest of that pair, not the `C` and the `D` after it.
        let text = "\u{1F1E6}\u{1F1E8}\u{1F1E9}";
        let i = "\u{1F1E6}".len();
        assert_eq!(next_char(text, i), "\u{1F1E6}\u{1F1E8}".len());
        assert_eq!(next_char(text, 0), "\u{1F1E6}\u{1F1E8}".len());
        assert_eq!(next_char("กี่ป", 0), "กี่".len());
        assert_eq!(next_char("กี่", "กี่".len()), "กี่".len());
    }

    #[test]
    fn a_long_story_is_not_segmented_from_its_start() {
        // 200 000 Thai clusters before the caret: the helpers read only around it.
        let head = "กี่".repeat(200_000);
        let text = format!("{head}กี่ปี น้ำ");
        let at = head.len();
        for _ in 0..20 {
            assert_eq!(next_char(&text, at), at + "กี่".len());
            assert_eq!(next_word(&text, at + "ก".len()), at + "กี่ปี".len());
        }
        // A caret inside a flag run: the pair is found without reading the text before it.
        let flags = format!("{head}\u{1F1E6}\u{1F1E8}\u{1F1E9}");
        let i = head.len() + "\u{1F1E6}".len();
        assert_eq!(next_char(&flags, i), head.len() + "\u{1F1E6}\u{1F1E8}".len());
    }

    #[test]
    fn a_story_marker_is_one_character_even_before_a_mark() {
        // A page break followed by a Thai vowel mark would otherwise form one cluster: Delete
        // takes the marker alone, and the mark does not make a word of it.
        let marker = pagenor_doc::PAGE_BREAK;
        let text = format!("ก{marker}\u{E33}ข");
        let at = "ก".len();
        assert_eq!(next_char(&text, at), at + marker.len_utf8());
        assert_eq!(next_word(&text, 0), "ก".len());
    }

    #[test]
    fn punctuation_with_a_mark_does_not_join_the_words_around_it() {
        let text = "foo,\u{E33}bar";
        assert_eq!(next_word(text, 0), "foo".len());
        assert_eq!(next_word(text, "foo".len()), text.len());
        // A leading prepend character (U+0600) still belongs to the word it starts.
        assert_eq!(next_word("\u{600}1 x", 0), "\u{600}1".len());
    }

    #[test]
    fn next_word_from_inside_a_cluster_ends_the_current_word() {
        // Backspace left the caret between the base letter and its vowel/tone marks: the word
        // that letter belongs to ends at its own end, not at the end of the next word.
        let text = "กี่ปี น้ำ";
        let base = "ก".len();
        assert_eq!(next_word(text, base), "กี่ปี".len());
        assert_eq!(next_word(text, "กี".len()), "กี่ปี".len());
        assert_eq!(next_word("กี่ น้ำ", base), "กี่".len());
        assert_eq!(next_word(text, "กี่ปี น".len()), text.len());
        assert_eq!(next_word(text, text.len()), text.len());
    }

    /// The caret steps over a Thai letter with its vowel and tone mark as one character, by
    /// character and by word, and Delete removes all of it; Backspace removes only the last mark,
    /// so a mistyped vowel or tone mark can be fixed without retyping its letter.
    #[test]
    fn thai_letters_with_their_marks_move_and_delete_as_one() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 500, 200], "content": "text", "text": "กี่ปี น้ำ"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        let at = |s: &mut Session, pos: usize| {
            s.execute("text.select", &json!({"story": sid, "anchor": pos})).unwrap();
        };
        let mv = |s: &mut Session, dir: &str, word: bool| {
            s.execute("text.move", &json!({"dir": dir, "word": word})).unwrap()["pos"].as_u64().unwrap() as usize
        };
        let text = |s: &Session| s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().text.clone();
        at(&mut s, 0);
        assert_eq!(mv(&mut s, "right", false), "กี่".len());
        assert_eq!(mv(&mut s, "right", false), "กี่ปี".len());
        assert_eq!(mv(&mut s, "left", false), "กี่".len());
        at(&mut s, 0);
        assert_eq!(mv(&mut s, "right", true), "กี่ปี".len(), "the tone mark doesn't end the word");
        at(&mut s, "กี่ปี น้ำ".len());
        assert_eq!(mv(&mut s, "left", true), "กี่ปี ".len());
        at(&mut s, 0);
        s.execute("text.delete", &json!({"forward": true})).unwrap();
        assert_eq!(text(&s), "ปี น้ำ");
        at(&mut s, "ปี น้ำ".len());
        s.execute("text.delete", &json!({})).unwrap();
        assert_eq!(text(&s), "ปี น้");
    }
}

#[cfg(test)]
mod pagenor_cluster_tests {
    use super::*;
    use crate::Session;
    use serde_json::json;

    #[test]
    fn complete_telugu_accents_and_emoji_move_both_ways() {
        for cluster in ["కీ", "e\u{301}", "👩🏽‍💻", "🇮🇳", "\r\n"] {
            let text = format!("a{cluster}b");
            assert_eq!(next_char(&text, 1), 1 + cluster.len(), "{cluster}");
            assert_eq!(prev_char(&text, 1 + cluster.len()), 1, "{cluster}");
        }
        // The preceding flag boundary comes from the whole text, not a freshly
        // paired suffix or a truncated prefix after a code-point correction.
        assert_eq!(prev_char("🇦🇨🇩", "🇦🇨🇩".len()), "🇦🇨".len());
        assert_eq!(prev_char("🇦🇨🇩", "🇦🇨".len()), 0);
    }

    #[test]
    fn helpers_normalize_nonboundary_and_out_of_range_byte_offsets() {
        let text = "కీ e\u{301} 👩🏽‍💻";
        for at in (0..=text.len()).chain([usize::MAX]) {
            for next in [next_char(text, at), prev_char(text, at), next_word(text, at), prev_word(text, at), prev_code_point(text, at)] {
                assert!(text.is_char_boundary(next));
            }
        }
    }

    #[test]
    fn double_click_words_keep_their_marks_and_emoji() {
        for (text, start, end) in [("x కీ y", 2, 8), ("e\u{301}lan!", 0, 6), ("x 👩🏽‍💻 y", 2, 17)] {
            for (at, _) in text[start..end].char_indices() {
                assert_eq!(word_or_spaces_at(text, start + at), (start, end), "{text} at {at}");
            }
        }
        assert_eq!(word_or_spaces_at("ab  cd", 2), (2, 4));
        assert_eq!(word_or_spaces_at("ab\ncd", 2), (0, 2));
    }

    #[test]
    fn telugu_forward_delete_and_code_point_backspace_are_undoable_without_normalizing_source() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let source = "కీ P \"Í_\u{f08d} J…ìöQ LO_¨\u{f081}O>";
        let r = s.execute("frame.create", &json!({"rect":[72,72,400,200],"content":"text","text":source})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        let select = |s: &mut Session, pos| {
            s.execute("text.select", &json!({"story":sid,"anchor":pos})).unwrap();
        };
        let text = |s: &Session| s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().text.clone();
        select(&mut s, "కీ".len());
        s.execute("text.delete", &json!({})).unwrap();
        assert_eq!(text(&s), source.replacen("కీ", "క", 1));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(text(&s), source);
        select(&mut s, 0);
        s.execute("text.delete", &json!({"forward":true})).unwrap();
        assert_eq!(text(&s), &source["కీ".len()..]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(text(&s), source);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(text(&s), &source["కీ".len()..]);
    }
}
