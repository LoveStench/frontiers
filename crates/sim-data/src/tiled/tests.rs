use super::*;

const SKIFF: &str = include_str!("../../../../data/ships/skiff.tmj");

fn parse_text(text: &str) -> (Option<ShipLayoutDef>, Vec<String>) {
    let mut errors = Errors::default();
    let layout = parse("ships/test.tmj", "test", text, &mut errors);
    let messages = match errors.finish(()) {
        Ok(()) => Vec::new(),
        Err(list) => list.into_iter().map(|e| e.message).collect(),
    };
    (layout, messages)
}

/// The Skiff with `from` replaced by `to` (must occur).
fn skiff_with(from: &str, to: &str) -> String {
    assert!(SKIFF.contains(from), "test edit target `{from}` not found");
    SKIFF.replacen(from, to, 1)
}

#[test]
fn tiled_skiff_parses_without_errors() {
    let (layout, errors) = parse_text(SKIFF);
    assert!(errors.is_empty(), "{errors:?}");
    let layout = layout.unwrap_or_else(|| panic!("no layout"));
    assert_eq!(layout.rooms.len(), 6);
    assert_eq!(layout.doors.len(), 7);
    assert_eq!(layout.tiles.len(), 24 * 14);
}

#[test]
fn tiled_room_converts_pixels_to_tiles() {
    let (layout, _) = parse_text(SKIFF);
    let bridge = layout
        .and_then(|l| l.rooms.into_iter().find(|r| r.id == "bridge"))
        .unwrap_or_else(|| panic!("no bridge"));
    assert_eq!((bridge.x, bridge.y, bridge.w, bridge.h), (2, 2, 5, 4));
}

#[test]
fn tiled_outer_airlock_door_opens_to_space() {
    let (layout, _) = parse_text(SKIFF);
    let door = layout
        .and_then(|l| l.doors.into_iter().find(|d| d.id == "door_airlock_outer"))
        .unwrap_or_else(|| panic!("no outer door"));
    assert_eq!(door.b, DoorEnd::Space);
    assert_eq!(door.kind, DoorKind::Airlock);
}

#[test]
fn tiled_invalid_json_is_error() {
    let (layout, errors) = parse_text("{ not json");
    assert!(layout.is_none());
    assert!(errors[0].contains("not valid Tiled JSON"));
}

#[test]
fn tiled_missing_layer_is_error() {
    let text = skiff_with("\"name\":  \"hardpoints\"", "\"name\":  \"guns\"");
    let (_, errors) = parse_text(&text);
    assert!(
        errors
            .iter()
            .any(|e| e.contains("missing layer `hardpoints`"))
    );
}

#[test]
fn tiled_unknown_room_reference_is_error() {
    // Every `cargo` property value (the room's kind and all references to it).
    let text = SKIFF.replace("\"value\":  \"cargo\"", "\"value\":  \"galley\"");
    let (_, errors) = parse_text(&text);
    assert!(errors.iter().any(|e| e.contains("room `galley`")));
}

#[test]
fn tiled_duplicate_name_is_error() {
    let text = skiff_with("\"name\":  \"quarters\"", "\"name\":  \"bridge\"");
    let (_, errors) = parse_text(&text);
    assert!(errors.iter().any(|e| e.contains("used twice")));
}

#[test]
fn tiled_unknown_door_state_is_error() {
    let text = skiff_with("\"value\":  \"open\"", "\"value\":  \"ajar\"");
    let (_, errors) = parse_text(&text);
    assert!(errors.iter().any(|e| e.contains("unknown value `ajar`")));
}
