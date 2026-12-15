use super::*;

#[test]
fn workarea_and_bottom_panel_strut_keep_desktop_above_taskbar() {
    let screen = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let work = workarea_rect(&[0, 0, 1920, 1080, 72, 36, 1800, 1004], 1, screen);
    assert_eq!(
        bottom_swim_rect(screen, work, &[]),
        Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040
        }
    );
    let mut strut = [0; 12];
    strut[3] = 60;
    strut[10] = 0;
    strut[11] = 1919;
    let free = bottom_swim_rect(screen, screen, &strut_rects(&strut, screen));
    assert_eq!(
        free,
        Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1020
        }
    );
    assert_eq!(
        bottom_swim_rect(screen, work, &strut_rects(&strut, screen)),
        free
    );
}

#[test]
fn left_button_is_observed_without_grabbing() {
    assert!(observes_feeding_click(1));
    assert!(!observes_feeding_click(2));
    assert!(!observes_feeding_click(3));
}

#[test]
fn sprite_wave_and_rotation_reach_vertical_headings() {
    assert_eq!(rotated_offset(0, 3, 6., (1., 0.)), (-6., 0.));
    let up = visual_heading(0., -100., false);
    let down_left = visual_heading(-1., 100., true);
    assert!(up.0.abs() < 1e-6 && up.1 < -0.999);
    assert!(down_left.0.abs() < 0.02 && down_left.1 > 0.999);
    assert_eq!(mirrored_glyph('❯', true), '❮');
    assert_eq!(mirrored_glyph('◢', true), '◣');
    assert_eq!(mirrored_glyph('❯', false), '❯');
    assert_ne!(
        wave_anchor_offset(0, 5, 6., 0., 0., up),
        wave_anchor_offset(0, 5, 6., 0., 0.2, up)
    );
    assert_eq!(scale_bucket(0.75), 0);
    assert_eq!(scale_bucket(1.0), 1);
    assert_eq!(scale_bucket(1.45), 2);
    assert_ne!(
        procedural_glyph_id('\u{20000}', 0, 0),
        procedural_glyph_id('\0', 1, 0)
    );
    assert!(make_glyph_raster('◈', 2, glyph_rotation_bucket(0.0))
        .data
        .iter()
        .any(|&alpha| alpha > 0));
    assert_ne!(
        make_glyph_raster('◢', 1, glyph_rotation_bucket(0.0)).data,
        make_glyph_raster('◢', 1, glyph_rotation_bucket(std::f32::consts::FRAC_PI_2)).data
    );
}

#[test]
fn snout_follows_level_upward_and_downward_pitch_in_both_directions() {
    for (vx, vy, left, expected) in [
        (100., 0., false, '❯'),
        (100., -20., false, '❯'),
        (100., 20., false, '❯'),
        (100., -40., false, '◥'),
        (100., 40., false, '◢'),
        (-100., 0., true, '❮'),
        (-100., -40., true, '◤'),
        (-100., 40., true, '◣'),
    ] {
        let heading = visual_heading(vx, vy, left);
        assert_eq!(head_glyph(heading, left, '❯'), expected);
        assert!(make_glyph_raster(expected, 1, glyph_rotation_bucket(0.0))
            .data
            .iter()
            .any(|&alpha| alpha > 0));
    }
    let steep = visual_heading(1., -100., false);
    assert!(steep.1 < -0.999);
    assert_eq!(head_glyph(steep, false, '❯'), '◥');
    assert_eq!(head_glyph(visual_heading(0., 0., false), false, '❯'), '❯');
}

// Protocol tests inspect controlled synthetic X11 windows, not desktop coverage.
fn test_overlay() -> LinuxOverlay {
    let (conn, index) = x11rb::connect(None).unwrap();
    LinuxOverlay::from_connection(conn, index).unwrap()
}

