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
    pub(crate) source_lines: Vec<String>,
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
    Request,
    Headers,
    Body,
}

pub(crate) const MIN_SIDEBAR_WIDTH: f32 = 200.0;
pub(crate) const MAX_SIDEBAR_WIDTH: f32 = 520.0;
