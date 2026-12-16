use super::*;

#[test]
fn shell_icons_precede_disk_checks_and_app_shortcuts_are_excluded() {
    let desktop = std::env::temp_dir().join(format!(
        "deskzoo-windows-icons-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir_all(desktop.join("This PC")).unwrap();
    fs::write(
        desktop.join("Microsoft Word 2010.lnk"),
        b"not a folder shortcut",
    )
    .unwrap();
    let this_pc = classified_icon_path(&desktop, "\u{200e}This PC", None).unwrap();
    assert!(this_pc.1);
    assert_eq!(
        icon_identity(&desktop, "\u{200e}This PC", &this_pc.0, None),
        "folder:shell:this_pc"
    );
    if let Some(profile) = profile_directory() {
        let name = profile.file_name().unwrap().to_string_lossy();
        fs::create_dir_all(desktop.join(name.as_ref())).unwrap();
        let icon = classified_icon_path(&desktop, &format!("\u{200e}{name}"), None).unwrap();
        assert!(icon.1);
        assert_eq!(
            icon_identity(&desktop, &name, &icon.0, None),
            usage::canonical_folder_id(&profile)
        );
        assert_eq!(
            usage::canonical_folder_id(&icon.0),
            usage::canonical_folder_id(&profile)
        );
        let labels = HashMap::from([(name.to_lowercase(), icon.0.clone())]);
        let explorer = match_folder(&name, &desktop, &[], &labels).unwrap();
        assert_eq!(explorer, profile);
    }
    assert!(classified_icon_path(&desktop, "Microsoft Word 2010", None).is_none());
    fs::remove_dir_all(desktop).unwrap();
}