#[test]
fn gio_metadata_parses_multiple_icons_and_prefers_desktop_position() {
    let paths = vec![
        PathBuf::from("/home/test/Desktop/HoCa"),
        PathBuf::from("/home/test/Desktop/Other"),
    ];
    let output = "uri: file:///home/test/Desktop/HoCa\nlocal path: /home/test/Desktop/HoCa\nattributes:\n  metadata::nautilus-icon-position: 100,200\n  metadata::desktop-icon-position: \"420,250\"\nuri: file:///home/test/Desktop/Other\nlocal path: /home/test/Desktop/Other\nattributes:\n  metadata::nemo-icon-position: 60, 150\n";
    let positions = parse_gio_icon_positions(output, &paths);
    assert_eq!(positions.get(&paths[0]), Some(&(420, 250)));
    assert_eq!(positions.get(&paths[1]), Some(&(60, 150)));
    assert_eq!(parse_icon_coordinate("invalid"), None);
    assert_eq!(parse_icon_coordinate("\"-20, 300\""), Some((-20, 300)));
}

#[test]
fn virtual_home_metadata_and_ding_settings_are_recognized() {
    let home = PathBuf::from("/home/test");
    let output = "uri: file:///home/test\nlocal path: /home/test\nattributes:\n  metadata::desktop-icon-position: 600,240\n";
    assert_eq!(
        parse_gio_icon_positions(output, std::slice::from_ref(&home)).get(&home),
        Some(&(600, 240))
    );
    assert!(home_from_title("Home - Files", &home));
    assert!(home_from_title("test", &home));
    assert!(!home_from_title("Projects - Files", &home));
    assert!(ding_is_enabled(
        "['ding@rastersoft.com', 'ubuntu-dock@ubuntu.com']"
    ));
    assert!(!ding_is_enabled("['ubuntu-dock@ubuntu.com']"));
}

