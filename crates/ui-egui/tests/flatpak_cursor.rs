//! The packaged UI must find a host cursor without broad filesystem grants.
#[test]
fn flatpak_cursor_search_includes_host_themes() {
    for manifest in [
        include_str!("../../../packaging/linux/flatpak/org.pagenor.app.yml"),
        include_str!("../../../packaging/linux/flatpak/org.pagenor.app.bundle.yml"),
    ] {
        let args: Vec<_> = manifest.lines().map(str::trim).filter_map(|l| l.strip_prefix("- --")).collect();
        let path = args.iter().find_map(|l| l.strip_prefix("env=XCURSOR_PATH=")).expect("cursor search path");
        let dirs: Vec<_> = path.split(':').collect();
        for host in ["/run/host/share/icons", "/run/host/user-share/icons"] {
            assert!(dirs.contains(&host));
        }
        assert!(!args.iter().any(|a| ["filesystem=host", "filesystem=home"].contains(a)));
    }
}
