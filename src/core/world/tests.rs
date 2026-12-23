use super::*;
#[test]
fn atomic_population_state_restores_folders_and_missing_paths_fall_back() {
    let base = std::env::temp_dir().join(format!(
        "deskzoo-state-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let desktop = base.join("Desktop");
    let folder = desktop.join("Folder");
    let state_path = base.join("state/state.json");
    fs::create_dir_all(&folder).unwrap();
    let make_world = || {
        World::new(
            serde_json::from_str(include_str!("../../../assets/config.json")).unwrap(),
            serde_json::from_str(include_str!("../../../assets/species.json")).unwrap(),
            desktop.clone(),
            Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 700,
            },
        )
        .unwrap()
    };
    let mut original = make_world();
    original.set_containers(vec![folder.clone()]);
    World::move_to_with_home(
        &mut original.fish[0],
        &folder,
        &original.pools,
        &desktop,
        None,
    );
    original.fish[0].screen_x = 150.0;
    original.fish[0].screen_y = 100.0;
    assert!(original.save_state_if_changed(&state_path).unwrap());
    assert!(!original.save_state_if_changed(&state_path).unwrap());
    original.fish[0].screen_x += 1.0;
    assert!(original.save_state_if_changed(&state_path).unwrap());
    assert!(!original.save_state_if_changed(&state_path).unwrap());
    original.fish[0].screen_x = 150.0;
    assert!(original.save_state_if_changed(&state_path).unwrap());
    original.record_app_usage("Code", usage::unix_time());
    assert!(original.save_state_if_changed(&state_path).unwrap());
    assert!(!state_path.with_extension("json.tmp").exists());
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&state_path).unwrap()).unwrap();
    assert_eq!(
        saved["fish"][0]["current_container"],
        folder.to_str().unwrap()
    );
    assert!(saved["fish"][0]["screen_x"].is_number());
    assert!(saved["visit_score"]["app:code"]["score"].is_number());
    assert!(saved["last_visited_unix_secs"]["app:code"].is_u64());
    let mut unscanned = make_world();
    assert!(unscanned.restore_state(&state_path).unwrap());
    assert_eq!(unscanned.fish[0].current_container, desktop);
    let mut restored = make_world();
    restored.set_containers(vec![folder.clone()]);
    assert!(restored.restore_state(&state_path).unwrap());
    assert!(restored.visit_score["app:code"].at(usage::unix_time()) > 0.0);
    assert!(restored.last_visited_unix_secs.contains_key("app:code"));
    assert_eq!(restored.fish[0].current_container, folder);
    assert_eq!(restored.fish[0].depth, 1);
    assert!(restored.fish[0].dormant);
    let window = WindowPool {
        window_id: 42,
        target_path: folder.clone(),
        bounds: Rect {
            x: 100,
            y: 80,
            w: 400,
            h: 300,
        },
        is_minimized: false,
    };
    restored.sync_pools(vec![window.clone()], restored.pools[0].bounds);
    restored.advance_offscreen(0., 12, &mut rand::rngs::mock::StepRng::new(0, 0));
    assert!(!restored.fish[0].dormant);
    assert_eq!(restored.fish[0].owner_window_id, 42);
    assert!(window
        .bounds
        .contains(restored.fish[0].screen_x, restored.fish[0].screen_y));
    assert_eq!(restored.fish[0].screen_x, 150.0);
    assert_eq!(restored.fish[0].screen_y, 100.0);
    fs::remove_dir_all(&folder).unwrap();
    let mut missing = make_world();
    assert!(missing.restore_state(&state_path).unwrap());
    assert_eq!(missing.fish[0].current_container, desktop);
    assert_eq!(missing.fish[0].depth, 0);
    assert!(missing.save_state_if_changed(&state_path).unwrap());
    let mut positioned = make_world();
    positioned.fish[0].screen_x = 250.0;
    positioned.fish[0].screen_y = 180.0;
    positioned.save_state(&state_path).unwrap();
    let mut resumed = make_world();
    assert!(resumed.restore_state(&state_path).unwrap());
    assert_eq!(resumed.fish[0].screen_x, 250.0);
    assert_eq!(resumed.fish[0].screen_y, 180.0);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn missing_startup_containers_keep_every_saved_fish() {
    let path = std::env::temp_dir().join(format!(
        "deskzoo-missing-containers-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut saved = world();
    let identities: Vec<_> = saved
        .fish
        .iter()
        .map(|fish| (fish.id, fish.species_id))
        .collect();
    for fish in &mut saved.fish {
        fish.current_container = PathBuf::from(format!("/Desktop/missing-{}", fish.id));
        fish.depth = 1;
    }
    saved.save_state(&path).unwrap();
    let mut restored = world();
    restored.set_containers(Vec::new());
    assert!(restored.restore_state(&path).unwrap());
    assert_eq!(restored.fish.len(), identities.len());
    assert_eq!(
        restored
            .fish
            .iter()
            .map(|fish| (fish.id, fish.species_id))
            .collect::<Vec<_>>(),
        identities
    );
    assert!(restored.fish.iter().all(|fish| {
        fish.current_container == Path::new("/Desktop")
            && fish.depth == 0
            && fish.owner_window_id == 0
            && !fish.dormant
            && fish.screen_x.is_finite()
            && fish.screen_y.is_finite()
    }));
    fs::remove_file(path).unwrap();
}
#[test]
fn dormant_off_desktop_fish_ascend_through_real_parents_one_at_a_time() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(2);
    let home = PathBuf::from("/home/test");
    let projects = home.join("projects");
    let sub = projects.join("sub");
    w.set_virtual_home(Some(home.clone()));
    w.set_containers(vec![projects.clone(), sub.clone()]);
    for fish in &mut w.fish {
        World::move_to_with_home(fish, &sub, &w.pools, Path::new("/Desktop"), Some(&home));
        assert_eq!(fish.depth, 3);
        fish.decision_timer = 0.0;
        fish.dwell_timer = 300.0;
    }
    let mut rng = StepRng::new(0, 0);
    w.advance_offscreen(10., 12, &mut rng);
    assert!(w.fish.iter().all(|fish| fish.current_container == sub));
    w.fish[0].decision_timer = 300.0;
    w.advance_offscreen(0.1, 12, &mut rng);
    assert_eq!(w.fish[0].current_container, projects);
    assert_eq!(w.fish[0].depth, 2);
    assert_eq!(w.fish[1].current_container, sub);
    w.fish[0].transition_cooldown = 0.0;
    w.advance_offscreen(10.0, 12, &mut rng);
    assert_eq!(w.fish[0].current_container, home);
    assert_eq!(w.fish[0].depth, 1);
    w.set_virtual_home(None);
    w.fish[0].transition_cooldown = 0.0;
    w.advance_offscreen(0.0, 12, &mut rng);
    assert_eq!(w.fish[0].current_container, home);
    w.set_virtual_home(Some(home.clone()));
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: w.pools[0].bounds,
        is_desktop: false,
    }]);
    let hidden_position = (w.fish[0].screen_x, w.fish[0].screen_y);
    w.fish[0].transition_cooldown = 0.0;
    w.advance_offscreen(10.0, 12, &mut rng);
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop"));
    assert_eq!(w.fish[0].depth, 0);
    assert!(w.fish[0].dormant);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), hidden_position);
    w.sync_visibility(&[]);
    w.advance_offscreen(0., 12, &mut rng);
    let icon = w.portals[&0]
        .iter()
        .find(|portal| portal.target == home)
        .unwrap()
        .bounds
        .center();
    assert!((w.fish[0].screen_x - icon.0).hypot(w.fish[0].screen_y - icon.1) > 18.);
}
#[test]
fn desktop_wake_scatters_all_fish_across_work_area_away_from_home() {
    use rand::{rngs::StdRng, SeedableRng};
    let mut w = world();
    let home = PathBuf::from("/home/test");
    w.set_virtual_home(Some(home.clone()));
    w.set_desktop_work_rect(Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 650,
    });
    let icon = w.portals[&0]
        .iter()
        .find(|portal| portal.target == home)
        .unwrap()
        .bounds;
    for fish in &mut w.fish {
        (fish.screen_x, fish.screen_y) = icon.center();
        fish.last_portal = Some(home.clone());
    }
    let screen = w.pools[0].bounds;
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: screen,
        is_desktop: false,
    }]);
    let mut rng = StdRng::seed_from_u64(84);
    w.advance_offscreen(10., 12, &mut rng);
    assert!(w.fish.iter().all(|fish| fish.dormant));
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: Rect { w: 900, ..screen },
        is_desktop: false,
    }]);
    w.advance_offscreen(0., 12, &mut rng);
    assert_eq!(w.desktop_unseen_duration, 0.);
    let swim = w.desktop_swim_rect();
    assert!(w.fish.iter().all(|fish| fish.depth == 0
        && !fish.dormant
        && swim.contains(fish.screen_x, fish.screen_y)
        && !covers(icon, fish.screen_x, fish.screen_y)
        && fish.vx.hypot(fish.vy) > 0.));
    assert!(w.fish.iter().any(|fish| fish.screen_x < 300.));
    assert!(w.fish.iter().any(|fish| fish.screen_x > 700.));
    assert!(w.fish.iter().any(|fish| fish.screen_y < 200.));
    assert!(w.fish.iter().any(|fish| fish.screen_y > 450.));
}
#[test]
fn desktop_swim_reaches_top_and_sides_but_stops_at_taskbar() {
    let mut w = quiet_world();
    w.fish.truncate(1);
    w.set_desktop_work_rect(Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 650,
    });
    assert_eq!(
        w.desktop_swim_rect(),
        Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 650
        }
    );
    let fish = &mut w.fish[0];
    fish.screen_x = 500.;
    fish.screen_y = 649.;
    fish.vx = 0.;
    fish.vy = 50.;
    fish.habitat_goal = HabitatGoal::Stay;
    w.step(0.2, 12, (-1000., -1000.));
    assert!(w.fish[0].screen_y <= 650.);
    assert!(w.fish[0].vy <= 0.);
    w.food.push(Food {
        id: 0,
        x: 500.,
        y: 660.,
        vx: 0.,
        vy: 0.,
        container_path: w.pools[0].target_path.clone(),
        owner_window_id: None,
        age: 0.,
    });
    w.advance_food(0.);
    assert_eq!(w.food[0].y, 647.);
}
#[test]
fn visits_decay_and_raise_folder_and_window_posteriors() {
    let mut world = world();
    let frequent = PathBuf::from("/Desktop/frequent");
    let ordinary = PathBuf::from("/Desktop/ordinary");
    world.set_containers(vec![frequent.clone(), ordinary.clone()]);
    let now = usage::unix_time();
    world.record_folder_usage(&ordinary, now - 3600);
    for offset in 0..5 {
        world.record_folder_usage(&frequent, now - 4 + offset);
    }
    let model = world.migration_model();
    let evidence = vec![
        (model.path_key(&ordinary), 100.0, 0),
        (model.path_key(&frequent), 100.0, 0),
    ];
    let ordinary_score = model.scores[&evidence[0].0].at(now);
    let frequent_score = model.scores[&evidence[1].0].at(now);
    assert!(frequent_score > ordinary_score);
    assert!(
        (VisitScore {
            score: 1.0,
            updated_at: now - 86400
        }
        .at(now)
            - 0.95)
            .abs()
            < 1e-6
    );
    assert_eq!(model.select(&evidence, 0.5), Some(1));
    assert_eq!(
        model.select(
            &[
                (evidence[0].0.clone(), 100.0, MAX_CONTAINER_CAPACITY),
                evidence[1].clone()
            ],
            0.0
        ),
        Some(1)
    );

    world.sync_pools(
        vec![WindowPool {
            window_id: 9,
            target_path: "/Desktop".into(),
            bounds: Rect {
                x: 200,
                y: 100,
                w: 300,
                h: 300,
            },
            is_minimized: false,
        }],
        world.pools[0].bounds,
    );
    world.set_window_classes(HashMap::from([(9, "code".into())]));
    world.record_app_usage("code", now);
    let model = world.migration_model();
    assert!(model
        .scores
        .contains_key(&model.window_key(&world.pools[1])));
}

