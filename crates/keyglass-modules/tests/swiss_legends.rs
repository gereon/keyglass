use keyglass_bus::{Broker, FrameLayout, KeyboardGeometry, PublishOptions};
use keyglass_modules::{ModuleInstanceState, ModuleRegistry, ModuleRuntime};
use serde_json::{json, Value};
use std::path::PathBuf;

fn legends(layout: Option<&str>, keycodes: &[u16]) -> Vec<Value> {
    let bus = Broker::new("fixture");
    let keys: Vec<Value> = keycodes
        .iter()
        .map(|kc| json!({"keycode": kc, "source_layer": 0}))
        .collect();
    bus.publish(
        "keyboard/resolved_keys",
        json!({ "keys": keys }),
        PublishOptions::retained(),
    )
    .unwrap();
    let modules = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    let registry = ModuleRegistry::new(modules, PathBuf::new(), PathBuf::new(), PathBuf::new());
    let mut runtime = ModuleRuntime::new(bus.clone(), KeyboardGeometry::build(FrameLayout::Iso));
    let states = ["keys-keymap", "keys-renderer"].map(|id| {
        let config = layout
            .filter(|_| id == "keys-keymap")
            .map(|l| ("legend_layout".to_owned(), json!(l)));
        (
            id.to_owned(),
            ModuleInstanceState {
                enabled: true,
                config: config.into_iter().collect(),
                ..Default::default()
            },
        )
    });
    runtime.sync_modules(&registry.discover(), &states.into_iter().collect());
    let mut now = 0;
    let mut frame = |runtime: &mut ModuleRuntime| {
        now += 16;
        runtime.step_frame(0.016, now);
        for module in runtime.statuses() {
            assert!(module.healthy, "{}: {:?}", module.id, module.last_error);
        }
    };
    frame(&mut runtime);
    frame(&mut runtime);
    let replies = bus
        .subscribe("keys/inspect/result", Default::default())
        .unwrap();
    (0..keycodes.len())
        .map(|key| {
            bus.publish(
                "keys/inspect/request",
                json!({ "key": key }),
                Default::default(),
            )
            .unwrap();
            frame(&mut runtime);
            replies.try_recv().unwrap().payload["face"].clone()
        })
        .collect()
}

#[test]
fn swiss_layout_shows_what_the_keys_type() {
    let faces = legends(
        Some("ch"),
        &[
            0x1C, 0x1D, 0x1F, 0x2F, 0x32, 0x33, 0x64, 0x021D, 0x0224, 0x04,
        ],
    );
    let labels: Vec<_> = faces.iter().map(|f| f["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["z", "y", "2", "ü", "$", "ö", "<", "Y", "/", "a"]);
    assert_eq!(faces[2]["shifted"], "\"");
    assert_eq!(faces[2]["corners"]["br"]["text"], "@");
    assert_eq!(faces[3]["corners"]["br"]["text"], "[");
    assert_eq!(faces[5]["shifted"], "é");
    assert_eq!(faces[6]["corners"]["br"]["text"], "\\");
}

#[test]
fn default_layout_stays_us() {
    let faces = legends(None, &[0x1C, 0x1F, 0x2F]);
    assert_eq!(faces[0]["label"], "y");
    assert_eq!(faces[1]["shifted"], "@");
    assert_eq!(faces[2]["label"], "[");
    assert!(faces[1]["corners"].is_null());
}
