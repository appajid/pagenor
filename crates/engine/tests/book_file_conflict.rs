//! A book open in two sessions (DesignCraft #4965).
use pagenor_engine::Session;
use serde_json::json;

#[test]
fn a_book_changed_by_another_session_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = |n: &str| dir.path().join(n).to_string_lossy().to_string();
    let book = path("guide.pbook");
    let mut one = Session::new();
    for n in ["a.pgnr", "b.pgnr"] {
        one.execute("file.new", &json!({"pages": 2})).unwrap();
        one.execute("file.saveAs", &json!({"path": path(n)})).unwrap();
        one.execute("file.close", &json!({})).unwrap();
    }
    one.execute("book.new", &json!({"path": book})).unwrap();
    one.execute("book.add", &json!({"path": path("a.pgnr")})).unwrap();
    one.execute("book.add", &json!({"path": path("b.pgnr")})).unwrap();
    let mut two = Session::new();
    two.execute("book.open", &json!({"path": book})).unwrap();
    // Each session's own changes go through, one after the other.
    one.execute("book.move", &json!({"from": 0, "to": 1})).unwrap();
    let files = || [&book, &path("a.pgnr"), &path("b.pgnr")].map(|p| std::fs::read(p).unwrap());
    let before = files();
    for (command, params) in [
        ("book.paginate", json!({})),
        ("book.syncStyles", json!({})),
        ("book.refreshToc", json!({})),
        ("book.remove", json!({"index": 0})),
        ("book.move", json!({"from": 0, "to": 1})),
        ("book.styleSource", json!({"index": 1})),
    ] {
        let e = two.execute(command, &params).unwrap_err().to_string();
        assert!(e.contains("changed on disk"), "{command}: {e}");
        assert_eq!(files(), before, "{command} wrote nothing");
    }
    // Reopened, it goes by the new order; a deleted book file doesn't stop an update.
    two.execute("book.open", &json!({"path": book})).unwrap();
    two.execute("book.paginate", &json!({})).unwrap();
    std::fs::remove_file(&book).unwrap();
    two.execute("book.paginate", &json!({})).unwrap();
    assert!(std::path::Path::new(&book).exists());
}