#[test]
fn folder_aliases_share_a_habitat_and_focus_keeps_residents() {
    let mut world = world();
    let first = PathBuf::from("/Desktop/Folder");
    let shortcut = PathBuf::from("/Desktop/Folder.desktop");
    world.set_containers(vec![first.clone(), shortcut.clone()]);
    world.set_folder_identities(HashMap::from([
        (first.clone(), "folder:/home/user/Folder".into()),
        (shortcut.clone(), "folder:/home/user/Folder".into()),
    ]));
    assert_eq!(world.folder_id(&first), world.folder_id(&shortcut));
    assert!(world.portals[&0]
        .iter()
        .all(|portal| portal.target == first));
    world.fish[0].current_container = shortcut;
    world.fish[0].depth = 1;
    world.normalize_fish_aliases();
    assert_eq!(world.fish[0].current_container, first);
    let bounds = Rect {
        x: 100,
        y: 100,
        w: 400,
        h: 300,
    };
    world.sync_pools(
        vec![WindowPool {
            window_id: 9,
            target_path: PathBuf::from("/home/user/Folder"),
            bounds,
            is_minimized: false,
        }],
        world.pools[0].bounds,
    );
    assert_eq!(world.pools[1].target_path, first);
    world.fish[0].owner_window_id = 9;
    world.fish[0].dormant = false;
    world.set_active_interaction(Some(0), (500.0, 500.0));
    assert_eq!(world.fish[0].current_container, first);
    assert_eq!(world.fish[0].owner_window_id, 9);
}

#[test]
fn active_hour_boundaries_schedule_immediate_re_evaluation() {
    use rand::rngs::mock::StepRng;
    let mut world = world();
    let species_id = world.fish[0].species_id;
    let species = world
        .species
        .iter_mut()
        .find(|species| species.id == species_id)
        .unwrap();
    species.active_start_hour = 9;
    species.active_end_hour = 17;
    world.fish.truncate(1);
    world.activity_initialized = true;
    world.fish[0].was_active = false;
    world.fish[0].decision_timer = 0.0;
    world.fish[0].dwell_timer = 100.0;
    assert!(
        world
            .schedule_bayesian_decisions(0.1, 9, &mut StepRng::new(0, 0))
            .due[0]
    );
    assert!((world.fish[0].decision_timer - 0.1).abs() < 1e-5);
    world.fish[0].dwell_timer = 100.0;
    assert!(
        world
            .schedule_bayesian_decisions(0.1, 17, &mut StepRng::new(0, 0))
            .due[0]
    );
    world.fish[0].decision_timer = 299.9;
    assert!(
        world
            .schedule_bayesian_decisions(0.2, 17, &mut StepRng::new(0, 0))
            .due[0]
    );
    world.fish[0].dwell_timer = 0.1;
    assert!(
        world
            .schedule_bayesian_decisions(0.2, 17, &mut StepRng::new(0, 0))
            .due[0]
    );
}

#[test]
fn startup_uses_twelve_second_decisions_then_five_minutes() {
    use rand::rngs::mock::StepRng;
    let mut world = world();
    world.fish.truncate(1);
    world.startup_elapsed = 0.0;
    world.activity_initialized = true;
    let species_id = world.fish[0].species_id;
    let species = world
        .species
        .iter_mut()
        .find(|species| species.id == species_id)
        .unwrap();
    species.active_start_hour = 9;
    species.active_end_hour = 17;
    let fish = &mut world.fish[0];
    fish.was_active = false;
    fish.decision_timer = 0.0;
    fish.dwell_timer = 400.0;
    let mut rng = StepRng::new(0, 0);
    assert!(!world.schedule_bayesian_decisions(11.9, 23, &mut rng).due[0]);
    assert!(world.schedule_bayesian_decisions(0.2, 23, &mut rng).due[0]);
    world.startup_elapsed = 59.7;
    world.fish[0].decision_timer = 11.9;
    assert!(world.schedule_bayesian_decisions(0.2, 23, &mut rng).due[0]);
    assert!(!world.schedule_bayesian_decisions(0.2, 23, &mut rng).due[0]);
    assert!(!world.schedule_bayesian_decisions(12.0, 23, &mut rng).due[0]);
    world.fish[0].decision_timer = 299.9;
    assert!(world.schedule_bayesian_decisions(0.2, 23, &mut rng).due[0]);
    assert!(world.startup_elapsed >= STARTUP_WARMUP);
}

#[test]
fn expired_folder_dwell_selects_local_children_outside_active_hours() {
    use rand::rngs::mock::StepRng;
    let mut world = world();
    world.fish.truncate(1);
    let parent = PathBuf::from("/Desktop/parent");
    let child = parent.join("child");
    world.set_containers(vec![parent.clone(), child.clone()]);
    world.activity_initialized = true;
    let species_id = world.fish[0].species_id;
    let species = world
        .species
        .iter_mut()
        .find(|species| species.id == species_id)
        .unwrap();
    species.active_start_hour = 9;
    species.active_end_hour = 17;
    let fish = &mut world.fish[0];
    fish.current_container = parent;
    fish.depth = 1;
    fish.owner_window_id = u64::MAX;
    fish.dormant = true;
    fish.was_active = false;
    fish.dwell_timer = 0.0;
    let schedule = world.schedule_bayesian_decisions(0.1, 23, &mut StepRng::new(0, 0));
    assert!(schedule.due[0] && schedule.local[0]);
    let model = world.migration_model();
    let evidence = vec![(model.path_key(&child), 0.0, model.path_count(&child))];
    let entries = (0..10_000)
        .filter(|index| model.select_local_folder(&evidence, (*index as f32 + 0.5) / 10_000.0) == 2)
        .count();
    assert!((2_500..=3_500).contains(&entries));
}

#[test]
fn root_path_app_window_can_select_free_desktop() {
    use rand::rngs::mock::StepRng;
    let mut world = world();
    world.fish.truncate(1);
    let root = world.pools[0].target_path.clone();
    let app = WindowPool {
        window_id: 9,
        target_path: root.clone(),
        bounds: Rect {
            x: 100,
            y: 100,
            w: 400,
            h: 300,
        },
        is_minimized: false,
    };
    world.sync_pools(vec![app.clone()], world.pools[0].bounds);
    world.visibility.insert(9, vec![app.bounds]);
    let fish = &mut world.fish[0];
    fish.owner_window_id = 9;
    fish.current_container = root;
    fish.depth = 1;
    fish.screen_x = 200.0;
    fish.screen_y = 200.0;
    fish.dormant = false;
    fish.decision_timer = circadian::HABITAT_DECISION_INTERVAL;
    fish.dwell_timer = 300.0;
    assert!(!world.fish_visible_regions(&world.fish[0]).is_empty());
    world.step_with_rng(0.1, 12, (0.0, 0.0), &mut StepRng::new(0, 0));
    assert_eq!(world.fish[0].owner_window_id, 0);
    assert_eq!(world.fish[0].depth, 0);
}

#[test]
fn open_window_gateway_uses_posterior_and_keeps_a_chosen_target() {
    let pools = vec![
        WindowPool {
            window_id: 1,
            target_path: "/Desktop/ordinary".into(),
            bounds: Rect {
                x: 100,
                y: 100,
                w: 100,
                h: 100,
            },
            is_minimized: false,
        },
        WindowPool {
            window_id: 2,
            target_path: "/Desktop/frequent".into(),
            bounds: Rect {
                x: 240,
                y: 100,
                w: 100,
                h: 100,
            },
            is_minimized: false,
        },
    ];
    let visibility = HashMap::from([
        (
            0,
            vec![Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 700,
            }],
        ),
        (1, vec![pools[0].bounds]),
        (2, vec![pools[1].bounds]),
    ]);
    let mut model = world().migration_model();
    let frequent = model.window_key(&pools[1]);
    model.scores.insert(
        frequent.clone(),
        VisitScore {
            score: 9.0,
            updated_at: model.now,
        },
    );
    model.last.insert(frequent, model.now as u64);
    assert_eq!(
        open_window_gateway((220.0, 150.0), &pools, &visibility, &model, None, 0.0)
            .unwrap()
            .0
            .window_id,
        1
    );
    assert_eq!(
        open_window_gateway((220.0, 150.0), &pools, &visibility, &model, None, 0.5)
            .unwrap()
            .0
            .window_id,
        2
    );
    assert_eq!(
        open_window_gateway((220.0, 150.0), &pools, &visibility, &model, Some(1), 0.5)
            .unwrap()
            .0
            .window_id,
        1
    );
}

#[test]
fn visible_portal_selection_uses_posterior_and_keeps_a_chosen_target() {
    let portals = vec![
        Portal {
            target: "/Desktop/ordinary".into(),
            bounds: Rect {
                x: 100,
                y: 100,
                w: 40,
                h: 40,
            },
        },
        Portal {
            target: "/Desktop/frequent".into(),
            bounds: Rect {
                x: 260,
                y: 100,
                w: 40,
                h: 40,
            },
        },
    ];
    let regions = [Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 700,
    }];
    let mut model = world().migration_model();
    let frequent = model.path_key(&portals[1].target);
    model.scores.insert(
        frequent.clone(),
        VisitScore {
            score: 9.0,
            updated_at: model.now,
        },
    );
    model.last.insert(frequent, model.now as u64);
    let select = |selected: Option<&Path>, roll| {
        choose_visible_portal(&portals, &regions, (200.0, 120.0), &model, selected, roll)
            .unwrap()
            .target
            .clone()
    };
    assert_eq!(select(None, 0.0), portals[0].target);
    assert_eq!(select(None, 0.5), portals[1].target);
    assert_eq!(select(Some(&portals[0].target), 0.5), portals[0].target);
}

