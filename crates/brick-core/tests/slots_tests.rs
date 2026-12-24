use brick_core::bus::EventCommandBus;
use brick_core::slots::SlotManager;
use brick_sdk::{BrickError, BrickEvent, HtmlFragment, UiSlot};
use std::sync::{Arc, Mutex};

#[test]
fn mount_orders_by_priority_with_deterministic_brick_id_tiebreak() {
    let slots = SlotManager::new();

    slots
        .mount(
            "@community/zeta",
            UiSlot::LeftSidebar,
            10,
            Some("Zeta".into()),
            Arc::new(|_| Ok(Some(HtmlFragment::new("<div>zeta</div>")))),
        )
        .unwrap();
    slots
        .mount(
            "@official/alpha",
            UiSlot::LeftSidebar,
            10,
            Some("Alpha".into()),
            Arc::new(|_| Ok(Some(HtmlFragment::new("<div>alpha</div>")))),
        )
        .unwrap();
    slots
        .mount(
            "@official/first",
            UiSlot::LeftSidebar,
            1,
            Some("First".into()),
            Arc::new(|_| Ok(Some(HtmlFragment::new("<div>first</div>")))),
        )
        .unwrap();

    let entries = slots.entries(UiSlot::LeftSidebar);
    let ids: Vec<&str> = entries.iter().map(|e| e.brick_id.as_str()).collect();
    // Same priority (10) tie-breaks lexicographically by brick_id: "@community/zeta" < "@official/alpha"
    assert_eq!(ids, vec!["@official/first", "@community/zeta", "@official/alpha"]);

    // Duplicate mount in same slot is rejected
    let dup = slots.mount(
        "@official/alpha",
        UiSlot::LeftSidebar,
        5,
        None,
        Arc::new(|_| Ok(None)),
    );
    assert!(matches!(dup, Err(BrickError::AlreadyExists(_))));
}

#[test]
fn active_brick_switching_rendering_and_refresh_events() {
    let bus = Arc::new(EventCommandBus::new());
    let events: Arc<Mutex<Vec<BrickEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_c = Arc::clone(&events);
    bus.subscribe(
        "ui-observer",
        "ui:*",
        Arc::new(move |ev| {
            events_c.lock().unwrap().push(ev.clone());
            Ok(())
        }),
    )
    .unwrap();

    let slots = SlotManager::with_bus(Arc::clone(&bus));
    slots
        .mount(
            "@official/explorer",
            UiSlot::LeftSidebar,
            10,
            Some("Explorer".into()),
            Arc::new(|_| {
                Ok(Some(HtmlFragment::new(
                    "<div hx-get=\"/files\">Explorer</div>",
                )))
            }),
        )
        .unwrap();
    slots
        .mount(
            "@official/search",
            UiSlot::LeftSidebar,
            20,
            Some("Search".into()),
            Arc::new(|_| Ok(Some(HtmlFragment::new("<div x-data=\"{}\">Search</div>")))),
        )
        .unwrap();

    assert_eq!(
        slots.active_brick(UiSlot::LeftSidebar).as_deref(),
        Some("@official/explorer")
    );

    slots
        .set_active(UiSlot::LeftSidebar, "@official/search")
        .unwrap();
    assert_eq!(
        slots.active_brick(UiSlot::LeftSidebar).as_deref(),
        Some("@official/search")
    );

    assert!(matches!(
        slots.set_active(UiSlot::LeftSidebar, "@missing/brick"),
        Err(BrickError::NotFound(_))
    ));

    let rendered = slots.render_slot(UiSlot::LeftSidebar).unwrap();
    assert!(rendered.html().contains("id=\"slot-left-sidebar\""));
    assert!(rendered.html().contains("id=\"brick-official-explorer\""));
    assert!(rendered.html().contains("id=\"brick-official-search\""));
    assert!(rendered.html().contains("hx-get=\"/files\""));

    slots
        .request_refresh(UiSlot::LeftSidebar, Some("@official/search"))
        .unwrap();

    let evs = events.lock().unwrap();
    assert_eq!(evs[0].topic, "ui:slot_activated");
    assert_eq!(evs[1].topic, "ui:slot_refresh");
    assert_eq!(evs[1].payload["brick_id"], "@official/search");
}

