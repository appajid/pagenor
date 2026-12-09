use super::*;
use crate::Session;
use serde_json::json;

fn new(path: &Path) -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({"title":"Synthetic conflict test"})).unwrap();
    edit(&mut s, "First");
    s.execute("file.saveAs", &json!({"path":path})).unwrap();
    s
}
fn open(path: &Path) -> Session {
    let mut s = Session::new();
    s.execute("file.open", &json!({"path":path})).unwrap();
    s
}
fn edit(s: &mut Session, text: &str) {
    s.execute("frame.create", &json!({"rect":[36,36,300,200],"content":"text","text":text})).unwrap();
}

#[test]
fn stale_save_save_as_and_copy_preserve_other_writer_and_unsaved_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut a = new(&path);
    let mut b = open(&path);
    edit(&mut a, "Writer A");
    a.execute("file.save", &json!({})).unwrap();
    let disk = std::fs::read(&path).unwrap();
    edit(&mut b, "Writer B తెలుగు");
    let doc = b.doc().unwrap().doc.clone();
    let saved = b.doc().unwrap().saved_doc.clone();
    let revision = b.doc().unwrap().saved_revision;
    let undo = b.doc().unwrap().history.undo.len();
    for command in ["file.save", "file.saveAs", "file.saveACopy", "file.exportIdml"] {
        let e = b.execute(command, &json!({"path":path})).unwrap_err().to_string();
        assert!(e.contains("onDiskChanged") && e.contains("Save As"), "{command}: {e}");
        let st = b.doc().unwrap();
        assert!(Arc::ptr_eq(&doc, &st.doc) && Arc::ptr_eq(&saved, &st.saved_doc));
        assert_eq!((st.saved_revision, st.history.undo.len()), (revision, undo));
        assert!(st.is_dirty());
        assert_eq!(std::fs::read(&path).unwrap(), disk);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "staging is removed");
    }
    let rescue = dir.path().join("Rescued.pgnr");
    b.execute("file.saveAs", &json!({"path":rescue})).unwrap();
    assert!(!b.doc().unwrap().is_dirty());
    assert_eq!(open(&rescue).doc().unwrap().doc.stories.len(), 2);
    assert_eq!(std::fs::read(&path).unwrap(), disk);
}

#[test]
fn same_bytes_and_own_copy_refresh_are_accepted_without_clearing_dirty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut s = new(&path);
    let original = std::fs::read(&path).unwrap();
    std::fs::write(&path, &original).unwrap();
    edit(&mut s, "New text");
    let saved = s.doc().unwrap().saved_doc.clone();
    s.execute("file.saveACopy", &json!({"path":path})).unwrap();
    assert!(s.doc().unwrap().is_dirty());
    assert!(Arc::ptr_eq(&saved, &s.doc().unwrap().saved_doc));
    edit(&mut s, "More text");
    s.execute("file.save", &json!({})).unwrap();
    assert!(!s.doc().unwrap().is_dirty());
    assert_eq!(open(&path).doc().unwrap().doc.stories.len(), 3);
}

#[test]
fn deleted_own_file_cannot_be_silently_recreated_but_revert_accepts_new_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut a = new(&path);
    let mut b = open(&path);
    edit(&mut b, "Unsaved");
    std::fs::remove_file(&path).unwrap();
    assert!(b.execute("file.save", &json!({})).unwrap_err().to_string().contains("onDiskChanged"));
    assert!(!path.exists());
    // A deliberately different Save As recreates a valid latest file for Revert.
    let other = dir.path().join("Other.pgnr");
    a.execute("file.saveAs", &json!({"path":other})).unwrap();
    std::fs::copy(&other, &path).unwrap();
    b.execute("file.revert", &json!({})).unwrap();
    edit(&mut b, "After revert");
    b.execute("file.save", &json!({})).unwrap();
}

#[test]
fn aliases_do_not_bypass_a_stale_baseline_and_hard_link_copy_does_not_refresh_original() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut s = new(&path);
    let bytes = std::fs::read(&path).unwrap();
    let alias = dir.path().join("Alias.pgnr");
    std::fs::hard_link(&path, &alias).unwrap();
    edit(&mut s, "Unsaved");
    std::fs::write(&path, b"other writer").unwrap();
    let dot = dir.path().join(".").join("Shared.pgnr");
    for p in [&dot, &alias] {
        assert!(s.execute("file.saveAs", &json!({"path":p})).unwrap_err().to_string().contains("onDiskChanged"));
    }
    // Restore exact original bytes, then a copy replaces only its hard-link alias.
    std::fs::write(&path, &bytes).unwrap();
    s.execute("file.saveACopy", &json!({"path":alias})).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_ne!(std::fs::read(&alias).unwrap(), bytes);
    s.execute("file.save", &json!({})).unwrap();
}