#[test]
fn desktop_folders_and_app_windows_share_one_posterior() {
    let portal = Portal {
        target: "/Desktop/ordinary".into(),
        bounds: Rect {
            x: 130,
            y: 130,
            w: 40,
            h: 40,
        },
    };
    let pool = WindowPool {
        window_id: 9,
        target_path: "/Desktop".into(),
        bounds: Rect {
            x: 300,
            y: 100,
            w: 100,
            h: 100,
        },
        is_minimized: false,
    };
    let visibility = HashMap::from([
        (
            0,
            vec![Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 700,
            }],
        ),
        (9, vec![pool.bounds]),
    ]);
    let mut model = world().migration_model();
    model.window_classes.insert(9, "code".into());
    model.scores.insert(
        "app:code".into(),
        VisitScore {
            score: 10.0,
            updated_at: model.now,
        },
    );
    model.last.insert("app:code".into(), model.now as u64);
    let select = |model: &MigrationModel, roll| {
        choose_desktop_destination(
            (225.0, 150.0),
            std::slice::from_ref(&portal),
            std::slice::from_ref(&pool),
            &visibility,
            model,
            None,
            None,
            false,
            true,
            roll,
        )
    };
    assert!(matches!(
        select(&model, 0.11),
        DesktopDestination::Portal(_)
    ));
    assert!(matches!(
        select(&model, 0.5),
        DesktopDestination::Window(..)
    ));
    let distant = WindowPool {
        window_id: 10,
        target_path: "/Desktop".into(),
        bounds: Rect {
            x: 700,
            y: 100,
            w: 100,
            h: 100,
        },
        is_minimized: false,
    };
    let mut distant_visibility = visibility.clone();
    distant_visibility.insert(10, vec![distant.bounds]);
    assert!(open_window_gateway(
        (225.0, 150.0),
        std::slice::from_ref(&distant),
        &distant_visibility,
        &model,
        None,
        0.5
    )
    .is_some());
    model.window_populations.insert(9, MAX_CONTAINER_CAPACITY);
    assert!(matches!(select(&model, 0.9), DesktopDestination::Portal(_)));
}

#[test]
fn crowded_container_keeps_the_five_minute_clock() {
    let mut w = world();
    let folder = PathBuf::from("/Desktop/crowded");
    for fish in w.fish.iter_mut().take(24) {
        fish.current_container = folder.clone();
        fish.depth = 1;
        fish.dormant = true;
        fish.decision_timer = 0.;
    }
    w.step(1., 12, (-1000., -1000.));
    assert!((w.fish[0].decision_timer - 1.).abs() < 0.001);
    assert!((w.fish[24].decision_timer - 1.).abs() < 0.001);
}

#[test]
fn home_spills_into_visible_children_over_repeated_five_minute_periods() {
    use rand::{rngs::StdRng, SeedableRng};

    let mut w = world();
    assert_eq!(w.fish.len(), 75);
    let home = PathBuf::from("/home/test");
    let children: Vec<_> = [
        "projects",
        "Documents",
        "Downloads",
        "Pictures",
        "Videos",
        "Unity",
        "notes.txt",
        ".cache",
    ]
    .into_iter()
    .map(|name| home.join(name))
    .collect();
    w.set_virtual_home(Some(home.clone()));
    w.set_preferred_folders(&[home.join("projects")], &[home.join("Videos")]);
    w.set_containers(children.clone());
    assert!(has_visible_child(&home, &w.containers));
    for fish in &mut w.fish {
        fish.current_container = home.clone();
        fish.depth = 1;
        fish.owner_window_id = u64::MAX;
        fish.dormant = true;
        fish.decision_timer = fish.id as f32 * 4.0;
        fish.dwell_timer = 360.0;
    }
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: w.pools[0].bounds,
        is_desktop: false,
    }]);
    let mut rng = StdRng::seed_from_u64(42);
    w.advance_offscreen(10., 23, &mut rng);
    for period in 0..4 {
        let hour = if period % 2 == 0 { 23 } else { 12 };
        for _ in 0..300 {
            w.advance_offscreen(1., hour, &mut rng);
        }
        let in_home = w
            .fish
            .iter()
            .filter(|fish| fish.current_container == home)
            .count();
        assert!(
            in_home < w.fish.len() / 2,
            "Home held {in_home} fish after period {period}"
        );
        assert!(w
            .fish
            .iter()
            .all(|fish| fish.current_container != children[7]));
    }
    let bounds = Rect {
        x: 100,
        y: 100,
        w: 600,
        h: 400,
    };
    w.sync_pools(
        vec![WindowPool {
            window_id: 77,
            target_path: home.clone(),
            bounds,
            is_minimized: false,
        }],
        w.pools[0].bounds,
    );
    assert!(w.portals[&77]
        .iter()
        .any(|portal| portal.target == home.join("notes.txt")));
    assert!(w.portals[&77]
        .iter()
        .all(|portal| portal.target != home.join(".cache")));
}
fn world() -> World {
    let mut world = World::new(
        serde_json::from_str(include_str!("../../../assets/config.json")).unwrap(),
        serde_json::from_str(include_str!("../../../assets/species.json")).unwrap(),
        "/Desktop".into(),
        Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 700,
        },
    )
    .unwrap();
    for fish in &mut world.fish {
        fish.decision_timer = 0.;
        fish.habitat_goal = HabitatGoal::Stay;
    }
    world.startup_elapsed = STARTUP_WARMUP;
    world
}
#[test]
fn predator_population_is_capped_at_two() {
    let world = world();
    let count = world
        .fish
        .iter()
        .filter(|fish| {
            world.species.iter().any(|species| {
                species.id == fish.species_id
                    && species.behavior == BehaviorArchetype::PatrolPredator
            })
        })
        .count();
    assert_eq!(count, 2);
}
fn quiet_world() -> World {
    let mut w = world();
    for f in &mut w.fish[1..] {
        f.dormant = true;
    }
    w
}

#[test]
fn fully_covered_desktop_sleeps_and_scattered_fish_wake_on_exposure() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(1);
    let screen = w.pools[0].bounds;
    let ding = ScreenWindow {
        window_id: 98,
        bounds: screen,
        is_desktop: true,
    };
    let cover = ScreenWindow {
        window_id: 99,
        bounds: screen,
        is_desktop: false,
    };
    w.sync_visibility(&[ding.clone()]);
    w.advance_offscreen(20., 12, &mut StepRng::new(0, 0));
    assert_eq!(w.desktop_unseen_duration, 0.);
    w.sync_visibility(&[ding.clone(), cover.clone()]);
    assert!(w.visible_regions(0).is_empty());
    assert!(!w.needs_active_frame());
    w.advance_offscreen(9.9, 12, &mut StepRng::new(0, 0));
    assert!(!w.fish[0].dormant);
    w.sync_visibility(&[
        ding.clone(),
        ScreenWindow {
            bounds: Rect {
                w: screen.w - 1,
                ..screen
            },
            ..cover.clone()
        },
    ]);
    w.advance_offscreen(0.1, 12, &mut StepRng::new(0, 0));
    assert_eq!(w.desktop_unseen_duration, 0.);
    assert!(w.needs_active_frame());
    w.sync_visibility(&[ding.clone(), cover]);
    w.advance_offscreen(9.9, 12, &mut StepRng::new(0, 0));
    assert!(!w.fish[0].dormant);
    let old_position = (w.fish[0].screen_x, w.fish[0].screen_y);
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
    assert!(!w.needs_active_frame());
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), old_position);
    let decision_timer = w.fish[0].decision_timer;
    w.step_with_rng(0.5, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert!((w.fish[0].decision_timer - decision_timer - 0.5).abs() < 1e-6);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), old_position);
    w.sync_visibility(&[ding]);
    w.advance_offscreen(0., 12, &mut StepRng::new(0, 0));
    assert_eq!(w.desktop_unseen_duration, 0.);
    assert!(!w.fish[0].dormant);
    assert!(w.needs_active_frame());
    assert_ne!((w.fish[0].screen_x, w.fish[0].screen_y), old_position);
    assert!(w
        .visible_regions(0)
        .iter()
        .any(|&region| { covers(region, w.fish[0].screen_x, w.fish[0].screen_y) }));
    assert!(w.fish[0].vx.hypot(w.fish[0].vy) > 0.);
}

#[test]
fn hidden_desktop_uses_the_periodic_posterior_to_enter_a_folder() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(1);
    let file = PathBuf::from("/Desktop/note.txt");
    w.set_containers(vec![file.clone()]);
    w.config.base_dive_probability = 1.;
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: w.pools[0].bounds,
        is_desktop: false,
    }]);
    w.advance_offscreen(10., 23, &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
    w.fish[0].decision_timer = 299.9;
    w.advance_offscreen(0.1, 23, &mut StepRng::new(u64::MAX, 0));
    assert_eq!(w.fish[0].depth, 0);
    w.advance_offscreen(3.0, 23, &mut StepRng::new(u64::MAX, 0));
    assert_eq!(w.fish[0].current_container, file);
    assert_eq!(w.fish[0].depth, 1);
    assert!(w.fish[0].dormant);
}

#[test]
fn desktop_script_samples_from_folder_posterior() {
    let mut world = world();
    let ordinary = PathBuf::from("/Desktop/ordinary");
    let frequent = PathBuf::from("/Desktop/frequent");
    world.set_containers(vec![ordinary.clone(), frequent.clone()]);
    let now = usage::unix_time();
    for offset in 0..5 {
        world.record_folder_usage(&frequent, now - 4 + offset);
    }
    let model = world.migration_model();
    let targets = [ordinary.clone(), frequent.clone()];
    let evidence: Vec<_> = targets
        .iter()
        .map(|target| {
            (
                model.path_key(target),
                model.path_distance((0.0, 0.0), target),
                model.path_count(target),
            )
        })
        .collect();
    let mut selections = [0, 0, 0];
    for index in 0..1000 {
        let selected = model.select_habitat(&evidence, false, (index as f32 + 0.5) / 1000.0);
        selections[selected] += 1;
    }
    assert!(selections[2] > selections[1]);
    assert!((selections[0] as i32 - 100).abs() <= 1);
}

#[test]
fn desktop_closed_portals_include_icons_home_and_preferred_folders() {
    let mut w = world();
    let home = PathBuf::from("/home/test");
    let bookmark = home.join("Projects");
    let starred = home.join("StarredFolder");
    w.set_virtual_home(Some(home.clone()));
    w.set_preferred_folders(&[bookmark.clone()], &[starred.clone()]);
    w.set_containers(vec!["/Desktop/HoCa".into(), "/Desktop/note.txt".into()]);
    let targets = w.desktop_closed_portals();
    for path in [
        Path::new("/Desktop/HoCa"),
        Path::new("/Desktop/note.txt"),
        home.as_path(),
        bookmark.as_path(),
        starred.as_path(),
    ] {
        assert!(targets.iter().any(|target| target == path));
    }
    assert_eq!(targets.len(), 5);
    assert_eq!(w.portals[&0].len(), 3);
}

#[test]
fn hidden_desktop_fish_migrate_at_the_five_minute_cadence() {
    use rand::{rngs::StdRng, SeedableRng};
    let mut w = world();
    w.fish.truncate(50);
    let bookmark = PathBuf::from("/home/test/Projects");
    let starred = PathBuf::from("/home/test/StarredFolder");
    w.set_virtual_home(Some(PathBuf::from("/home/test")));
    w.set_preferred_folders(&[bookmark], &[starred]);
    w.set_containers(vec!["/Desktop/HoCa".into(), "/Desktop/note.txt".into()]);
    let targets = w.desktop_closed_portals();
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: w.pools[0].bounds,
        is_desktop: false,
    }]);
    let mut rng = StdRng::seed_from_u64(42);
    w.advance_offscreen(10., 23, &mut rng);
    w.advance_offscreen(300., 23, &mut rng);
    let migrated: Vec<_> = w.fish.iter().filter(|fish| fish.depth >= 1).collect();
    assert!(migrated.len() >= 5, "migrated {} fish", migrated.len());
    assert!(migrated
        .iter()
        .all(|fish| targets.contains(&fish.current_container)));
}

