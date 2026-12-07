// SPDX-License-Identifier: GPL-3.0-or-later
//! Defaults a system ships (`/etc/xdg/ldrop/config.toml`) under the user's `config.toml`:
//! each key the user sets wins, the rest keep the system's value.

use std::fs;
use std::io;
use std::path::Path;

use crate::config::{self, ConfigError, Loaded};

/// Loads `user` over `system`. Missing files count as empty; edits still go to `user` alone.
pub fn load(system: &Path, user: &Path) -> Result<Loaded, ConfigError> {
    let Some(mut merged) = table(system)? else { return config::load(user) };
    if let Some(over) = table(user)? {
        merge(&mut merged, over);
    }
    let origin = format!("{} over {}", user.display(), system.display());
    let text =
        toml::to_string(&merged).map_err(|e| ConfigError::Parse { path: origin.clone(), message: e.to_string() })?;
    config::parse(&text, &origin)
}

fn table(path: &Path) -> Result<Option<toml::Table>, ConfigError> {
    let display = path.display().to_string();
    match fs::read_to_string(path) {
        Ok(text) => text
            .parse()
            .map(Some)
            .map_err(|e: toml::de::Error| ConfigError::Parse { path: display, message: e.to_string() }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::Read { path: display, source }),
    }
}

fn merge(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(base)), toml::Value::Table(over)) => merge(base, over),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DeviceForm;
    use crate::model::Medium;

    #[test]
    fn user_keys_win_and_the_rest_stay() {
        let dir = tempfile::tempdir().unwrap();
        let (system, user) = (dir.path().join("system.toml"), dir.path().join("user.toml"));
        assert_eq!(load(&system, &user).unwrap().config, config::Config::default());

        fs::write(&system, "device_type = \"tablet\"\n[quickshare]\nmediums = [\"lan\"]\ntcp_port = 47000\n").unwrap();
        let c = load(&system, &user).unwrap().config;
        assert_eq!((c.device_type, c.quickshare.tcp_port), (DeviceForm::Tablet, 47000));

        fs::write(&user, "device_name = \"Kitchen\"\n[quickshare]\ntcp_port = 5\n").unwrap();
        let c = load(&system, &user).unwrap().config;
        assert_eq!(c.device_name, "Kitchen");
        assert_eq!(c.quickshare.tcp_port, 5);
        assert_eq!(c.quickshare.mediums, [Medium::Lan]);
        assert_eq!(c.device_type, DeviceForm::Tablet);
    }

    #[test]
    fn a_broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let (system, user) = (dir.path().join("system.toml"), dir.path().join("user.toml"));
        fs::write(&system, "").unwrap();
        fs::write(&user, "not toml").unwrap();
        assert!(load(&system, &user).is_err());
    }
}
