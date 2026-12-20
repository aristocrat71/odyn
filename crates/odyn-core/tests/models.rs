use odyn_core::models::{Models, Pick};

fn pick(model: &str, effort: &str) -> Pick {
    let (model, effort) = (model.into(), effort.into());
    Pick { model, effort }
}

#[test]
fn the_defaults_are_the_old_rules_and_a_wrong_value_names_its_row() {
    let models = Models::default();
    assert_eq!(models.master, pick("opus", "medium"));
    let tasks = models
        .tasks()
        .map(|pick| format!("{} {}", pick.model, pick.effort));
    assert_eq!(
        tasks,
        ["haiku low", "opus medium", "opus high", "opus xhigh"]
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