#[test]
fn visible_desktop_fish_can_reach_an_edge_file_portal() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(1);
    let file = PathBuf::from("/Desktop/note.txt");
    w.set_containers(vec![file.clone()]);
    w.set_desktop_icon_positions(HashMap::from([(file.clone(), (980, 300))]));
    w.config.base_dive_probability = 1.;
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = (900., 300.);
    (fish.vx, fish.vy) = (0., 0.);
    fish.habitat_goal = HabitatGoal::DiveToChild;
    for _ in 0..60 {
        w.step_with_rng(0.05, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
        if w.fish[0].depth > 0 {
            break;
        }
    }
    assert_eq!(w.fish[0].current_container, file);
}

#[test]
fn desktop_icon_dive_uses_a_forty_eight_pixel_contact_radius() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(1);
    let folder = PathBuf::from("/Desktop/HoCa");
    w.set_containers(vec![folder.clone()]);
    w.set_desktop_icon_positions(HashMap::from([(folder.clone(), (400, 300))]));
    w.config.base_dive_probability = 1.;
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = (447., 300.);
    (fish.vx, fish.vy) = (0., 0.);
    fish.habitat_goal = HabitatGoal::DiveToChild;
    w.step_with_rng(0.05, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, folder);
}

#[test]
fn desktop_fish_crosses_an_open_folder_border_without_rendering_in_another_pool() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(1);
    w.set_containers(vec!["/Desktop/HoCa".into(), "/Desktop/Other".into()]);
    let folder = pool(10, "/Desktop/HoCa", 100);
    let other = pool(11, "/Desktop/Other", 500);
    w.sync_pools(vec![folder.clone(), other.clone()], w.pools[0].bounds);
    w.sync_visibility(&[
        ScreenWindow {
            window_id: 10,
            bounds: folder.bounds,
            is_desktop: false,
        },
        ScreenWindow {
            window_id: 11,
            bounds: other.bounds,
            is_desktop: false,
        },
    ]);
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = (90., 250.);
    (fish.vx, fish.vy) = (30., 0.);
    fish.habitat_goal = HabitatGoal::DiveToChild;
    fish.transition_cooldown = 0.;
    w.config.base_dive_probability = 0.;
    for _ in 0..100 {
        w.step_with_rng(0.05, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
        if w.fish[0].depth > 0 {
            break;
        }
    }
    assert_eq!(w.fish[0].current_container, folder.target_path);
    assert_eq!(w.fish[0].owner_window_id, folder.window_id);
    assert_eq!(w.fish[0].depth, 1);
    assert!(folder
        .bounds
        .contains(w.fish[0].screen_x, w.fish[0].screen_y));
    assert!(w.fish_visible_regions(&w.fish[0]).iter().all(|region| {
        intersection(*region, other.bounds).is_none()
            && intersection(*region, folder.bounds) == Some(*region)
    }));
    w.fish[0].owner_window_id = other.window_id;
    assert!(w.fish_visible_regions(&w.fish[0]).is_empty());
    w.advance_offscreen(0., 12, &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
}

#[test]
fn covered_folder_sleeps_after_ten_seconds_and_rehydrates_when_exposed() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(2);
    let path = Path::new("/Desktop/covered");
    w.set_containers(vec![path.to_path_buf()]);
    let folder = pool(10, "/Desktop/covered", 100);
    World::move_to(&mut w.fish[0], path, &w.pools, Path::new("/Desktop"));
    w.sync_pools(vec![folder.clone()], w.pools[0].bounds);
    w.sync_visibility(&[
        ScreenWindow {
            window_id: 10,
            bounds: folder.bounds,
            is_desktop: false,
        },
        ScreenWindow {
            window_id: 99,
            bounds: folder.bounds,
            is_desktop: false,
        },
    ]);
    assert!(w.visible_regions(10).is_empty());
    w.advance_offscreen(9.9, 12, &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
    let old_position = (w.fish[0].screen_x, w.fish[0].screen_y);
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), old_position);
    assert!(!w.fish[1].dormant);
    w.sync_visibility(&[ScreenWindow {
        window_id: 10,
        bounds: folder.bounds,
        is_desktop: false,
    }]);
    w.advance_offscreen(0., 12, &mut StepRng::new(0, 0));
    assert_eq!(w.offscreen[path].unseen_duration, 0.);
    assert!(!w.fish[0].dormant);
    assert_eq!(w.fish[0].owner_window_id, 10);
    assert!(w.fish[0].screen_x >= (folder.bounds.x + 12) as f32);
    assert!(w.fish[0].screen_y >= (folder.bounds.y + 12) as f32);
    assert!(folder
        .bounds
        .contains(w.fish[0].screen_x, w.fish[0].screen_y));
    assert!(w.fish[0].vx.hypot(w.fish[0].vy) > 0.);
}

#[test]
fn pointer_avoidance_and_feeding_follow_only_the_focused_surface() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.fish.truncate(2);
    let folder = pool(10, "/Desktop/folder", 100);
    w.sync_pools(vec![folder], w.pools[0].bounds);
    World::move_to(
        &mut w.fish[1],
        Path::new("/Desktop/folder"),
        &w.pools,
        Path::new("/Desktop"),
    );
    (w.fish[0].screen_x, w.fish[0].screen_y) = (200., 200.);
    (w.fish[1].screen_x, w.fish[1].screen_y) = (200., 200.);
    w.set_active_interaction(Some(10), (200., 200.));
    assert_eq!(
        w.active_interaction_target,
        Some(InteractionTarget::FocusedWindow(10))
    );
    w.step_with_rng(0., 12, (200., 200.), &mut StepRng::new(0, 0));
    assert_ne!(w.fish[0].state, FishState::FleeCursor);
    assert_eq!(w.fish[1].state, FishState::FleeCursor);
    w.handle_click(200., 200., 1000);
    w.handle_click(200., 200., 1200);
    assert_eq!(w.food.len(), 3);
    assert!(w.food.iter().all(|food| food.owner_window_id == Some(10)));
    w.set_active_interaction(Some(99), (500., 500.));
    assert_eq!(w.active_interaction_target, None);
    assert!(!w.feeding_mode);
    w.handle_click(500., 500., 1300);
    assert_eq!(w.food.len(), 3);
    (w.fish[0].screen_x, w.fish[0].screen_y) = (500., 500.);
    w.set_active_interaction(None, (500., 500.));
    w.step_with_rng(0., 12, (500., 500.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].state, FishState::FleeCursor);
    assert_ne!(w.fish[1].state, FishState::FleeCursor);
    let before = w.food.len();
    w.handle_click(500., 500., 1400);
    w.handle_click(500., 500., 1600);
    assert_eq!(w.food.len(), before + 3);
    assert_eq!(w.food.last().unwrap().owner_window_id, None);
}

fn pool(id: u64, path: &str, x: i32) -> WindowPool {
    WindowPool {
        window_id: id,
        target_path: path.into(),
        bounds: Rect {
            x,
            y: 100,
            w: 300,
            h: 300,
        },
        is_minimized: false,
    }
}

#[test]
fn shrinking_a_folder_ejects_trimmed_fish_without_moving_their_screen_position() {
    let mut w = world();
    w.fish.truncate(2);
    let folder = pool(10, "/Desktop/HoCa", 100);
    w.sync_pools(vec![folder.clone()], w.pools[0].bounds);
    for fish in &mut w.fish {
        fish.current_container = folder.target_path.clone();
        fish.depth = 1;
        fish.owner_window_id = folder.window_id;
        fish.dormant = false;
        fish.state = FishState::SwimIdle;
    }
    (w.fish[0].screen_x, w.fish[0].screen_y) = (350., 250.);
    (w.fish[1].screen_x, w.fish[1].screen_y) = (150., 250.);
    (w.fish[0].vx, w.fish[0].vy) = (10., 0.);
    let mut smaller = folder.clone();
    smaller.bounds.w = 200;
    w.sync_pools(vec![smaller], w.pools[0].bounds);
    assert_eq!(w.fish[0].current_container, w.pools[0].target_path);
    assert_eq!(w.fish[0].depth, 0);
    assert_eq!(w.fish[0].owner_window_id, 0);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), (350., 250.));
    assert_eq!(w.fish[0].state, FishState::Evacuate);
    assert!(w.fish[0].vx > 0.);
    assert_eq!(w.fish[1].current_container, folder.target_path);
    assert_eq!(w.fish[1].owner_window_id, folder.window_id);
    assert_eq!((w.fish[1].screen_x, w.fish[1].screen_y), (150., 250.));
}

#[test]
fn shrinking_a_nested_folder_ejects_into_its_open_parent() {
    let mut w = world();
    w.fish.truncate(1);
    let parent = WindowPool {
        window_id: 10,
        target_path: "/Desktop/a".into(),
        bounds: Rect {
            x: 100,
            y: 100,
            w: 600,
            h: 500,
        },
        is_minimized: false,
    };
    let child = WindowPool {
        window_id: 11,
        target_path: "/Desktop/a/b".into(),
        bounds: Rect {
            x: 300,
            y: 200,
            w: 300,
            h: 300,
        },
        is_minimized: false,
    };
    w.sync_pools(vec![parent.clone(), child.clone()], w.pools[0].bounds);
    let fish = &mut w.fish[0];
    fish.current_container = child.target_path.clone();
    fish.depth = 2;
    fish.owner_window_id = child.window_id;
    fish.dormant = false;
    (fish.screen_x, fish.screen_y) = (550., 300.);
    let mut smaller = child;
    smaller.bounds.w = 200;
    w.sync_pools(vec![parent.clone(), smaller], w.pools[0].bounds);
    assert_eq!(w.fish[0].current_container, parent.target_path);
    assert_eq!(w.fish[0].depth, 1);
    assert_eq!(w.fish[0].owner_window_id, parent.window_id);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), (550., 300.));
    assert!(w.fish[0].vx > 0.);
}

#[test]
fn shrinking_a_nested_folder_with_no_open_parent_keeps_the_fish_dormant() {
    let mut w = world();
    w.fish.truncate(1);
    let child = pool(11, "/Desktop/a/b", 300);
    w.sync_pools(vec![child.clone()], w.pools[0].bounds);
    let fish = &mut w.fish[0];
    fish.current_container = child.target_path.clone();
    fish.depth = 2;
    fish.owner_window_id = child.window_id;
    fish.dormant = false;
    (fish.screen_x, fish.screen_y) = (550., 250.);
    let mut smaller = child;
    smaller.bounds.w = 200;
    w.sync_pools(vec![smaller], w.pools[0].bounds);
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop/a"));
    assert_eq!(w.fish[0].depth, 1);
    assert_eq!(w.fish[0].owner_window_id, u64::MAX);
    assert!(w.fish[0].dormant);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), (550., 250.));
}