#[test]
fn home_scan_only_tracks_visible_directories_through_depth_four() {
    let home = std::env::temp_dir().join(format!("deskzoo-home-{}", std::process::id()));
    let desktop = home.join("Desktop");
    std::fs::create_dir_all(desktop.join("Folder")).unwrap();
    std::fs::create_dir_all(home.join("Projects/a/b/c")).unwrap();
    std::fs::create_dir_all(home.join(".cache/hidden")).unwrap();
    std::fs::write(home.join("notes.txt"), b"notes").unwrap();
    let directories = scan_home_directories(&home, &desktop).unwrap();
    assert!(directories.contains(&home.join("Projects/a/b")));
    assert!(!directories.contains(&home.join("Projects/a/b/c")));
    assert!(!directories.contains(&desktop));
    assert!(!directories.contains(&home.join(".cache")));
    assert!(directories.contains(&home.join("notes.txt")));
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn custom_desktop_path_is_preserved() {
    assert_eq!(
        resolve_desktop_path("/tmp/custom-desktop").unwrap(),
        PathBuf::from("/tmp/custom-desktop")
    );
}

#[test]
fn wayland_sessions_are_rejected_before_creating_an_overlay() {
    assert!(wayland_session(Some("wayland"), true));
    assert!(wayland_session(Some("WAYLAND"), false));
    assert!(wayland_session(None, true));
    assert!(wayland_session(Some(""), true));
    assert!(!wayland_session(Some("x11"), false));
    assert!(!wayland_session(Some("x11"), true)); // Server extension still checked.
    assert!(!wayland_session(None, false));
}

#[test]
fn root_tree_fallback_and_unlisted_windows_keep_their_z_order() {
    let tree = [
        StackedClient {
            window: 1,
            frame: 101,
        },
        StackedClient {
            window: 2,
            frame: 102,
        },
        StackedClient {
            window: 3,
            frame: 3,
        },
        StackedClient {
            window: 4,
            frame: 104,
        },
    ];
    assert_eq!(merge_stacking(&[], &tree), tree);
    assert_eq!(merge_stacking(&[1, 2, 4], &tree), tree); // Unlisted panel between clients.
    assert_eq!(merge_stacking(&[1, 99, 2, 4], &tree), tree); // Closed client omitted.
}

#[test]
fn only_exact_file_manager_classes_match() {
    for class in [
        "Thunar",
        "NAUTILUS",
        "org.gnome.Nautilus",
        "Dolphin",
        "Nemo",
        "PCManFM",
        "Caja",
    ] {
        assert!(is_file_manager(format!("instance\0{class}\0").as_bytes()));
    }
    for class in [
        b"code\0Code\0".as_slice(),
        b"firefox\0Firefox\0",
        b"terminal\0Terminal\0",
        b"fake-thunar\0fake-thunar\0",
        b"nemo-desktop\0Nemo-desktop\0",
    ] {
        assert!(!is_file_manager(class));
    }
}

#[test]
fn ding_desktop_identity_does_not_classify_other_gjs_windows() {
    assert!(is_desktop_surface(true, false, b"gjs\0Gjs\0", ""));
    assert!(is_desktop_surface(false, false, b"ding\0Ding\0", ""));
    assert!(is_desktop_surface(
        false,
        false,
        b"gjs\0Gjs\0",
        "@!0,0;BDHF"
    ));
    assert!(is_desktop_surface(
        false,
        false,
        b"gjs\0Gjs\0",
        "@!1080,0;BDHF"
    ));
    assert!(is_desktop_surface(
        false,
        false,
        b"xfdesktop\0Xfdesktop\0",
        ""
    ));
    assert!(!is_desktop_surface(false, false, b"gjs\0Gjs\0", "Home"));
    assert!(!is_desktop_surface(
        false,
        true,
        b"org.gnome.Nautilus\0Org.gnome.Nautilus\0",
        "Home"
    ));
    assert!(!is_desktop_surface(
        false,
        true,
        b"org.gnome.Nautilus\0Org.gnome.Nautilus\0",
        "@!0,0;BDHF"
    ));
}

#[test]
fn folder_titles_resolve_unambiguously_under_desktop() {
    let root = Path::new("/home/test/Desktop");
    let directories = vec![
        root.join("work"),
        root.join("a/shared"),
        root.join("b/shared"),
    ];
    assert_eq!(
        folder_from_title("work - Thunar", root, &directories),
        Some(root.join("work"))
    );
    assert_eq!(
        folder_from_title("/home/test/Desktop/a/shared - Files", root, &directories),
        Some(root.join("a/shared"))
    );
    assert_eq!(folder_from_title("shared - Nemo", root, &directories), None);
    assert_eq!(
        folder_from_title("Desktop - Files", root, &directories),
        Some(root.to_path_buf())
    );
    assert_eq!(
        folder_from_title("Downloads - Dolphin", root, &directories),
        None
    );
}

#[test]
fn preferred_sources_parse_paths_and_nautilus_collections() {
    assert_eq!(
        file_uri_path("file:///home/test/My%20Work"),
        Some("/home/test/My Work".into())
    );
    assert_eq!(file_uri_path("file://remotehost/folder"), None);
    assert_eq!(
        parse_bookmarks("file:///home/test/projects Projects\nhttps://example.com ignored\n"),
        vec![PathBuf::from("/home/test/projects")]
    );
    assert_eq!(parse_user_dirs("XDG_DOCUMENTS_DIR=\"$HOME/Documents\"\nXDG_DOWNLOAD_DIR=\"${HOME}/Downloads\"\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"", Path::new("/home/test")), vec![PathBuf::from("/home/test/Documents"), PathBuf::from("/home/test/Downloads")]);
    assert_eq!(
        parse_tracker_starred("url\n| file:///home/test/Star%20Folder |"),
        vec![PathBuf::from("/home/test/Star Folder")]
    );
    assert_eq!(
        nautilus_collection_from_title("Starred - Files"),
        Some(STARRED_COLLECTION.into())
    );
    assert_eq!(
        nautilus_collection_from_title("Recent"),
        Some(RECENT_COLLECTION.into())
    );
    assert_eq!(
        folder_from_title(
            "projects - Files",
            Path::new("/home/test/Desktop"),
            &[PathBuf::from("/home/test/projects")]
        ),
        Some(PathBuf::from("/home/test/projects"))
    );
}

#[test]
fn drawing_coordinates_are_finite_and_in_range() {
    let screen = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    assert_eq!(drawing_position(screen, -100., -1.), Some((0, 0)));
    assert_eq!(drawing_position(screen, 1920., 1080.), Some((1919, 1079)));
    assert_eq!(
        drawing_position(screen, f32::MAX, f32::MAX),
        Some((1919, 1079))
    );
    assert_eq!(drawing_position(screen, f32::NAN, 0.), None);
    assert_eq!(drawing_position(screen, 0., f32::INFINITY), None);
    let large = Rect {
        w: 65535,
        h: 65535,
        ..screen
    };
    assert_eq!(
        drawing_position(large, 50000., 50000.),
        Some((i16::MAX, i16::MAX))
    );
}

#[test]
fn dirty_rectangles_pad_clip_and_merge_motion() {
    let screen = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    assert_eq!(
        padded_dirty(
            screen,
            Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 10
            }
        ),
        Some(Rect {
            x: 0,
            y: 0,
            w: 14,
            h: 14
        })
    );
    let mut dirty = vec![
        Rect {
            x: 100,
            y: 100,
            w: 30,
            h: 20,
        },
        Rect {
            x: 120,
            y: 100,
            w: 30,
            h: 20,
        },
        Rect {
            x: 500,
            y: 500,
            w: 10,
            h: 10,
        },
    ];
    merge_dirty(&mut dirty);
    assert_eq!(dirty.len(), 2);
    assert!(dirty.contains(&Rect {
        x: 100,
        y: 100,
        w: 50,
        h: 20
    }));
}

#[test]
fn input_rectangles_clip_to_screen_without_wrapping() {
    let screen = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let rect = |bounds, x, y, w, h| {
        input_rectangle(bounds, x, y, w, h).map(|r| (r.x, r.y, r.width, r.height))
    };
    assert_eq!(rect(screen, -10, -20, 30, 40), Some((0, 0, 20, 20)));
    assert_eq!(rect(screen, 1910, 1070, 50, 50), Some((1910, 1070, 10, 10)));
    assert_eq!(rect(screen, 1920, 1080, 10, 10), None);
    assert_eq!(rect(screen, -100, -100, 10, 10), None);
    assert_eq!(rect(screen, 0, 0, 0, 10), None);
    assert_eq!(
        rect(
            Rect {
                w: 65535,
                h: 65535,
                ..screen
            },
            40000,
            0,
            10,
            10
        ),
        None
    );
}

#[test]
#[ignore = "requires a live composited X11 display"]
fn reparented_untyped_clients_use_screen_geometry_and_tree_fallback() {
    use x11rb::wrapper::ConnectionExt as _;
    let mut overlay = test_overlay();
    overlay.set_debug_windows(true);
    let conn = &overlay.conn;
    let frame = conn.generate_id().unwrap();
    let client = conn.generate_id().unwrap();
    conn.create_window(
        0,
        frame,
        overlay.root,
        140,
        160,
        314,
        236,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().override_redirect(1),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.create_window(
        0,
        client,
        frame,
        7,
        29,
        300,
        200,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new(),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.change_property8(
        PropMode::REPLACE,
        client,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"code\0Code\0",
    )
    .unwrap();
    conn.change_property32(
        PropMode::REPLACE,
        client,
        overlay.window_atoms.frame_extents,
        AtomEnum::CARDINAL,
        &[7, 7, 29, 7],
    )
    .unwrap();
    conn.map_window(client).unwrap();
    conn.map_window(frame).unwrap().check().unwrap();
    let geometry = conn.get_geometry(client).unwrap().reply().unwrap();
    assert_eq!((geometry.x, geometry.y), (7, 29));
    let (window, pool) = overlay
        .inspect_window(client, Some(frame), None, Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert_eq!(
        window.bounds,
        Rect {
            x: 140,
            y: 160,
            w: 314,
            h: 236
        }
    );
    assert!(!window.is_desktop);
    assert!(pool.is_none());
    let tree = overlay.root_stacking(&HashSet::new()).unwrap();
    assert!(tree.contains(&StackedClient {
        window: client,
        frame
    }));
    assert!(!tree
        .iter()
        .any(|c| c.window == overlay.window || c.frame == overlay.window));
    assert!(merge_stacking(&[], &tree).contains(&StackedClient {
        window: client,
        frame
    }));
    // A classed WM frame must not replace an EWMH-listed application client.
    conn.change_property8(
        PropMode::REPLACE,
        frame,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"xfwm4\0Xfwm4\0",
    )
    .unwrap();
    let tree = overlay.root_stacking(&HashSet::from([client])).unwrap();
    assert!(tree.contains(&StackedClient {
        window: client,
        frame
    }));
    assert!(!tree.iter().any(|c| c.window == frame));
    overlay
        .debug_window(
            StackedClient {
                window: client,
                frame,
            },
            0,
            Some(&(window.clone(), None)),
        )
        .unwrap();
    // Missing extents still use the translated outer frame.
    conn.delete_property(client, overlay.window_atoms.frame_extents)
        .unwrap();
    let (window, _) = overlay
        .inspect_window(client, Some(frame), None, Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert_eq!(
        window.bounds,
        Rect {
            x: 140,
            y: 160,
            w: 314,
            h: 236
        }
    );
    // An untyped file manager is NORMAL too, and its pane remains client-relative.
    conn.change_property8(
        PropMode::REPLACE,
        client,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"thunar\0Thunar\0",
    )
    .unwrap();
    conn.change_property8(
        PropMode::REPLACE,
        client,
        overlay.name_atom,
        AtomEnum::STRING,
        b"Desktop - Thunar",
    )
    .unwrap();
    let (_, pool) = overlay
        .inspect_window(client, Some(frame), None, Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert_eq!(
        pool.unwrap().bounds,
        Rect {
            x: 147,
            y: 225,
            w: 300,
            h: 164
        }
    );
    conn.unmap_window(frame).unwrap().check().unwrap();
    assert!(overlay
        .inspect_window(client, Some(frame), None, Path::new("/tmp"))
        .unwrap()
        .is_none());
    assert!(!overlay
        .root_stacking(&HashSet::new())
        .unwrap()
        .iter()
        .any(|c| c.window == client || c.frame == frame));
    conn.destroy_window(frame).unwrap().check().unwrap();
}

#[test]
#[ignore = "requires a live composited X11 display"]
fn window_metadata_filters_apps_hidden_windows_and_desktop_surfaces() {
    use x11rb::wrapper::ConnectionExt as _;
    let overlay = test_overlay();
    let conn = &overlay.conn;
    let id = conn.generate_id().unwrap();
    conn.create_window(
        0,
        id,
        overlay.root,
        100,
        100,
        300,
        200,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().override_redirect(1),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.change_property32(
        PropMode::REPLACE,
        id,
        overlay.window_atoms.window_type,
        AtomEnum::ATOM,
        &[overlay.window_atoms.normal],
    )
    .unwrap();
    conn.change_property8(
        PropMode::REPLACE,
        id,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"thunar\0Thunar\0",
    )
    .unwrap();
    conn.change_property8(
        PropMode::REPLACE,
        id,
        overlay.name_atom,
        AtomEnum::STRING,
        b"Desktop - Thunar",
    )
    .unwrap();
    conn.change_property32(
        PropMode::REPLACE,
        id,
        overlay.window_atoms.frame_extents,
        AtomEnum::CARDINAL,
        &[2, 2, 24, 2],
    )
    .unwrap();
    conn.map_window(id).unwrap().check().unwrap();
    let (window, pool) = overlay
        .inspect_window(id, None, Some(0), Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert_eq!(
        window.bounds,
        Rect {
            x: 98,
            y: 76,
            w: 304,
            h: 226
        }
    );
    let pool = pool.unwrap();
    assert_eq!(pool.target_path, Path::new("/tmp"));
    assert_eq!(
        pool.bounds,
        Rect {
            x: 100,
            y: 136,
            w: 300,
            h: 164
        }
    );
    conn.change_property8(
        PropMode::REPLACE,
        id,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"code\0Code\0",
    )
    .unwrap();
    let (window, pool) = overlay
        .inspect_window(id, None, Some(0), Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert!(pool.is_none());
    assert!(!window.is_desktop);
    conn.change_property32(
        PropMode::REPLACE,
        id,
        overlay.window_atoms.state,
        AtomEnum::ATOM,
        &[overlay.window_atoms.hidden],
    )
    .unwrap();
    assert!(overlay
        .inspect_window(id, None, Some(0), Path::new("/tmp"))
        .unwrap()
        .is_none());
    conn.delete_property(id, overlay.window_atoms.state)
        .unwrap();
    conn.change_property32(
        PropMode::REPLACE,
        id,
        overlay.window_atoms.workspace,
        AtomEnum::CARDINAL,
        &[1],
    )
    .unwrap();
    assert!(overlay
        .inspect_window(id, None, Some(0), Path::new("/tmp"))
        .unwrap()
        .is_none());
    conn.delete_property(id, overlay.window_atoms.workspace)
        .unwrap();
    conn.change_property32(
        PropMode::REPLACE,
        id,
        overlay.window_atoms.window_type,
        AtomEnum::ATOM,
        &[overlay.window_atoms.desktop],
    )
    .unwrap();
    let (window, pool) = overlay
        .inspect_window(id, None, Some(0), Path::new("/tmp"))
        .unwrap()
        .unwrap();
    assert!(window.is_desktop);
    assert!(pool.is_none());
    conn.destroy_window(id).unwrap().check().unwrap();
}

#[test]
#[ignore = "requires a live composited X11 display"]
fn argb_frames_clear_old_pixels_without_bounding_shape() {
    let mut overlay = test_overlay();
    assert!(overlay.argb, "This regression test requires an ARGB visual");
    assert!(overlay.fallback.is_none());
    let mut world = World::new(
        serde_json::from_str(include_str!("../../../assets/config.json")).unwrap(),
        serde_json::from_str(include_str!("../../../assets/species.json")).unwrap(),
        "/tmp".into(),
        overlay.bounds,
    )
    .unwrap();
    for fish in &mut world.fish {
        fish.dormant = true;
    }
    world.fish[0].dormant = false;
    world.fish[0].screen_x = 50.;
    world.fish[0].screen_y = 50.;
    let expected = 0xff000000 | world.species[0].color;
    overlay.render(&world).unwrap();
    let pixels = |overlay: &LinuxOverlay| {
        let reply = overlay
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                overlay.back_pixmap,
                40,
                30,
                80,
                40,
                u32::MAX,
            )
            .unwrap()
            .reply()
            .unwrap();
        assert_eq!(reply.depth, 32);
        reply
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| {
                let bytes = [b[0], b[1], b[2], b[3]];
                if overlay.conn.setup().image_byte_order == ImageOrder::LSB_FIRST {
                    u32::from_le_bytes(bytes)
                } else {
                    u32::from_be_bytes(bytes)
                }
            })
            .collect::<Vec<_>>()
    };
    let first = pixels(&overlay);
    assert!(first.contains(&expected));
    assert!(first.iter().all(|&p| p == 0 || p == expected));
    overlay
        .conn
        .change_gc(
            overlay.transfer_gc,
            &ChangeGCAux::new()
                .function(GX::COPY)
                .plane_mask(u32::MAX)
                .foreground(0),
        )
        .unwrap();
    overlay
        .conn
        .poly_fill_rectangle(
            overlay.back_pixmap,
            overlay.transfer_gc,
            &[Rectangle {
                x: 0,
                y: 0,
                width: overlay.bounds.w as u16,
                height: overlay.bounds.h as u16,
            }],
        )
        .unwrap();
    overlay
        .draw_fish(
            &world.fish[0],
            &world.species[0],
            world.fish_visible_regions(&world.fish[0]),
        )
        .unwrap();
    assert_eq!(pixels(&overlay), first);
    // Clip through the middle of a glyph, rather than hiding just its anchor.
    let editor = ScreenWindow {
        window_id: 99,
        bounds: Rect {
            x: 55,
            y: 0,
            w: 100,
            h: 100,
        },
        is_desktop: false,
    };
    world.sync_visibility(std::slice::from_ref(&editor));
    overlay
        .conn
        .change_gc(
            overlay.transfer_gc,
            &ChangeGCAux::new()
                .function(GX::COPY)
                .plane_mask(u32::MAX)
                .foreground(0),
        )
        .unwrap();
    overlay
        .conn
        .poly_fill_rectangle(
            overlay.back_pixmap,
            overlay.transfer_gc,
            &[Rectangle {
                x: 0,
                y: 0,
                width: overlay.bounds.w as u16,
                height: overlay.bounds.h as u16,
            }],
        )
        .unwrap();
    let fish = &world.fish[0];
    let species = &world.species[0];
    overlay
        .draw_fish(fish, species, world.fish_visible_regions(fish))
        .unwrap();
    // No final erase pass has run: zero occluded pixels proves the drawing GC clips them.
    let clipped = pixels(&overlay);
    for (index, &pixel) in clipped.iter().enumerate() {
        let x = 40 + (index % 80) as i32;
        if x >= 55 {
            assert_eq!(pixel, 0, "No sprite strokes may appear over an editor");
        } else {
            assert_eq!(pixel, first[index]);
        }
    }
    overlay.render(&world).unwrap();
    let input = overlay
        .conn
        .shape_get_rectangles(overlay.window, shape::SK::INPUT)
        .unwrap()
        .reply()
        .unwrap();
    assert!(
        input.rectangles.is_empty(),
        "The overlay must remain click-through"
    );
    world.feed(60., 50.);
    assert!(world.food.is_empty());
    world.sync_visibility(&[]);
    world.fish[0].screen_x = 200.;
    overlay.render(&world).unwrap();
    assert!(
        pixels(&overlay).iter().all(|&p| p == 0),
        "Old sprite pixels must become fully transparent"
    );
    let shape = overlay
        .conn
        .shape_query_extents(overlay.window)
        .unwrap()
        .reply()
        .unwrap();
    assert!(
        !shape.bounding_shaped,
        "ARGB windows must never use ShapeBounding"
    );
    for fish in &mut world.fish {
        fish.dormant = true;
    }
    overlay.render(&world).unwrap();
    assert!(!overlay.has_visible_sprites());
    overlay.render(&world).unwrap();
    assert!(pixels(&overlay).iter().all(|&p| p == 0));
    let input = overlay
        .conn
        .shape_get_rectangles(overlay.window, shape::SK::INPUT)
        .unwrap()
        .reply()
        .unwrap();
    assert!(
        input.rectangles.is_empty(),
        "The overlay must remain click-through after redraw"
    );
    overlay.input().unwrap();
}

#[test]
fn scan_and_watch_stop_at_depth_four_and_follow_directory_renames() {
    let root = std::env::temp_dir().join(format!("deskzoo-depth-{}", std::process::id()));
    std::fs::create_dir_all(root.join("a/b/c/d")).unwrap();
    let tracked = root.join("a/b/c/file.txt");
    let excluded = root.join("a/b/c/d/deep.txt");
    std::fs::write(&tracked, b"tracked").unwrap();
    std::fs::write(&excluded, b"excluded").unwrap();
    let nodes = scan_desktop(&root).unwrap();
    assert!(nodes.contains(&tracked));
    assert!(nodes.contains(&root.join("a/b/c/d")));
    assert!(!nodes.contains(&excluded));
    let mut watcher = DesktopWatcher::new(&root).unwrap();
    assert!(watcher.directories.values().all(|p| p
        .strip_prefix(&root)
        .unwrap()
        .components()
        .count()
        < 4));
    std::fs::File::open(&tracked).unwrap();
    assert!(watcher
        .events()
        .unwrap()
        .iter()
        .any(|e| matches!(e, FileEvent::Open(p) if p == &tracked)));
    std::fs::rename(root.join("a"), root.join("renamed")).unwrap();
    let mut changed = false;
    for _ in 0..50 {
        changed |= watcher
            .events()
            .unwrap()
            .iter()
            .any(|e| matches!(e, FileEvent::Changed | FileEvent::Removed(_)));
        if watcher
            .directories
            .values()
            .any(|p| p == &root.join("renamed/b/c"))
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(changed);
    assert!(watcher
        .directories
        .values()
        .any(|p| p == &root.join("renamed/b/c")));
    let renamed_file = root.join("renamed/b/c/file.txt");
    std::fs::File::open(&renamed_file).unwrap();
    assert!(watcher
        .events()
        .unwrap()
        .iter()
        .any(|e| matches!(e, FileEvent::Open(p) if p == &renamed_file)));
    drop(watcher);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn observes_file_open() {
    let path = std::env::temp_dir().join(format!("deskzoo-watch-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let file = path.join("food.txt");
    std::fs::write(&file, b"test").unwrap();
    let mut watcher = DesktopWatcher::new(&path).unwrap();
    let _handle = std::fs::File::open(&file).unwrap();
    let mut observed = false;
    for _ in 0..20 {
        if watcher
            .events()
            .unwrap()
            .iter()
            .any(|e| matches!(e,FileEvent::Open(p) if p==&file))
        {
            observed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    drop(watcher);
    std::fs::remove_dir_all(path).unwrap();
    assert!(
        observed,
        "IN_OPEN must cause evacuation even without a matching window title"
    );
}
