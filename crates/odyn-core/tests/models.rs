use std::fs;
use std::path::Path;

use odyn_core::models::{Models, Pick};
use odyn_core::{Registry, SessionId, Store};

fn pick(model: &str, effort: &str) -> Pick {
    let (model, effort) = (model.into(), effort.into());
    Pick { model, effort }
}

#[test]
fn the_defaults_are_the_owners_rules_and_a_wrong_value_names_its_row() {
    let models = Models::default();
    assert_eq!(models.master, pick("opus", "medium"));
    let tasks = models
        .tasks()
        .map(|pick| format!("{} {}", pick.model, pick.effort));
    assert_eq!(
        tasks,
        ["haiku medium", "opus medium", "opus high", "opus high"]
    );

    let shouted = Models {
        quick: pick(" Sonnet", "HIGH"),
        ..Models::default()
    };
    assert_eq!(shouted.checked().unwrap().quick, pick("sonnet", "high"));
    let wrong = Models {
        major: pick("gpt", "high"),
        ..Models::default()
    };
    let refused = wrong.checked().unwrap_err();
    assert!(
        refused.starts_with("Major code changes: The model"),
        "{refused}"
    );
    let wrong = Models {
        master: pick("opus", "ultra"),
        ..Models::default()
    };
    assert!(
        wrong
            .checked()
            .unwrap_err()
            .starts_with("Master: The effort")
    );
}

#[test]
fn the_store_keeps_the_models_and_the_master_starts_with_its_own() {
    let folder = std::env::temp_dir().join(format!("odyn models {}", SessionId::generate()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("store.json");
    let registry = Registry::open(Store::new(&path));
    registry.pin_master(Path::new("/tmp"));
    let master = registry.master().unwrap();
    assert_eq!(registry.models(), Models::default());
    let own = |registry: &Registry| registry.info(master).unwrap().choice;
    assert_eq!(own(&registry), Models::default().master.choice());

    let set = Models {
        master: pick("sonnet", "low"),
        critical: pick("fable", "max"),
        ..Models::default()
    };
    assert_eq!(registry.set_models(&set), Ok(set.clone()));
    assert_eq!(own(&registry).model.as_deref(), Some("sonnet"));
    let wrong = Models {
        quick: pick("haiku", "none"),
        ..set.clone()
    };
    assert!(registry.set_models(&wrong).is_err());
    assert_eq!(registry.models(), set);

    let again = Registry::open(Store::new(&path));
    again.pin_master(Path::new("/tmp"));
    assert_eq!(again.models(), set);
    assert_eq!(own(&again).effort.as_deref(), Some("low"));
    let _ = fs::remove_dir_all(&folder);
}