#[test]
fn dragging_the_left_border_inward_ejects_without_translating_the_fish() {
    let mut w = world();
    w.fish.truncate(1);
    let folder = pool(10, "/Desktop/HoCa", 100);
    w.sync_pools(vec![folder.clone()], w.pools[0].bounds);
    let fish = &mut w.fish[0];
    fish.current_container = folder.target_path.clone();
    fish.depth = 1;
    fish.owner_window_id = folder.window_id;
    fish.dormant = false;
    (fish.screen_x, fish.screen_y) = (120., 250.);
    let mut smaller = folder;
    smaller.bounds.x = 150;
    smaller.bounds.w = 250;
    w.sync_pools(vec![smaller], w.pools[0].bounds);
    assert_eq!(w.fish[0].depth, 0);
    assert_eq!((w.fish[0].screen_x, w.fish[0].screen_y), (120., 250.));
    assert!(w.fish[0].vx < 0.);
}

#[test]
fn portal_layout_and_probability_are_deterministic() {
    let mut w = quiet_world();
    w.set_containers(vec![
        "/Desktop/z".into(),
        "/Desktop/a".into(),
        "/Desktop/a/b/c/d/e".into(),
    ]);
    let first = w.portals[&0].clone();
    assert_eq!(first[0].target, Path::new("/Desktop/a"));
    assert_eq!(first.len(), 2);
    w.set_containers(vec!["/Desktop/a".into(), "/Desktop/z".into()]);
    assert_eq!(w.portals[&0], first);
    for d in 0..=4 {
        assert!((encounter_probability(0.4, d, true) - 0.4 * 0.85_f32.powi(d as i32)).abs() < 1e-6);
        assert!(
            (encounter_probability(0.4, d, false) - 0.8 * 0.85_f32.powi(d as i32)).abs() < 1e-6
        );
    }
    assert_eq!(encounter_probability(0.8, 0, false), 1.);
}

#[test]
fn gio_positions_move_desktop_portals_and_fallback_stays_in_left_column() {
    let mut w = quiet_world();
    let folder = PathBuf::from("/Desktop/HoCa");
    let other = PathBuf::from("/Desktop/Other");
    w.set_containers(vec![other.clone(), folder.clone()]);
    w.set_desktop_icon_positions(HashMap::from([(folder.clone(), (420, 250))]));
    assert_eq!(
        w.portals[&0][0].bounds,
        Rect {
            x: 378,
            y: 208,
            w: 84,
            h: 84
        }
    );
    assert_eq!(
        w.portals[&0][1].bounds,
        Rect {
            x: 6,
            y: 106,
            w: 84,
            h: 84
        }
    );
    w.set_desktop_icon_positions(HashMap::from([(folder, (700, 500))]));
    assert_eq!(
        w.portals[&0][0].bounds,
        Rect {
            x: 658,
            y: 458,
            w: 84,
            h: 84
        }
    );
}

#[test]
fn overlapping_probability_is_scaled_by_elapsed_time() {
    assert_eq!(dive_probability_for_dt(0.4, 0, true, 0.), 0.);
    assert!((dive_probability_for_dt(0.4, 0, true, 1.) - 0.4).abs() < 1e-6);
    let frame = dive_probability_for_dt(0.4, 0, true, 1. / 30.);
    assert!((1. - (1. - frame).powi(30) - 0.4).abs() < 1e-5);
    assert!((dive_probability_for_dt(0.4, 1, false, 1.) - 0.68).abs() < 1e-6);
}

#[test]
fn periodic_and_boundary_decisions_select_desktop_or_folder() {
    use rand::rngs::mock::StepRng;
    let mut w = quiet_world();
    w.set_containers(vec!["/Desktop/folder".into()]);
    w.config.base_dive_probability = 0.0;
    let species_id = w.fish[0].species_id;
    let species = w
        .species
        .iter_mut()
        .find(|species| species.id == species_id)
        .unwrap();
    species.active_start_hour = 9;
    species.active_end_hour = 17;
    w.activity_initialized = true;
    let center = w.portals[&0][0].bounds.center();
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = center;
    fish.vx = 0.0;
    fish.vy = 0.0;
    fish.was_active = true;
    fish.decision_timer = 299.8;
    fish.dwell_timer = 300.0;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].habitat_goal, HabitatGoal::Stay);
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].habitat_goal, HabitatGoal::Stay);
    assert_eq!(w.fish[0].decision_timer, 0.0);
    w.fish[0].decision_delay = Some(0.0);
    w.step_with_rng(0.1, 23, (-1000., -1000.), &mut StepRng::new(u64::MAX, 0));
    assert_eq!(w.fish[0].habitat_goal, HabitatGoal::DiveToChild);
    assert_eq!(
        w.portal_targets.get(&w.fish[0].id),
        Some(&PathBuf::from("/Desktop/folder"))
    );
}

#[test]
fn background_clicks_feed_and_icon_or_app_click_resets_mode() {
    let mut w = quiet_world();
    w.set_containers(vec!["/Desktop/icon".into()]);
    w.set_active_interaction(None, (500., 500.));
    let start = Instant::now();
    w.handle_click_at(500., 500., start);
    assert_eq!(w.food.len(), 1);
    assert!(!w.feeding_mode);
    w.handle_click_at(505., 505., start + Duration::from_millis(300));
    assert!(w.feeding_mode);
    assert_eq!(w.food.len(), 3);
    assert!(w
        .food
        .iter()
        .all(|food| { (35.0..=185.0).contains(&food.vx.hypot(food.vy)) }));
    w.handle_click_at(550., 550., start + Duration::from_millis(400));
    assert_eq!(w.food.len(), 6);
    w.handle_click_at(48., 48., start + Duration::from_millis(500));
    assert!(!w.feeding_mode);
    assert_eq!(w.food.len(), 6);
    w.handle_click_at(500., 500., start + Duration::from_millis(600));
    w.handle_click_at(500., 500., start + Duration::from_millis(1001));
    assert!(!w.feeding_mode);
    w.handle_click_at(500., 500., start + Duration::from_millis(1200));
    assert!(w.feeding_mode);
    w.sync_visibility(&[ScreenWindow {
        window_id: 99,
        bounds: Rect {
            x: 450,
            y: 450,
            w: 100,
            h: 100,
        },
        is_desktop: false,
    }]);
    w.set_active_interaction(None, (500., 500.));
    w.handle_click_at(500., 500., start + Duration::from_millis(1300));
    assert!(!w.feeding_mode);
    w.sync_visibility(&[]);
    w.set_active_interaction(None, (500., 500.));
    w.handle_click_at(500., 500., start + Duration::from_millis(1400));
    w.handle_click_at(500., 500., start + Duration::from_millis(1600));
    assert!(w.feeding_mode);
    w.advance_feeding(1.9);
    assert!(!w.feeding_mode);
    assert_eq!(w.feeding_timeout, 0.);
}

#[test]
fn slow_and_rapid_clicks_scale_from_one_to_five_pellets() {
    let mut world = quiet_world();
    world.set_active_interaction(None, (500., 500.));
    let start = Instant::now();
    for (index, expected) in [1, 3, 6, 10, 15, 20].into_iter().enumerate() {
        world.handle_click_at(
            500.,
            500.,
            start + Duration::from_millis(index as u64 * 200),
        );
        assert_eq!(world.food.len(), expected);
    }
    world.handle_click_at(500., 500., start + Duration::from_millis(1351));
    assert_eq!(world.food.len(), 21);
    assert!(!world.feeding_mode);
}

#[test]
fn food_cap_evicts_oldest_and_pellets_expire_after_120_seconds() {
    let mut world = quiet_world();
    world.fish.clear();
    for _ in 0..105 {
        world.feed(500., 500.);
    }
    assert_eq!(world.food.len(), MAX_FOOD_PELLETS);
    assert_eq!(world.food.first().unwrap().id, 5);
    assert_eq!(world.food.last().unwrap().id, 104);
    world.food[0].age = 119.99;
    world.step_with_rng(
        0.02,
        12,
        (-1000., -1000.),
        &mut rand::rngs::mock::StepRng::new(0, 0),
    );
    assert_eq!(world.food.len(), 99);
    assert_eq!(world.food.first().unwrap().id, 6);
}

#[test]
fn file_manager_background_clicks_exclude_known_item_portals() {
    let mut w = quiet_world();
    w.set_containers(vec![
        "/Desktop/folder".into(),
        "/Desktop/folder/item".into(),
    ]);
    let manager = pool(10, "/Desktop/folder", 100);
    w.sync_pools(vec![manager], w.pools[0].bounds);
    assert_eq!(w.background_pool(300., 300.), Some(10));
    let icon = w.portals[&10][0].bounds.center();
    assert_eq!(w.background_pool(icon.0, icon.1), None);
    w.set_active_interaction(Some(10), (300., 300.));
    w.handle_click(300., 300., 1000);
    w.handle_click(300., 300., 1200);
    assert_eq!(w.food.len(), 3);
    assert!(w.food.iter().all(|food| food.owner_window_id == Some(10)));
    w.handle_click(icon.0, icon.1, 1300);
    assert!(!w.feeding_mode);
    assert_eq!(w.food.len(), 3);
}

#[test]
fn folder_food_tracks_its_window_and_stops_at_the_edge_or_close() {
    let mut w = quiet_world();
    let mut folder = pool(10, "/Desktop/folder", 100);
    w.sync_pools(vec![folder.clone()], w.pools[0].bounds);
    w.feed(150., 200.);
    w.feed(50., 50.);
    assert_eq!(w.food[0].container_path, Path::new("/Desktop/folder"));
    assert_eq!(w.food[0].owner_window_id, Some(10));
    assert_eq!(w.food[1].container_path, Path::new("/Desktop"));
    assert_eq!(w.food[1].owner_window_id, None);
    let old_x = w.food[0].x;
    folder.bounds.x += 50;
    w.sync_pools(vec![folder.clone()], w.pools[0].bounds);
    assert_eq!(w.food[0].x, old_x + 50.);
    w.food[0].y = (folder.bounds.y + folder.bounds.h - 1) as f32;
    w.food[0].vy = 100.;
    w.step_with_rng(
        0.1,
        12,
        (-1000., -1000.),
        &mut rand::rngs::mock::StepRng::new(0, 0),
    );
    assert!(w.food.iter().any(|food| {
        food.owner_window_id == Some(10)
            && food.y <= (folder.bounds.y + folder.bounds.h) as f32 - 3.
            && food.vy == 0.
    }));
    w.feed(200., 200.);
    assert!(w.food.iter().any(|food| food.owner_window_id == Some(10)));
    w.sync_pools(vec![], w.pools[0].bounds);
    assert!(w.food.iter().all(|food| food.owner_window_id.is_none()));
}

#[test]
fn fish_cannot_eat_food_from_another_container_at_the_same_position() {
    let mut w = quiet_world();
    w.sync_pools(vec![pool(10, "/Desktop/folder", 100)], w.pools[0].bounds);
    w.feed(150., 200.);
    (w.fish[0].screen_x, w.fish[0].screen_y) = (150., 200.);
    w.step_with_rng(
        0.,
        12,
        (-1000., -1000.),
        &mut rand::rngs::mock::StepRng::new(0, 0),
    );
    assert_eq!(w.food.len(), 1);
    w.fish[0].owner_window_id = 10;
    w.fish[0].current_container = "/Desktop/folder".into();
    w.fish[0].depth = 1;
    w.step_with_rng(
        0.,
        12,
        (-1000., -1000.),
        &mut rand::rngs::mock::StepRng::new(0, 0),
    );
    assert!(w.food.is_empty());
}

