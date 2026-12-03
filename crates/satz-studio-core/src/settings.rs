//! The settings file: `<config dir>/satz-studio/settings.toml`. A missing file means
//! first run and yields the defaults; a file that does not parse is an error, never
//! silently replaced — and so is a file with a key the app does not read: a misspelled
//! `mcp_alow` would otherwise leave the ceiling at its default without a word. A key the
//! file leaves out takes its default. Nothing here is a sign-in: the app holds none
//! (ADR 0020).

use std::path::{Path, PathBuf};

use crate::agent::DEFAULT_AGENT_COMMAND;
use crate::satz::Allow;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// an explicit path to the satz binary; otherwise `PATH`, then `~/.local/bin/satz`
    pub satz_binary: Option<PathBuf>,
    /// the satz release newer than the one this build is tested against whose notice the
    /// operator dismissed, as `satz --version` names it; the notice comes back for any other
    /// newer release. It permits and refuses nothing: a newer satz runs either way
    pub dismissed_satz: Option<String>,
    /// the capability ceiling `satz mcp-config` writes into an agent's configuration
    /// when the Agent view writes it; the app's own `satz mcp` runs at
    /// [`Allow::STUDIO`] whatever this holds (ADR 0021)
    pub mcp_allow: Allow,
    /// the agentic client the Agent view starts in the estate's directory, as a command
    /// line; its first word is looked up on `PATH`. Empty means none is configured
    pub agent_command: String,
    /// the editor a pack's file opens in, as a command line run with the file as its last
    /// argument; empty means the system's text editor (`crate::editor`). Saved only when
    /// its program is found (`crate::editor::validate`)
    pub editor: String,
    pub theme: Theme,
    /// the folder the Start screen opened last
    pub last_root: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            satz_binary: None,
            dismissed_satz: None,
            mcp_allow: Allow::ReadWrite,
            agent_command: DEFAULT_AGENT_COMMAND.to_string(),
            editor: String::new(),
            theme: Theme::System,
            last_root: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error(
        "no configuration directory on this system (XDG_CONFIG_HOME / ~/Library/Application Support / %APPDATA%)"
    )]
    NoConfigDir,
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: not a settings file: {source}")]
    Parse {
        path: PathBuf,
        /// the file's text, so the refusal can show the lines it refuses
        text: String,
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("settings could not be serialized: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Every key the settings file takes, as it is written; a test holds it to [`Settings`].
pub const KEYS: &[&str] = &[
    "satz_binary",
    "dismissed_satz",
    "mcp_allow",
    "agent_command",
    "editor",
    "theme",
    "last_root",
];

/// Where the keys of the settings file are documented.
pub const SETTINGS_DOCS: &str = "https://github.com/tjirsch/satz-studio#the-settings-file";

/// A line of the settings file that the app refuses: its number (from 1), its text, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedLine {
    pub line: usize,
    pub text: String,
    pub why: String,
}

impl SettingsError {
    /// The lines of a settings file that does not load: every key the app does not take —
    /// the parser stops at the first, the file may hold several — and the line the parser
    /// stopped at. Empty for an error that is no line's.
    pub fn refused_lines(&self) -> Vec<RefusedLine> {
        let SettingsError::Parse { text, source, .. } = self else {
            return Vec::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        let at = |n: usize| RefusedLine {
            line: n + 1,
            text: lines.get(n).unwrap_or(&"").to_string(),
            why: String::new(),
        };
        let mut refused = Vec::new();
        if let Ok(table) = text.parse::<toml::Table>() {
            for key in table.keys().filter(|k| !KEYS.contains(&k.as_str())) {
                if let Some(n) = lines.iter().position(|l| line_names_key(l, key)) {
                    refused.push(RefusedLine {
                        why: format!("`{key}` is no setting of satz-studio"),
                        ..at(n)
                    });
                }
            }
        }
        if let Some(span) = source.span() {
            let n = text[..span.start.min(text.len())].matches('\n').count();
            if !refused.iter().any(|r| r.line == n + 1) {
                refused.push(RefusedLine {
                    why: source.message().to_string(),
                    ..at(n)
                });
            }
        }
        refused.sort_by_key(|r| r.line);
        refused
    }
}

/// Whether a line of a TOML file binds `key` at the top level: the key, bare or quoted,
/// then `=`.
fn line_names_key(line: &str, key: &str) -> bool {
    let line = line.trim_start();
    let rest = line
        .strip_prefix(key)
        .or_else(|| line.strip_prefix(&format!("\"{key}\"")))
        .or_else(|| line.strip_prefix(&format!("'{key}'")));
    rest.is_some_and(|r| r.trim_start().starts_with('='))
}

/// `<config dir>/satz-studio/settings.toml`
pub fn settings_path() -> Result<PathBuf, SettingsError> {
    let dir = dirs::config_dir().ok_or(SettingsError::NoConfigDir)?;
    Ok(dir.join("satz-studio").join("settings.toml"))
}

/// `<data dir>/satz-studio` — the one-shot scripts the app opens in the OS terminal
/// live here, never inside an estate.
pub fn data_dir() -> Result<PathBuf, SettingsError> {
    let dir = dirs::data_dir().ok_or(SettingsError::NoConfigDir)?;
    Ok(dir.join("satz-studio"))
}

impl Settings {
    pub fn load() -> Result<Self, SettingsError> {
        Self::load_from(&settings_path()?)
    }

    /// A missing file is the first run: the defaults. Anything else that fails is an error.
    pub fn load_from(path: &Path) -> Result<Self, SettingsError> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(SettingsError::Io {
                    path: path.to_path_buf(),
                    source: e,
                });
            }
        };
        toml::from_str(&text).map_err(|e| SettingsError::Parse {
            path: path.to_path_buf(),
            text,
            source: Box::new(e),
        })
    }

    pub fn save(&self) -> Result<(), SettingsError> {
        self.save_to(&settings_path()?)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), SettingsError> {
        let text = toml::to_string_pretty(self)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| SettingsError::Io {
                path: parent.to_path_buf(),
                source: e,
            })?;
        }
        std::fs::write(path, text).map_err(|e| SettingsError::Io {
            path: path.to_path_buf(),
            source: e,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_through_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let s = Settings::default();
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap(), s);
    }

    #[test]
    fn a_fresh_settings_file_names_the_default_agent_and_a_written_one_is_read_back() {
        assert_eq!(Settings::default().agent_command, DEFAULT_AGENT_COMMAND);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "agent_command = \"code --wait\"\n").unwrap();
        assert_eq!(
            Settings::load_from(&path).unwrap().agent_command,
            "code --wait"
        );
    }

    #[test]
    fn a_written_editor_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "editor = \"subl -n\"\n").unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().editor, "subl -n");
    }

    /// A key the app does not read is refused, and the refusal names the key: a
    /// misspelled setting is never a setting left at its default.
    #[test]
    fn a_key_the_app_does_not_read_is_refused_and_named() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "mcp_alow = \"read\"\n").unwrap();
        let e = Settings::load_from(&path).unwrap_err();
        assert!(matches!(e, SettingsError::Parse { .. }), "{e}");
        let said = e.to_string();
        assert!(said.contains("unknown field `mcp_alow`"), "{said}");
        assert!(
            said.contains("mcp_allow"),
            "it lists the keys it reads: {said}"
        );
        assert!(said.contains("settings.toml"), "{said}");
    }

    /// Every key the app writes is one it reads: a file saved with every setting set
    /// loads again, with the unknown-key refusal in force.
    #[test]
    fn every_key_the_app_writes_is_one_it_reads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let all = Settings {
            satz_binary: Some(PathBuf::from("/usr/local/bin/satz")),
            dismissed_satz: Some("0.124.0".to_string()),
            mcp_allow: Allow::Read,
            agent_command: "claude".to_string(),
            editor: "subl -n".to_string(),
            theme: Theme::Dark,
            last_root: Some(PathBuf::from("/estates")),
        };
        all.save_to(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        for key in [
            "satz_binary",
            "dismissed_satz",
            "mcp_allow",
            "agent_command",
            "editor",
            "theme",
            "last_root",
        ] {
            assert!(written.contains(&format!("{key} = ")), "{key}: {written}");
        }
        assert_eq!(Settings::load_from(&path).unwrap(), all);
    }

    #[test]
    fn a_missing_file_is_the_first_run() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load_from(&dir.path().join("none.toml")).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn a_broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "model = [").unwrap();
        assert!(matches!(
            Settings::load_from(&path),
            Err(SettingsError::Parse { .. })
        ));
    }

    #[test]
    fn a_partial_file_takes_defaults_for_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "mcp_allow = \"read\"\n").unwrap();
        let s = Settings::load_from(&path).unwrap();
        assert_eq!(s.mcp_allow, Allow::Read);
        assert_eq!(s.agent_command, DEFAULT_AGENT_COMMAND);
        assert_eq!(s.editor, "");
        assert_eq!(s.theme, Theme::System);
    }

    /// Every line the app refuses is named, the unknown keys all of them and the line the
    /// parser stopped at, with its number and its text.
    #[test]
    fn a_settings_file_that_does_not_load_names_each_line_it_refuses() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "theme = \"Dark\"\nprovider = \"x\"\neditor = \"\"\nmodel = \"y\"\n",
        )
        .unwrap();
        let err = Settings::load_from(&path).unwrap_err();
        let lines = err.refused_lines();
        assert_eq!(
            lines.iter().map(|l| l.line).collect::<Vec<_>>(),
            [2, 4],
            "{lines:?}"
        );
        assert_eq!(lines[0].text, "provider = \"x\"");
        assert!(lines[0].why.contains("`provider`"), "{lines:?}");
        std::fs::write(&path, "theme = \"Dark\"\neditor = \n").unwrap();
        let lines = Settings::load_from(&path).unwrap_err().refused_lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].line, 2);
    }

    /// The keys the refusal knows are the keys of the settings, no more and no fewer.
    #[test]
    fn the_known_keys_are_the_settings_fields() {
        let full = Settings {
            satz_binary: Some(PathBuf::from("/x/satz")),
            dismissed_satz: Some("0.1.0".to_string()),
            last_root: Some(PathBuf::from("/x")),
            ..Settings::default()
        };
        let table: toml::Table = toml::to_string(&full).unwrap().parse().unwrap();
        let mut written: Vec<&str> = table.keys().map(String::as_str).collect();
        let mut known = KEYS.to_vec();
        written.sort_unstable();
        known.sort_unstable();
        assert_eq!(written, known);
    }
}
