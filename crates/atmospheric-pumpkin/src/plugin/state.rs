//! The settings the plugin loaded, kept for the life of the instance.
//!
//! Pumpkin may re-enter the plugin while a host call is in flight, so the
//! state is a write-once `OnceLock` read without any lock held. A hot reload
//! creates a fresh WASM instance and therefore a fresh state.

use std::sync::OnceLock;

use crate::config::settings::{FILE_NAME, Loaded, Settings};

/// What `on_load` found in the data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Config {
    /// A valid settings file.
    Ready(Loaded),
    /// An unreadable or invalid file. Worker calls are disabled, and when
    /// `gate_armed` is set every login is refused rather than let through.
    Broken { reason: String, gate_armed: bool },
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Install the loaded config. The first call wins; later calls are ignored.
pub fn install(config: Config) {
    let _ = CONFIG.set(config);
}

/// The installed config, if `on_load` has run.
pub fn config() -> Option<&'static Config> {
    CONFIG.get()
}

/// The valid settings, or the reason worker calls are disabled.
pub fn loaded() -> Result<&'static Loaded, &'static str> {
    match CONFIG.get() {
        Some(Config::Ready(loaded)) => Ok(loaded),
        Some(Config::Broken { reason, .. }) => Err(reason),
        None => Err("the plugin has not finished loading"),
    }
}

/// Read `config.json` from `folder`, writing the default file when it does
/// not exist yet. Returns the config and a line worth logging, if any.
pub fn read(folder: &str) -> (Config, Option<String>) {
    let path = format!("{folder}/{FILE_NAME}");
    match std::fs::read_to_string(&path) {
        Ok(text) => match Settings::parse(&text) {
            Ok(loaded) => (Config::Ready(loaded), None),
            Err(reason) => {
                let gate_armed = Settings::gate_armed_despite_error(&text);
                let note = format!(
                    "atmospheric: {path} is invalid ({reason}); worker calls are disabled{}",
                    if gate_armed {
                        " and every login will be refused until it is fixed"
                    } else {
                        ""
                    }
                );
                (Config::Broken { reason, gate_armed }, Some(note))
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let note = match std::fs::write(&path, Settings::default_file()) {
                Ok(()) => format!("atmospheric: wrote default settings to {path}"),
                Err(error) => format!(
                    "atmospheric: could not write default settings to {path} ({error}); using defaults"
                ),
            };
            let config = Settings::default().validate().map_or_else(
                |reason| Config::Broken {
                    reason,
                    gate_armed: false,
                },
                Config::Ready,
            );
            (config, Some(note))
        }
        Err(error) => {
            let reason = format!("{path}: {error}");
            let note = format!(
                "atmospheric: cannot read {path} ({error}); worker calls are disabled and every login will be refused"
            );
            (
                Config::Broken {
                    reason,
                    gate_armed: true,
                },
                Some(note),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_folder(name: &str) -> String {
        let dir =
            std::env::temp_dir().join(format!("atmospheric-pumpkin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().into_owned()
    }

    #[test]
    fn first_load_writes_the_default_file() {
        let folder = temp_folder("default");
        let (config, note) = read(&folder);
        // The generated file deliberately has no token, so the bridge stays
        // disabled until the operator fills one in.
        assert!(matches!(
            config,
            Config::Broken {
                ref reason,
                gate_armed: false
            } if reason.contains("worker_token")
        ));
        assert!(note.unwrap().contains("wrote default settings"));
        let written = std::fs::read_to_string(format!("{folder}/{FILE_NAME}")).unwrap();
        assert_eq!(written, Settings::default_file());
        let (again, note) = read(&folder);
        assert_eq!(again, config);
        assert!(note.unwrap().contains("is invalid"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn broken_file_with_gate_refuses() {
        let folder = temp_folder("broken");
        std::fs::write(
            format!("{folder}/{FILE_NAME}"),
            r#"{"join_gate":true,"worker_url":"http://example.com/"}"#,
        )
        .unwrap();
        let (config, note) = read(&folder);
        assert!(matches!(
            config,
            Config::Broken {
                gate_armed: true,
                ..
            }
        ));
        assert!(note.unwrap().contains("every login will be refused"));
        let _ = std::fs::remove_dir_all(folder);
    }
}