#[test]
fn virtual_home_portal_wakes_dives_and_exits_to_desktop() {
    use rand::rngs::mock::StepRng;
    let mut w = quiet_world();
    let home = PathBuf::from("/home/test");
    let child = home.join("Projects");
    w.set_virtual_home(Some(home.clone()));
    w.set_containers(vec![child.clone()]);
    assert_eq!(w.portals[&0][0].target, home);
    assert_eq!(w.portals[&0][0].bounds.center(), (48., 48.));
    w.set_desktop_icon_positions(HashMap::from([(home.clone(), (400, 300))]));
    assert_eq!(w.portals[&0][0].bounds.center(), (400., 300.));
    for fish in &mut w.fish[1..] {
        fish.dormant = true;
    }
    w.config.base_dive_probability = 1.;
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = (400., 300.);
    fish.vx = 0.;
    fish.vy = 0.;
    fish.habitat_goal = HabitatGoal::DiveToChild;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, home);
    assert_eq!(w.fish[0].depth, 1);
    assert!(w.fish[0].dormant);
    w.fish[0].transition_cooldown = 0.;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, home);
    let pool = WindowPool {
        window_id: 42,
        target_path: home.clone(),
        bounds: Rect {
            x: 100,
            y: 100,
            w: 500,
            h: 400,
        },
        is_minimized: false,
    };
    w.sync_pools(vec![pool.clone()], w.pools[0].bounds);
    assert_eq!(w.fish[0].owner_window_id, 42);
    assert!(!w.fish[0].dormant);
    assert_eq!(w.portals[&42][0].target, child);
    let center = w.portals[&42][0].bounds.center();
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = center;
    fish.transition_cooldown = 0.;
    fish.vx = 0.;
    fish.vy = 0.;
    fish.habitat_goal = HabitatGoal::DiveToChild;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, child);
    assert_eq!(w.fish[0].depth, 2);
    World::move_to_with_home(
        &mut w.fish[0],
        &home,
        &w.pools,
        Path::new("/Desktop"),
        Some(&home),
    );
    let fish = &mut w.fish[0];
    (fish.screen_x, fish.screen_y) = (pool.bounds.x as f32 + 12., pool.bounds.y as f32 + 12.);
    fish.transition_cooldown = 0.;
    fish.vx = 0.;
    fish.vy = 0.;
    fish.habitat_goal = HabitatGoal::AscendToDesktop;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop"));
    assert_eq!(w.fish[0].depth, 0);
}

#[test]
fn a_real_closed_folder_attracts_a_nearby_desktop_fish() {
    let root = std::env::temp_dir().join(format!("deskzoo-attraction-{}", std::process::id()));
    let folder = root.join("HoCa");
    std::fs::create_dir_all(&folder).unwrap();
    let config: Config = serde_json::from_str(include_str!("../../../assets/config.json")).unwrap();
    let species: Vec<Species> =
        serde_json::from_str(include_str!("../../../assets/species.json")).unwrap();
    let mut w = World::new(
        config,
        species,
        root.clone(),
        Rect {
            x: 0,
            y: 0,
            w: 1000,
            h: 700,
        },
    )
    .unwrap();
    w.set_containers(vec![folder.clone()]);
    w.set_desktop_icon_positions(HashMap::from([(folder, (400, 300))]));
    for f in &mut w.fish[1..] {
        f.dormant = true;
    }
    let f = &mut w.fish[0];
    f.screen_x = 300.;
    f.screen_y = 300.;
    f.vx = 0.;
    f.vy = 0.;
    f.decision_timer = 0.;
    f.habitat_goal = HabitatGoal::DiveToChild;
    w.config.base_dive_probability = 0.;
    w.step_with_rng(
        0.1,
        12,
        (-1000., -1000.),
        &mut rand::rngs::mock::StepRng::new(0, 0),
    );
    assert!(w.fish[0].vx > 0.);
    assert_eq!(w.fish[0].current_container, root);
    let mut entered = false;
    for _ in 0..40 {
        w.step_with_rng(
            0.1,
            12,
            (-1000., -1000.),
            &mut rand::rngs::mock::StepRng::new(0, 0),
        );
        entered |= w.portals[&0][0]
            .bounds
            .contains(w.fish[0].screen_x, w.fish[0].screen_y);
    }
    assert!(
        entered,
        "attraction must carry a fish through the icon hitbox"
    );
    std::fs::remove_dir_all(w.pools[0].target_path.clone()).unwrap();
}

#[test]
fn active_fish_retries_while_overlapping_a_portal() {
    use rand::rngs::mock::StepRng;
    let mut w = quiet_world();
    w.set_containers(vec!["/Desktop/folder".into()]);
    let position = w.portals[&0][0].bounds.center();
    (w.fish[0].screen_x, w.fish[0].screen_y) = position;
    w.fish[0].habitat_goal = HabitatGoal::DiveToChild;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(u64::MAX, 0));
    assert_eq!(w.fish[0].depth, 0);
    w.config.base_dive_probability = 1.;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop/folder"));
    assert_eq!(w.fish[0].depth, 1);
    assert!(w.fish[0].dormant);
    assert_eq!(w.fish.len(), w.config.total_fish);
}

#[test]
fn folder_wakeup_minimize_reopen_and_nested_portals_preserve_population() {
    use rand::rngs::mock::StepRng;
    let mut w = quiet_world();
    w.set_containers(vec!["/Desktop/a".into(), "/Desktop/a/b".into()]);
    World::move_to(
        &mut w.fish[0],
        Path::new("/Desktop/a"),
        &w.pools,
        Path::new("/Desktop"),
    );
    let mut a = pool(10, "/Desktop/a", 100);
    w.sync_pools(vec![a.clone()], w.pools[0].bounds);
    assert!(!w.fish[0].dormant);
    assert!(a.bounds.contains(w.fish[0].screen_x, w.fish[0].screen_y));
    a.is_minimized = true;
    w.sync_pools(vec![a.clone()], w.pools[0].bounds);
    assert!(w.fish[0].dormant);
    w.advance_offscreen(10., 12, &mut StepRng::new(0, 0));
    assert!(w.fish[0].dormant);
    assert_eq!(w.fish[0].current_container, a.target_path);
    a.is_minimized = false;
    w.sync_pools(vec![a.clone()], w.pools[0].bounds);
    w.advance_offscreen(0., 12, &mut StepRng::new(0, 0));
    assert!(!w.fish[0].dormant);
    let child = w.portals[&10][0].bounds.center();
    (w.fish[0].screen_x, w.fish[0].screen_y) = child;
    w.fish[0].transition_cooldown = 0.;
    w.fish[0].habitat_goal = HabitatGoal::DiveToChild;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop/a/b"));
    assert_eq!(w.fish[0].depth, 2);
    assert!(w.fish[0].dormant);
    let b = pool(11, "/Desktop/a/b", 600);
    w.sync_pools(vec![a.clone(), b.clone()], w.pools[0].bounds);
    w.advance_offscreen(0., 12, &mut StepRng::new(0, 0));
    w.fish[0].screen_x = (b.bounds.x + 12) as f32;
    w.fish[0].screen_y = (b.bounds.y + 12) as f32;
    w.fish[0].transition_cooldown = 0.;
    w.fish[0].habitat_goal = HabitatGoal::AscendToDesktop;
    w.step_with_rng(0., 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].depth, 1);
    assert_eq!(w.fish[0].owner_window_id, 10);
    w.sync_pools(vec![], w.pools[0].bounds);
    assert!(w.fish[0].dormant);
    assert_eq!(w.fish.len(), w.config.total_fish);
}

#[test]
fn file_evacuation_moves_exactly_one_level_even_if_parent_is_closed() {
    let mut w = quiet_world();
    w.set_containers(vec!["/Desktop/a".into(), "/Desktop/a/file.txt".into()]);
    for f in &mut w.fish[..3] {
        World::move_to(
            f,
            Path::new("/Desktop/a/file.txt"),
            &w.pools,
            Path::new("/Desktop"),
        );
    }
    w.opened(Path::new("/Desktop/a/file.txt"));
    for f in &w.fish[..3] {
        assert_eq!(f.current_container, Path::new("/Desktop/a"));
        assert_eq!(f.depth, 1);
        assert!(f.dormant);
        assert_eq!(f.state, FishState::Evacuate);
        assert!(f.vx.hypot(f.vy) > 100.);
    }
    let a = pool(10, "/Desktop/a", 100);
    w.sync_pools(vec![a.clone()], w.pools[0].bounds);
    for f in &w.fish[..3] {
        assert!(!f.dormant);
        assert!(a.bounds.contains(f.screen_x, f.screen_y));
    }
    assert_eq!(w.fish.len(), w.config.total_fish);
    for (id, f) in w.fish.iter().enumerate() {
        assert_eq!(f.id, id);
    }
}

#[test]
fn overlapping_chain_transfers_ownership_and_splits_without_changing_counts() {
    let mut w = world();
    let a = pool(10, "/Desktop/a", 0);
    let b = pool(11, "/Desktop/b", 200);
    let mut c = pool(12, "/Desktop/c", 400);
    w.sync_pools(vec![a.clone(), b.clone(), c.clone()], w.pools[0].bounds);
    for (i, f) in w.fish.iter_mut().enumerate() {
        f.owner_window_id = 10;
        f.depth = 1;
        f.current_container = a.target_path.clone();
        f.screen_x = if i % 2 == 0 { 50. } else { 550. };
        f.screen_y = 200.;
        transfer_owner(f, &w.pools, Path::new("/Desktop"));
    }
    let before: Vec<_> = w.fish.iter().map(|f| f.owner_window_id).collect();
    assert!(before.contains(&10));
    assert!(before.contains(&12));
    c.bounds.x = 700;
    w.sync_pools(vec![a, b, c], w.pools[0].bounds);
    for f in &mut w.fish {
        transfer_owner(f, &w.pools, Path::new("/Desktop"));
    }
    assert_eq!(
        w.fish.iter().map(|f| f.owner_window_id).collect::<Vec<_>>(),
        before
    );
}

