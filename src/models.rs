use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub(crate) struct ProjectFolder {
    pub(crate) path: PathBuf,
    pub(crate) http_files: Vec<String>,
    pub(crate) request_count: usize,
    pub(crate) requests: Vec<HttpRequest>,
}

#[derive(Clone)]
pub(crate) struct HttpRequest {
    pub(crate) file: String,
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) label: String,
    pub(crate) line: usize,
    pub(crate) source_start_line: usize,
    pub(crate) headers: Vec<String>,
    pub(crate) body: Vec<String>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct FolderConfig {
    pub(crate) folders: Vec<PathBuf>,
    #[serde(default)]
    pub(crate) sidebar_width: Option<f32>,
    #[serde(default)]
    pub(crate) folder_view: FolderView,
    #[serde(default)]
    pub(crate) appearance: AppearanceSettings,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FolderView {
    #[default]
    List,
    Grid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RequestSection {
    Headers,
    Body,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Theme {
    #[default]
    Dark,
    Light,
}

pub(crate) const MIN_FONT_SIZE: u32 = 8;
pub(crate) const MAX_FONT_SIZE: u32 = 32;
pub(crate) const DEFAULT_FONT_SIZE: u32 = 14;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct AppearanceSettings {
    pub(crate) theme: Theme,
    #[serde(deserialize_with = "deserialize_font_size")]
    pub(crate) font_size: u32,
    pub(crate) font_family: Option<String>,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            font_size: DEFAULT_FONT_SIZE,
            font_family: None,
        }
    }
}

impl AppearanceSettings {
    /// Factor applied to the sizes designed for `DEFAULT_FONT_SIZE`.
    pub(crate) fn font_scale(&self) -> f32 {
        self.font_size as f32 / DEFAULT_FONT_SIZE as f32
    }
}

/// Accepts a pixel size, or the `small`/`medium`/`large` names written by
/// earlier versions of the config file.
fn deserialize_font_size<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Pixels(u32),
        Legacy(String),
    }

    Ok(match Raw::deserialize(deserializer)? {
        Raw::Pixels(size) => size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE),
        Raw::Legacy(name) => match name.as_str() {
            "small" => 12,
            "large" => 16,
            _ => DEFAULT_FONT_SIZE,
        },
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    Appearance,
    Shortcuts,
}

pub(crate) const MIN_SIDEBAR_WIDTH: f32 = 200.0;
pub(crate) const MAX_SIDEBAR_WIDTH: f32 = 520.0;