#[test]
fn unmount_removes_entries_and_updates_active_brick() {
    let slots = SlotManager::new();
    slots
        .mount(
            "@official/one",
            UiSlot::BottomPanel,
            1,
            None,
            Arc::new(|_| Ok(Some(HtmlFragment::new("<span>1</span>")))),
        )
        .unwrap();
    slots
        .mount(
            "@official/two",
            UiSlot::BottomPanel,
            2,
            None,
            Arc::new(|_| Ok(Some(HtmlFragment::new("<span>2</span>")))),
        )
        .unwrap();

    assert_eq!(
        slots.active_brick(UiSlot::BottomPanel).as_deref(),
        Some("@official/one")
    );

    slots.unmount_brick("@official/one");
    assert_eq!(slots.entries(UiSlot::BottomPanel).len(), 1);
    assert_eq!(
        slots.active_brick(UiSlot::BottomPanel).as_deref(),
        Some("@official/two")
    );

    slots.unmount_brick("@official/two");
    assert!(slots.entries(UiSlot::BottomPanel).is_empty());
    assert_eq!(slots.active_brick(UiSlot::BottomPanel), None);
}

#[test]
fn set_brick_slot_and_clear_brick_slot_move_entries_and_emit_events() {
    let bus = Arc::new(EventCommandBus::new());
    let events: Arc<Mutex<Vec<BrickEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_c = Arc::clone(&events);
    bus.subscribe(
        "slot-observer",
        "*",
        Arc::new(move |ev| {
            events_c.lock().unwrap().push(ev.clone());
            Ok(())
        }),
    )
    .unwrap();

    let slots = SlotManager::with_bus(Arc::clone(&bus));
    slots
        .mount(
            "@official/panel",
            UiSlot::LeftSidebar,
            10,
            Some("Panel".into()),
            Arc::new(|slot| Ok(Some(HtmlFragment::new(format!("<span>{slot:?}</span>"))))),
        )
        .unwrap();

    assert_eq!(slots.brick_slot("@official/panel"), Some(UiSlot::LeftSidebar));
    assert_eq!(
        slots.effective_slot("@official/panel", UiSlot::LeftSidebar),
        UiSlot::LeftSidebar
    );

    slots
        .set_brick_slot("@official/panel", UiSlot::BottomPanel)
        .unwrap();

    assert_eq!(slots.brick_slot("@official/panel"), Some(UiSlot::BottomPanel));
    assert_eq!(
        slots.effective_slot("@official/panel", UiSlot::LeftSidebar),
        UiSlot::BottomPanel
    );
    assert!(slots.entries(UiSlot::LeftSidebar).is_empty());
    assert_eq!(slots.entries(UiSlot::BottomPanel).len(), 1);
    assert!(slots
        .render_slot(UiSlot::BottomPanel)
        .unwrap()
        .html()
        .contains("BottomPanel"));

    {
        let evs = events.lock().unwrap();
        let slot_changed = evs
            .iter()
            .find(|e| e.topic == "brick:slot_changed")
            .expect("expected brick:slot_changed");
        assert_eq!(slot_changed.payload["brick_id"], "@official/panel");
        assert_eq!(slot_changed.payload["previous_slot"], "LeftSidebar");
        assert_eq!(slot_changed.payload["new_slot"], "BottomPanel");

        let refreshed_slots: Vec<String> = evs
            .iter()
            .filter(|e| e.topic == "ui:slot_refresh")
            .map(|e| e.payload["slot"].as_str().unwrap().to_string())
            .collect();
        assert!(refreshed_slots.contains(&"LeftSidebar".to_string()));
        assert!(refreshed_slots.contains(&"BottomPanel".to_string()));
    }

    events.lock().unwrap().clear();
    slots.clear_brick_slot("@official/panel").unwrap();

    assert_eq!(slots.brick_slot("@official/panel"), Some(UiSlot::LeftSidebar));
    assert!(slots.entries(UiSlot::BottomPanel).is_empty());
    assert_eq!(slots.entries(UiSlot::LeftSidebar).len(), 1);
    let evs = events.lock().unwrap();
    let reverted = evs
        .iter()
        .find(|e| e.topic == "brick:slot_changed")
        .expect("expected brick:slot_changed on clear");
    assert_eq!(reverted.payload["previous_slot"], "BottomPanel");
    assert_eq!(reverted.payload["new_slot"], "LeftSidebar");
}