#[test]
fn occlusion_blocks_desktop_and_only_higher_windows_block_pools() {
    let mut w = world();
    let pool = WindowPool {
        window_id: 10,
        target_path: "/Desktop/folder".into(),
        bounds: Rect {
            x: 100,
            y: 136,
            w: 400,
            h: 264,
        },
        is_minimized: false,
    };
    w.sync_pools(vec![pool.clone()], w.pools[0].bounds);
    let desktop = ScreenWindow {
        window_id: 1,
        bounds: w.pools[0].bounds,
        is_desktop: true,
    };
    let folder = ScreenWindow {
        window_id: 10,
        bounds: Rect {
            x: 100,
            y: 100,
            w: 400,
            h: 300,
        },
        is_desktop: false,
    };
    let editor = ScreenWindow {
        window_id: 20,
        bounds: Rect {
            x: 300,
            y: 100,
            w: 300,
            h: 300,
        },
        is_desktop: false,
    };
    w.sync_visibility(&[desktop.clone(), folder.clone(), editor.clone()]);
    assert!(w
        .visible_regions(0)
        .iter()
        .all(|r| !r.overlaps(&editor.bounds) && !r.overlaps(&folder.bounds)));
    assert_eq!(
        w.visible_regions(10),
        &[Rect {
            x: 100,
            y: 136,
            w: 200,
            h: 264
        }]
    );
    w.feed(350., 200.); // Covered by the editor.
    w.feed(150., 120.); // File manager toolbar.
    assert!(w.food.is_empty());
    w.feed(150., 200.);
    assert_eq!(w.food.last().unwrap().owner_window_id, Some(10));
    w.feed(50., 50.);
    assert_eq!(w.food.last().unwrap().owner_window_id, None);
    w.sync_visibility(&[desktop, editor, folder]);
    assert_eq!(w.visible_regions(10), &[pool.bounds]);
    w.feed(350., 200.);
    assert_eq!(w.food.last().unwrap().owner_window_id, Some(10));
    // Hiding/minimizing the manager removes it from the visible snapshot.
    w.sync_pools(vec![], w.pools[0].bounds);
    w.sync_visibility(&[]);
    assert!(w.visible_regions(10).is_empty());
    w.feed(150., 200.);
    assert_eq!(w.food.last().unwrap().owner_window_id, None);
}

#[test]
fn visibility_preserves_only_exposed_tanks_and_depth_zero_stays_on_wallpaper() {
    let mut w = world();
    let pane = Rect {
        x: 100,
        y: 136,
        w: 300,
        h: 200,
    };
    w.sync_pools(
        vec![WindowPool {
            window_id: 10,
            target_path: "/Desktop/folder".into(),
            bounds: pane,
            is_minimized: false,
        }],
        w.pools[0].bounds,
    );
    let lower_app = ScreenWindow {
        window_id: 20,
        bounds: Rect {
            x: 50,
            y: 50,
            w: 400,
            h: 400,
        },
        is_desktop: false,
    };
    let manager = ScreenWindow {
        window_id: 10,
        bounds: Rect {
            x: 100,
            y: 100,
            w: 300,
            h: 236,
        },
        is_desktop: false,
    };
    let upper_app = ScreenWindow {
        window_id: 30,
        bounds: Rect {
            x: 250,
            y: 100,
            w: 200,
            h: 300,
        },
        is_desktop: false,
    };
    w.sync_visibility(&[lower_app, manager, upper_app]);
    assert!(!w.visible_regions(10).iter().any(|&r| covers(r, 300., 200.)));
    assert!(!w.visible_regions(10).iter().any(|&r| covers(r, 150., 110.)));
    assert!(w.visible_regions(10).iter().any(|&r| covers(r, 150., 200.)));
    assert!(w.visible_regions(0).iter().any(|&r| covers(r, 10., 10.)));
    w.fish[0].owner_window_id = 0;
    w.fish[0].depth = 0;
    assert!(!w
        .fish_visible_regions(&w.fish[0])
        .iter()
        .any(|&r| covers(r, 150., 200.)));
    w.fish[0].owner_window_id = 10;
    w.fish[0].depth = 1;
    w.fish[0].current_container = "/Desktop/folder".into();
    w.fish[0].dormant = false;
    assert!(w
        .fish_visible_regions(&w.fish[0])
        .iter()
        .any(|&r| covers(r, 150., 200.)));
}

#[test]
fn rectangle_subtraction_preserves_only_exposed_pixels() {
    let base = Rect {
        x: 0,
        y: 0,
        w: 10,
        h: 10,
    };
    let cover = Rect {
        x: 3,
        y: 2,
        w: 4,
        h: 5,
    };
    let regions = subtract(vec![base], cover);
    assert_eq!(regions.iter().map(|r| r.w * r.h).sum::<i32>(), 80);
    for x in 0..10 {
        for y in 0..10 {
            let count = regions
                .iter()
                .filter(|&&r| covers(r, x as f32, y as f32))
                .count();
            assert_eq!(count, usize::from(!covers(cover, x as f32, y as f32)));
        }
    }
    assert!(subtract(vec![base], base).is_empty());
}

#[test]
fn overlap_and_split() {
    let mut w = world();
    let a = WindowPool {
        window_id: 1,
        target_path: "/Desktop/a".into(),
        bounds: Rect {
            x: 0,
            y: 0,
            w: 300,
            h: 300,
        },
        is_minimized: false,
    };
    let mut b = WindowPool {
        window_id: 2,
        target_path: "/Desktop/b".into(),
        bounds: Rect {
            x: 200,
            y: 0,
            w: 300,
            h: 300,
        },
        is_minimized: false,
    };
    w.sync_pools(vec![a.clone(), b.clone()], w.pools[0].bounds);
    let f = &mut w.fish[0];
    f.owner_window_id = 1;
    f.screen_x = 290.;
    f.screen_y = 100.;
    transfer_owner(f, &w.pools, Path::new("/Desktop"));
    assert_eq!(f.owner_window_id, 2);
    b.bounds.x = 600;
    w.sync_pools(vec![a, b], w.pools[0].bounds);
    assert_eq!(w.fish[0].owner_window_id, 2);
    assert_eq!(w.fish[0].screen_x, 690.);
    transfer_owner(&mut w.fish[0], &w.pools, Path::new("/Desktop"));
    assert_eq!(w.fish[0].owner_window_id, 2);
}
#[test]
fn persistent_and_contained() {
    let mut w = world();
    let count = w.fish.len();
    for _ in 0..100 {
        w.step(1. / 30., 12, (-1000., -1000.));
    }
    assert_eq!(w.fish.len(), count);
    for (id, f) in w.fish.iter().enumerate() {
        assert_eq!(f.id, id);
        assert!(w.pools[0].bounds.contains(f.screen_x, f.screen_y));
    }
}
#[test]
fn evacuation_and_feeding() {
    let mut w = world();
    w.fish[0].current_container = "/Desktop/file".into();
    w.fish[0].dormant = true;
    w.fish[0].depth = 1;
    w.opened(Path::new("/Desktop/file"));
    assert!(!w.fish[0].dormant);
    assert_eq!(w.fish[0].state, FishState::Evacuate);
    assert_eq!(w.fish[0].depth, 0);
    w.feed(w.fish[0].screen_x, w.fish[0].screen_y);
    w.step(0., 12, (-1000., -1000.));
    assert!(w.food.is_empty());
}
#[test]
fn closed_folder_wakes_and_deleted_tree_evacuates() {
    let mut w = world();
    let folder = PathBuf::from("/Desktop/a/b");
    World::move_to(&mut w.fish[0], &folder, &w.pools, Path::new("/Desktop"));
    assert!(w.fish[0].dormant);
    let pool = WindowPool {
        window_id: 9,
        target_path: folder,
        bounds: Rect {
            x: 100,
            y: 100,
            w: 300,
            h: 300,
        },
        is_minimized: false,
    };
    w.sync_pools(vec![pool], w.pools[0].bounds);
    assert!(!w.fish[0].dormant);
    assert_eq!(w.fish[0].owner_window_id, 9);
    w.removed(Path::new("/Desktop/a"));
    assert_eq!(w.fish[0].current_container, Path::new("/Desktop"));
    assert_eq!(w.fish[0].owner_window_id, 0);
    assert!(!w.fish[0].dormant);
}
#[test]
fn active_dormant_fish_ascends_without_duplication() {
    use rand::rngs::mock::StepRng;
    let mut w = world();
    w.set_containers(vec!["/Desktop/a".into(), "/Desktop/a/b".into()]);
    World::move_to(
        &mut w.fish[0],
        Path::new("/Desktop/a/b"),
        &w.pools,
        Path::new("/Desktop"),
    );
    let child = Path::new("/Desktop/a/b");
    w.offscreen.get_mut(child).unwrap().unseen_duration = OFFSCREEN_TIMEOUT;
    w.fish[0].decision_timer = circadian::HABITAT_DECISION_INTERVAL - 0.05;
    w.fish[0].dwell_timer = 300.0;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].depth, 1);
    assert!(w.fish[0].dormant);
    let parent = Path::new("/Desktop/a");
    w.offscreen.get_mut(parent).unwrap().unseen_duration = OFFSCREEN_TIMEOUT;
    w.fish[0].transition_cooldown = 0.0;
    w.step_with_rng(0.1, 12, (-1000., -1000.), &mut StepRng::new(0, 0));
    assert_eq!(w.fish[0].depth, 0);
    assert!(!w.fish[0].dormant);
    assert_eq!(w.fish.len(), w.config.total_fish);
}

#[test]
fn resting_cats_stand_still_on_the_floor() {
    let species: Vec<Species> =
        serde_json::from_str(include_str!("../../../assets/themes/pets.json")).unwrap();
    let mut config: Config =
        serde_json::from_str(include_str!("../../../assets/config.json")).unwrap();
    config.total_fish = 40;
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let mut world = World::new(config, species, "/Desktop".into(), bounds).unwrap();
    let mut resting = false;
    for _ in 0..3000 {
        world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
        resting |= world.fish.iter().any(|f| f.vx == 0.0 && f.vy == 0.0);
    }
    assert!(resting);
}

#[test]
fn a_fresh_install_runs_with_no_animals() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.clear();
    app.validate().unwrap();
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 800,
        h: 600,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    world.step(0.1, 12, (0.0, 0.0));
    assert!(world.fish.is_empty());
}

#[test]
fn an_empty_saved_config_stays_empty_after_reload() {
    let path = std::env::temp_dir().join(format!("deskzoo-empty-{}.json", std::process::id()));
    let _ = fs::remove_file(&path);
    for _ in 0..2 {
        let config = crate::core::config::load_or_create(&path).unwrap();
        assert!(config.species.is_empty());
    }
    let _ = fs::remove_file(path);
}

#[test]
fn image_cat_fallback_has_every_pose() {
    use crate::core::pixel::{pose, Pose};
    let seen: Vec<Pose> = (0..30).map(|t| pose(0, t as f32)).collect();
    assert_eq!(seen.iter().filter(|p| **p == Pose::Walk).count(), 18);
    assert_eq!(seen.iter().filter(|p| **p == Pose::Sit).count(), 5);
    assert_eq!(seen.iter().filter(|p| **p == Pose::Sleep).count(), 7);
}

#[test]
fn renaming_or_cloning_an_image_pet_keeps_its_sprite_folder() {
    let mut app: crate::core::config::AppConfig = Default::default();
    let pet = &mut app.species[0];
    pet.pet = Some("duck".into());
    pet.name = "Vịt Bơ".into();
    let json = serde_json::to_string(&app).unwrap();
    let loaded: crate::core::config::AppConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.species[0].pet_key(), "duck");
    assert_eq!(loaded.species[0].to_runtime(0).pet_key(), "duck");
    let (_, species, _) = loaded.runtime();
    assert_eq!(species[0].pet_key(), "duck");
    // Entries without a link still resolve by name.
    assert_eq!(loaded.species[1].pet_key(), loaded.species[1].name);
}

