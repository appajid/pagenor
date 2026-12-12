use super::*;
use hayro_syntax::object::{Dict, Name, Object};
use pagenor_doc::{ListType, NumberStyle, ParaAttrs};

fn structure(bytes: &[u8]) -> (String, Vec<String>) {
    fn numbering(d: &Dict<'_>) -> Option<String> {
        let get = |d: &Dict<'_>| d.get::<Name<'_>>(b"ListNumbering").map(|n| n.as_str().to_owned());
        match d.get::<Object<'_>>(b"A")? {
            Object::Dict(d) => get(&d),
            Object::Array(a) => a.iter::<Dict<'_>>().find_map(|d| get(&d)),
            _ => None,
        }
    }
    fn walk(o: Object<'_>, numbers: &mut Vec<String>) -> String {
        match o {
            Object::Array(a) => a.iter::<Object<'_>>().map(|o| walk(o, numbers)).collect(),
            Object::Dict(d) => {
                let kind = d.get::<Name<'_>>(b"S").map(|n| n.as_str().to_owned());
                if kind.as_deref() == Some("L") {
                    numbers.push(numbering(&d).unwrap_or_default());
                }
                let kids = d.get::<Object<'_>>(b"K").map(|k| walk(k, numbers)).unwrap_or_default();
                kind.map(|k| format!("{k}({kids})")).unwrap_or(kids)
            }
            _ => String::new(),
        }
    }
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).unwrap();
    let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()).unwrap();
    let root = catalog.get::<Dict<'_>>(b"StructTreeRoot").unwrap();
    let mut n = vec![];
    let tree = walk(root.get::<Object<'_>>(b"K").unwrap(), &mut n);
    (tree, n)
}
fn tagged(d: &Document) -> Vec<u8> {
    export_pdf(d, &Cache::new(), &PdfOptions { tagged: true, ..Default::default() }).unwrap()
}

#[test]
fn bullets_and_numbering_are_labels_separate_from_their_bodies() {
    for (bullet, numbering) in [("•", "Disc"), ("◦", "Circle"), ("▪", "Square"), ("–", "None")] {
        let mut d = doc_with_text("Alpha\nBeta");
        let sid = *d.stories.keys().next().unwrap();
        let st = d.story_mut(sid).unwrap();
        st.format_paras(0..st.len(), |p| {
            p.para.list_type = Some(ListType::Bullets);
            p.para.bullet_char = Some(bullet.into());
            p.para.list_separator = Some(" ".into());
        });
        let bytes = tagged(&d);
        let (tree, n) = structure(&bytes);
        assert_eq!(tree, "Document(L(LI(Lbl()LBody())LI(Lbl()LBody())))");
        assert_eq!(n, [numbering]);
        let text = extract_text(&bytes).join("");
        assert!(text.contains("Alpha") && text.contains("Beta"));
    }
}
#[test]
fn nested_numbered_lists_and_explicit_restarts_keep_their_hierarchy() {
    let mut d = doc_with_text("First\nSub one\nSub two\nSecond");
    let sid = *d.stories.keys().next().unwrap();
    for (p, (level, style)) in d.story_mut(sid).unwrap().paras.iter_mut().zip([
        (1, NumberStyle::Arabic),
        (2, NumberStyle::LowerLetters),
        (2, NumberStyle::LowerLetters),
        (1, NumberStyle::Arabic),
    ]) {
        p.para = ParaAttrs { list_type: Some(ListType::Numbers), list_level: Some(level), number_style: Some(style), ..Default::default() };
    }
    let (tree, n) = structure(&tagged(&d));
    assert_eq!(tree, "Document(L(LI(Lbl()LBody(L(LI(Lbl()LBody())LI(Lbl()LBody()))))LI(Lbl()LBody())))");
    assert_eq!(n, ["Decimal", "LowerAlpha"]);
    d.story_mut(sid).unwrap().paras[3].para.start_at = Some(Some(10));
    let (tree, n) = structure(&tagged(&d));
    assert_eq!(n, ["Decimal", "LowerAlpha", "Decimal"]);
    assert!(tree.ends_with("L(LI(Lbl()LBody())))"));
}
#[test]
fn li_export_tags_need_no_empty_label_and_numbered_headings_stay_headings() {
    use pagenor_doc::{ExportTag, ParagraphStyle};
    let mut d = doc_with_text("One\nTwo");
    d.styles_mut().paragraph.push(ParagraphStyle {
        name: "ListItem".into(),
        based_on: None,
        next_style: None,
        para: Default::default(),
        chars: Default::default(),
        shortcut: String::new(),
    });
    d.styles_mut().export_tags.insert("p:ListItem".into(), ExportTag { tag: "li".into(), ..Default::default() });
    let sid = *d.stories.keys().next().unwrap();
    for p in &mut d.story_mut(sid).unwrap().paras {
        p.style = "ListItem".into();
    }
    assert_eq!(structure(&tagged(&d)), ("Document(L(LI(LBody())LI(LBody())))".into(), vec!["None".into()]));
    d.styles_mut().export_tags.insert("p:ListItem".into(), ExportTag { tag: "h1".into(), ..Default::default() });
    let st = d.story_mut(sid).unwrap();
    st.format_paras(0..st.len(), |p| p.para.list_type = Some(ListType::Numbers));
    let (tree, n) = structure(&tagged(&d));
    assert_eq!(tree, "Document(H1()H1())");
    assert!(n.is_empty());
}
#[test]
fn empty_non_list_paragraph_splits_a_list_but_an_empty_list_paragraph_does_not() {
    let mut d = doc_with_text("One\n\nTwo");
    let sid = *d.stories.keys().next().unwrap();
    let st = d.story_mut(sid).unwrap();
    st.paras[0].para.list_type = Some(ListType::Numbers);
    st.paras[2].para.list_type = Some(ListType::Numbers);
    assert_eq!(structure(&tagged(&d)).1, ["Decimal", "Decimal"]);
    assert!(extract_text(&tagged(&d)).join(" ").contains("2."), "a new semantic list keeps the continued visible number");
    d.story_mut(sid).unwrap().paras[1].para.list_type = Some(ListType::Numbers);
    assert_eq!(structure(&tagged(&d)).1, ["Decimal"]);
}
#[test]
fn threaded_list_across_pages_keeps_one_list_and_source_text() {
    let mut d = Document::new(&NewDocument { pages: 2, facing_pages: false, ..Default::default() });
    let layer = d.default_layer();
    let text = (0..12).map(|i| format!("Item {i}")).collect::<Vec<_>>().join("\n");
    let (a, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(36., 36., 300., 75.), layer, &text, ParaFormat::default()).unwrap();
    let (b, _) = d.add_text_frame(SpreadRef::Doc(1), Rect::new(36., 36., 300., 700.), layer, "", ParaFormat::default()).unwrap();
    d.thread(a, b).unwrap();
    let st = d.story_mut(sid).unwrap();
    st.format_paras(0..st.len(), |p| p.para.list_type = Some(ListType::Numbers));
    let before = d.clone();
    let bytes = tagged(&d);
    let (tree, n) = structure(&bytes);
    assert_eq!(n, ["Decimal"]);
    assert_eq!(tree.matches("LI(").count(), 12);
    let extracted = extract_text(&bytes);
    assert_eq!(extracted.len(), 2);
    assert!(extracted[0].contains("Item 0") && extracted[1].contains("Item 11"));
    assert_eq!(d, before);
}