#[cfg(unix)]
#[test]
fn symlink_alias_and_retargeted_symlink_are_guarded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut a = new(&path);
    let link = dir.path().join("Link.pgnr");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let mut b = open(&link);
    edit(&mut b, "Own unsaved work");
    edit(&mut a, "Writer A");
    a.execute("file.save", &json!({})).unwrap();
    assert!(b.execute("file.save", &json!({})).unwrap_err().to_string().contains("onDiskChanged"));
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    let other = dir.path().join("Other.pgnr");
    std::fs::copy(&path, &other).unwrap();
    b.execute("file.revert", &json!({})).unwrap();
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&other, &link).unwrap();
    edit(&mut b, "Own work");
    assert!(b.execute("file.save", &json!({})).unwrap_err().to_string().contains("onDiskChanged"));
}

#[test]
fn verification_follows_staging_and_keeps_newer_bytes_and_cleans_temp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let s = new(&path);
    let version = s.doc().unwrap().disk_version.get().unwrap();
    let resolved = target(&path).unwrap();
    let result = crate::native_save::write_checked(&path, b"staged complete document", |at| {
        assert_eq!(target(at).unwrap(), resolved);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2, "bytes are staged");
        std::fs::write(&path, b"a newer writer arrived during staging").unwrap();
        verify(&version, &path, &resolved)
    });
    assert!(result.unwrap_err().to_string().contains("onDiskChanged"));
    assert_eq!(std::fs::read(&path).unwrap(), b"a newer writer arrived during staging");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn recovery_retains_verified_baseline_and_rejects_legacy_unverified_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let recovery = dir.path().join("recovery");
    let mut a = new(&path);
    let mut b = open(&path);
    edit(&mut b, "Recovered own work");
    crate::recovery::save(&b, &recovery).unwrap();
    edit(&mut a, "Newer disk work");
    a.execute("file.save", &json!({})).unwrap();
    let mut restored = Session::new();
    crate::recovery::open(&mut restored, &recovery).unwrap();
    assert!(restored.execute("file.save", &json!({})).unwrap_err().to_string().contains("onDiskChanged"));
    let rescue = dir.path().join("Recovered.pgnr");
    restored.execute("file.saveAs", &json!({"path":rescue})).unwrap();
    // Older checkpoints have a path but no trustworthy source digest.
    edit(&mut b, "Older checkpoint");
    b.doc_mut().unwrap().disk_version = DiskVersion::default();
    crate::recovery::save(&b, &recovery).unwrap();
    let mut legacy = Session::new();
    crate::recovery::open(&mut legacy, &recovery).unwrap();
    assert!(legacy.execute("file.save", &json!({})).unwrap_err().to_string().contains("diskVersionUnavailable"));
}

#[test]
fn own_copy_updates_recovery_metadata_even_with_unchanged_document_allocation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let recovery = dir.path().join("recovery");
    let mut s = new(&path);
    edit(&mut s, "Dirty work");
    assert_eq!(crate::recovery::save(&s, &recovery).unwrap(), 1);
    let before = crate::recovery::list(&recovery)[0].1["diskVersion"].clone();
    s.execute("file.saveACopy", &json!({"path":path})).unwrap();
    assert_eq!(crate::recovery::save(&s, &recovery).unwrap(), 1);
    assert_ne!(crate::recovery::list(&recovery)[0].1["diskVersion"], before);
    assert_eq!(crate::recovery::save(&s, &recovery).unwrap(), 0);
    let mut back = Session::new();
    crate::recovery::open(&mut back, &recovery).unwrap();
    back.execute("file.save", &json!({})).unwrap();
}

#[test]
fn successful_write_baseline_survives_guard_rollback_without_retargeting_save_as() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shared.pgnr");
    let mut s = new(&path);
    edit(&mut s, "Unsaved");
    let doc = s.doc().unwrap().doc.clone();
    let result = s.guarded("synthetic.postwrite.panic", |s| {
        s.execute("file.save", &json!({}))?;
        panic!("synthetic failure after a successful save");
    });
    assert!(result.is_err());
    assert!(Arc::ptr_eq(&doc, &s.doc().unwrap().doc));
    s.execute("file.save", &json!({})).unwrap();
    let other = dir.path().join("Other.pgnr");
    let result = s.guarded("synthetic.postwrite.saveas.panic", |s| {
        s.execute("file.saveAs", &json!({"path":other}))?;
        panic!("synthetic failure after Save As");
    });
    assert!(result.is_err());
    assert_eq!(s.doc().unwrap().path.as_deref(), path.to_str());
    edit(&mut s, "Still belongs to first path");
    s.execute("file.save", &json!({})).unwrap();
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn case_alias_does_not_recreate_a_deleted_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Original.pgnr");
    let alias = dir.path().join("original.PGNR");
    let mut s = new(&path);
    edit(&mut s, "Unsaved");
    std::fs::remove_file(&path).unwrap();
    assert!(s.execute("file.saveAs", &json!({"path":alias})).unwrap_err().to_string().contains("onDiskChanged"));
    assert!(!path.exists() && !alias.exists());
}