#[test]
fn sitting_pets_ignore_food_and_walking_pets_do_not() {
    use crate::core::{pack, types::FishState};
    let root = std::env::temp_dir().join(format!("deskzoo-rest-{}", std::process::id()));
    let dir = root.join("pets/rest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&dir).unwrap();
    let mut sheet = png::Encoder::new(std::fs::File::create(dir.join("sheet.png")).unwrap(), 4, 4);
    sheet.set_color(png::ColorType::Rgba);
    sheet.set_depth(png::BitDepth::Eight);
    sheet
        .write_header()
        .unwrap()
        .write_image_data(&[255; 64])
        .unwrap();
    let manifest = |moving: bool| {
        format!(
            r#"{{"frame":[2,2],"actions":{{"only":{{"row":0,"frames":1,"moving":{moving},"seconds":1000}}}}}}"#
        )
    };
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].pet = Some("rest".into());
    pack::set_directory(root.join("pets"));
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 500,
    };
    let mut results = Vec::new();
    for moving in [false, true] {
        std::fs::write(dir.join("pet.json"), manifest(moving)).unwrap();
        pack::set_directory(root.join("pets")); // drop the 3 s cache
        let (config, species, counts) = app.runtime();
        let mut world =
            World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
        world.fish.truncate(1);
        world.food.push(Food {
            id: 1,
            x: 250.0,
            y: 476.0,
            vx: 0.0,
            vy: 0.0,
            container_path: "/Desktop".into(),
            owner_window_id: None,
            age: 0.0,
        });
        world.fish[0].screen_x = 100.0;
        let start = world.fish[0].screen_x;
        for _ in 0..120 {
            world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
        }
        results.push(((world.fish[0].screen_x - start).abs(), world.fish[0].state));
    }
    assert!(results[0].0 < 1.0, "sitting pet moved {}", results[0].0);
    assert_ne!(results[0].1, FishState::Evacuate);
    assert!(results[1].0 > 20.0, "walking pet should go to the food");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn walkers_start_spread_over_the_whole_screen() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 30;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1600,
        h: 900,
    };
    let world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let xs: Vec<f32> = world.fish.iter().map(|f| f.screen_x).collect();
    let spread =
        xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 800.0, "walkers clumped: spread {spread}");
    let ys: Vec<f32> = world.fish.iter().map(|f| f.screen_y).collect();
    let height =
        ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
    assert!(
        height > 400.0,
        "walkers should use the whole screen, not one row: {height}"
    );
}

#[test]
fn walkers_enter_a_chosen_window() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].count = 12;
    app.species[0].archetype = BehaviorArchetype::Walker;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1600,
        h: 900,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let window = Rect {
        x: 500,
        y: 200,
        w: 500,
        h: 400,
    };
    let pools = vec![WindowPool {
        window_id: 7,
        target_path: "/Desktop".into(),
        bounds: window,
        is_minimized: false,
    }];
    let stacking = vec![
        ScreenWindow {
            window_id: 0,
            bounds,
            is_desktop: true,
        },
        ScreenWindow {
            window_id: 7,
            bounds: window,
            is_desktop: false,
        },
    ];
    let mut inside = 0;
    for step in 0..30_000 {
        if step % 5 == 0 {
            world.sync_pools(pools.clone(), bounds);
            world.sync_visibility(&stacking);
        }
        world.step(0.1, 12, (-10_000.0, -10_000.0));
        inside = inside.max(world.fish.iter().filter(|f| f.owner_window_id == 7).count());
        if inside > 0 {
            break;
        }
    }
    assert!(inside > 0, "no walker ever entered the window");
}

/// Taskbar menus and popups can make the walkable area change shape in odd
/// ways from one frame to the next; nothing may panic.
#[test]
fn odd_work_areas_never_panic() {
    use crate::core::layout::{swim_rect, Edge};
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut rng = StdRng::seed_from_u64(7);
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(2);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 6;
    app.species[1].count = 6;
    let (config, species, counts) = app.runtime();
    let monitor = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), monitor).unwrap();
    let edges = [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom];
    for _ in 0..3000 {
        let obstacles: Vec<(Edge, Rect)> = (0..rng.gen_range(0..4))
            .map(|_| {
                let rect = Rect {
                    x: rng.gen_range(-40_000..40_000),
                    y: rng.gen_range(-40_000..40_000),
                    w: rng.gen_range(-100..70_000),
                    h: rng.gen_range(-100..70_000),
                };
                (edges[rng.gen_range(0..4)], rect)
            })
            .collect();
        world.set_desktop_work_rect(swim_rect(monitor, &obstacles));
        for _ in 0..3 {
            world.step(
                1.0 / 30.0,
                12,
                (rng.gen_range(-100.0..2000.0), rng.gen_range(-100.0..1200.0)),
            );
        }
    }
}

#[test]
fn animals_slide_out_of_a_popup_and_are_not_let_back_in() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 8;
    let (config, species, counts) = app.runtime();
    let monitor = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), monitor).unwrap();
    for (i, fish) in world.fish.iter_mut().enumerate() {
        fish.screen_x = 800.0 + i as f32 * 40.0; // all inside the block's span
        fish.screen_y = 900.0; // level with the block
    }
    let block = Rect {
        x: 700,
        y: 800,
        w: 600,
        h: 228,
    };
    world.set_obstacles(vec![block]);
    let mut worst_jump = 0.0_f32;
    let mut last: Vec<f32> = world.fish.iter().map(|f| f.screen_x).collect();
    for _ in 0..240 {
        world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
        for (fish, before) in world.fish.iter().zip(&mut last) {
            worst_jump = worst_jump.max((fish.screen_x - *before).abs());
            *before = fish.screen_x;
        }
    }
    assert!(worst_jump < 40.0, "animals teleported out: {worst_jump}");
    for fish in &world.fish {
        let inside = fish.screen_x > 700.0 - 39.0 && fish.screen_x < 1300.0 + 39.0;
        assert!(!inside, "still inside the block at x={}", fish.screen_x);
    }
}

#[test]
fn walkers_roam_in_two_dimensions_without_leaving_the_screen() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 10;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1600,
        h: 900,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
    for step in 0..6000 {
        world.step(0.1, 12, (-10_000.0, -10_000.0));
        if step > 600 {
            for f in &world.fish {
                min_y = min_y.min(f.screen_y);
                max_y = max_y.max(f.screen_y);
                assert!(
                    f.screen_y >= 39.0 && f.screen_y <= 877.0,
                    "off screen: y={}",
                    f.screen_y
                );
            }
        }
    }
    assert!(
        max_y - min_y > 300.0,
        "walkers stuck in a band: {}",
        max_y - min_y
    );
}

#[test]
fn animals_can_stand_on_top_of_a_popup_but_not_inside_it() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 3;
    let (config, species, counts) = app.runtime();
    let monitor = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), monitor).unwrap();
    world.set_obstacles(vec![Rect {
        x: 700,
        y: 800,
        w: 600,
        h: 228,
    }]);
    // Feet on the top edge, a little above it, and well inside the block.
    for (fish, y) in world.fish.iter_mut().zip([770.0, 780.0, 900.0]) {
        fish.screen_x = 1000.0;
        fish.screen_y = y;
    }
    world.push_out_of_obstacles(0.1);
    assert_eq!(world.fish[0].screen_x, 1000.0, "standing above the block");
    assert_eq!(
        world.fish[1].screen_x, 1000.0,
        "feet resting on the top edge, within a few pixels"
    );
    assert_ne!(
        world.fish[2].screen_x, 1000.0,
        "inside the block gets moved out"
    );
}

#[test]
fn held_pets_follow_the_mouse_and_resume_when_dropped() {
    use crate::core::pointer::PointerEvent::{Click, Drag, Drop, Grab};
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 3;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1600,
        h: 900,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let id = world.fish[0].id;
    world.fish[0].screen_x = 400.0;
    world.fish[0].screen_y = 400.0;
    world.apply_pointer(Grab {
        id,
        x: 410.0,
        y: 395.0,
    });
    for _ in 0..30 {
        world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
    }
    assert_eq!(
        (world.fish[0].screen_x, world.fish[0].screen_y),
        (400.0, 400.0),
        "held pets do not wander off"
    );
    assert!(world.fish[0].visual_phase > 0.0);
    world.apply_pointer(Drag {
        id,
        x: 700.0,
        y: 500.0,
    });
    assert_eq!(
        (world.fish[0].screen_x, world.fish[0].screen_y),
        (690.0, 505.0),
        "keeps the grab offset"
    );
    world.apply_pointer(Drag {
        id,
        x: -500.0,
        y: -500.0,
    });
    assert!(
        world.fish[0].screen_x >= 0.0 && world.fish[0].screen_y >= 39.0,
        "stays on screen"
    );
    world.apply_pointer(Drop { id });
    let before = (world.fish[0].screen_x, world.fish[0].screen_y);
    for _ in 0..60 {
        world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
    }
    assert!(!world.fish[0].held);
    assert_ne!(
        (world.fish[0].screen_x, world.fish[0].screen_y),
        before,
        "moves again after the drop"
    );
    // Unknown ids and stray drags change nothing.
    world.apply_pointer(Drag {
        id: 999_999,
        x: 1.0,
        y: 1.0,
    });
    world.apply_pointer(Click { id: 999_999 });
}

#[test]
fn clicks_and_holds_take_priority_over_other_events() {
    use crate::core::physics::{pet_event, CLICK_SECONDS};
    use crate::core::pointer::PointerEvent::Click;
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].count = 1;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 800,
        h: 600,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let id = world.fish[0].id;
    world.fish[0].state = crate::core::types::FishState::SeekFood;
    assert_eq!(pet_event(&world.fish[0]), Some("food"));
    world.apply_pointer(Click { id });
    assert_eq!(pet_event(&world.fish[0]), Some("click"));
    world.fish[0].held = true;
    assert_eq!(pet_event(&world.fish[0]), Some("held"));
    world.fish[0].held = false;
    world.fish[0].visual_phase += CLICK_SECONDS + 0.1;
    assert_eq!(
        pet_event(&world.fish[0]),
        Some("food"),
        "the reaction wears off"
    );
}

/// Pets wander independently. With flocking forces they used to end up in one
/// clump: a pet had another within 60 px more than half the time, against about
/// 18% for pets placed at random.
#[test]
fn walkers_do_not_clump_together() {
    let mut app: crate::core::config::AppConfig = Default::default();
    app.species.truncate(1);
    app.species[0].archetype = BehaviorArchetype::Walker;
    app.species[0].count = 5;
    let (config, species, counts) = app.runtime();
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 640,
        h: 360,
    };
    let mut world =
        World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let (mut samples, mut close) = (0_u32, 0_u32);
    for step in 0..9000 {
        world.step(1.0 / 30.0, 12, (-10_000.0, -10_000.0));
        if step % 30 == 0 && step > 300 {
            for a in 0..world.fish.len() {
                let nearest = (0..world.fish.len())
                    .filter(|b| *b != a)
                    .map(|b| {
                        (world.fish[a].screen_x - world.fish[b].screen_x)
                            .hypot(world.fish[a].screen_y - world.fish[b].screen_y)
                    })
                    .fold(f32::MAX, f32::min);
                samples += 1;
                close += u32::from(nearest < 60.0);
            }
        }
    }
    let share = close as f32 / samples as f32;
    assert!(
        share < 0.35,
        "pets clump together: {:.0}% of the time",
        share * 100.0
    );
}
