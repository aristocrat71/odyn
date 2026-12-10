//! The configuration file: one value picks the speech model, and no file gives the defaults.

use odyn_core::config::{Config, DEFAULT_MODEL, FILE};
use odyn_core::hotkey::{self, Hotkey};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A new, empty data folder, with `text` as its configuration file if one is given.
fn data(name: &str, text: Option<&str>) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("odyn-config-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    if let Some(text) = text {
        std::fs::write(folder.join(FILE), text).unwrap();
    }
    folder
}

#[test]
fn with_no_file_the_defaults_hold() {
    let data = data("none", None);
    let config = Config::read(&data).unwrap();
    assert_eq!(config, Config::default());
    assert_eq!(config.speech_model, DEFAULT_MODEL);
    assert!(!config.keep_recording);
    assert_eq!(config.model(&data), data.join("models").join(DEFAULT_MODEL));
    assert_eq!(config.talk_hotkey, hotkey::DEFAULT);
    assert_eq!(config.speech_idle(), Some(Duration::from_secs(300)));
}

#[test]
fn one_value_sets_the_idle_time_of_the_speech_model() {
    let idle = |value: &str| {
        let text = format!(r#"{{ "speech_idle_minutes": {value} }}"#);
        Config::read(&data("idle", Some(&text)))
            .unwrap()
            .speech_idle()
    };
    assert_eq!(idle("20"), Some(Duration::from_secs(1200)));
    assert_eq!(idle("0.1"), Some(Duration::from_secs(6)));
    // 0 keeps the model. So does a time too long to count.
    assert_eq!(idle("0"), None);
    assert_eq!(idle("1e300"), None);
    assert_eq!(idle("-3"), Some(Duration::from_secs(300)));
}

#[test]
fn one_value_names_the_talk_hotkey_and_an_empty_one_leaves_the_default() {
    let data = data("hotkey", Some(r#"{ "talk_hotkey": "Ctrl+Alt+K" }"#));
    let config = Config::read(&data).unwrap();
    let hotkey = Hotkey::parse(&config.talk_hotkey).unwrap().unwrap();
    assert_eq!(hotkey.accelerator(), "Control+Alt+K");
    assert_eq!(config.speech_model, DEFAULT_MODEL);

    std::fs::write(data.join(FILE), r#"{ "talk_hotkey": " " }"#).unwrap();
    assert_eq!(Config::read(&data).unwrap().talk_hotkey, hotkey::DEFAULT);
    std::fs::write(data.join(FILE), r#"{ "talk_hotkey": "off" }"#).unwrap();
    let config = Config::read(&data).unwrap();
    assert_eq!(Hotkey::parse(&config.talk_hotkey), Ok(None));
}

#[test]
fn one_value_picks_the_speech_model() {
    let text = r#"{ "speech_model": "moonshine-streaming-medium-Q8_0.gguf" }"#;
    let data = data("moonshine", Some(text));
    let config = Config::read(&data).unwrap();
    let file = "models/moonshine-streaming-medium-Q8_0.gguf";
    assert_eq!(config.model(&data), data.join(file));
    assert!(!config.keep_recording);
}

#[test]
fn a_change_of_the_file_holds_at_the_next_read() {
    let data = data("change", Some(r#"{ "speech_model": "one.gguf" }"#));
    assert_eq!(Config::read(&data).unwrap().speech_model, "one.gguf");
    std::fs::write(data.join(FILE), r#"{ "speech_model": "two.gguf" }"#).unwrap();
    assert_eq!(Config::read(&data).unwrap().speech_model, "two.gguf");
}

#[test]
fn a_whole_path_is_taken_as_it_is() {
    let data = data("path", Some(r#"{ "speech_model": "/models/my.gguf" }"#));
    let config = Config::read(&data).unwrap();
    assert_eq!(config.model(&data), Path::new("/models/my.gguf"));
}

#[test]
fn other_values_and_an_empty_name_leave_the_default_model() {
    for text in [
        "{}",
        r#"{ "keep_recording": true }"#,
        r#"{ "speech_model": " ", "keep_recording": true, "later": 1 }"#,
    ] {
        let config = Config::read(&data("other", Some(text))).unwrap();
        assert_eq!(config.speech_model, DEFAULT_MODEL, "{text}");
        assert_eq!(config.keep_recording, text.contains("true"), "{text}");
    }
}

#[test]
fn a_file_that_is_not_json_is_said_with_its_path() {
    let data = data("broken", Some("speech_model = parakeet"));
    let said = Config::read(&data).unwrap_err();
    assert!(said.contains(data.join(FILE).to_str().unwrap()), "{said}");
}

#[test]
fn a_missing_model_is_said_with_the_command_that_fetches_it() {
    let data = Path::new("/data");
    let said = Config::default().missing_model(data);
    assert!(said.contains("scripts/fetch-model.sh parakeet "), "{said}");
    assert!(
        said.contains(&format!("/data/models/{DEFAULT_MODEL}")),
        "{said}"
    );
    assert!(said.contains("/data/config.json"), "{said}");
    assert!(said.contains("You can still type."), "{said}");

    let named = |name: &str| Config {
        speech_model: name.into(),
        ..Config::default()
    };
    let said = named("moonshine-streaming-medium-Q8_0.gguf").missing_model(data);
    assert!(said.contains("fetch-model.sh moonshine "), "{said}");
    let said = named("/models/my.gguf").missing_model(data);
    assert!(!said.contains("fetch-model.sh"), "{said}");
    assert!(said.contains("/models/my.gguf. "), "{said}");
}
