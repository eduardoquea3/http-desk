use std::{
    fs::{self, File},
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;

use crate::{
    http_requests::http_requests_in,
    models::{
        AppearanceSettings, FolderConfig, FolderView, MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH,
        ProjectFolder,
    },
};

pub(crate) fn http_files_in(directory: &Path) -> std::io::Result<Vec<String>> {
    let mut files = Vec::new();
    for result in ignore::WalkBuilder::new(directory)
        .hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build()
    {
        let entry = result.map_err(std::io::Error::other)?;
        let path = entry.path();
        if entry.file_type().is_some_and(|kind| kind.is_file())
            && path
                .extension()
                .is_some_and(|extension| extension == "http")
        {
            if let Ok(relative) = path.strip_prefix(directory) {
                files.push(relative.display().to_string());
            }
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn project_folder_in(directory: &Path) -> io::Result<ProjectFolder> {
    let http_files = http_files_in(directory)?;
    let requests = http_requests_in(directory, &http_files)?;
    let request_count = requests.len();

    Ok(ProjectFolder {
        path: directory.to_path_buf(),
        http_files,
        request_count,
        requests,
    })
}

pub(crate) fn folder_config_path() -> io::Result<PathBuf> {
    let project_dirs = ProjectDirs::from("", "", "http-desk")
        .ok_or_else(|| io::Error::other("could not determine the user config directory"))?;

    Ok(project_dirs.config_dir().join("folders.json"))
}

pub(crate) fn load_saved_folders(path: &Path) -> io::Result<(Vec<ProjectFolder>, usize)> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((Vec::new(), 0));
        }
        Err(error) => return Err(error),
    };
    let config: FolderConfig =
        serde_json::from_reader(BufReader::new(file)).map_err(io::Error::other)?;

    let mut folders = Vec::new();
    let mut unavailable = 0;
    for path in config.folders {
        match project_folder_in(&path) {
            Ok(folder) => folders.push(folder),
            Err(_) => unavailable += 1,
        }
    }

    Ok((folders, unavailable))
}

pub(crate) fn load_saved_sidebar_width(path: &Path) -> io::Result<Option<f32>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let config: FolderConfig =
        serde_json::from_reader(BufReader::new(file)).map_err(io::Error::other)?;
    Ok(config.sidebar_width.filter(|width| {
        width.is_finite() && *width >= MIN_SIDEBAR_WIDTH && *width <= MAX_SIDEBAR_WIDTH
    }))
}

pub(crate) fn load_saved_folder_view(path: &Path) -> io::Result<FolderView> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(FolderView::default());
        }
        Err(error) => return Err(error),
    };
    let config: FolderConfig =
        serde_json::from_reader(BufReader::new(file)).map_err(io::Error::other)?;
    Ok(config.folder_view)
}

pub(crate) fn load_saved_appearance(path: &Path) -> io::Result<AppearanceSettings> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(AppearanceSettings::default());
        }
        Err(error) => return Err(error),
    };
    let config: FolderConfig =
        serde_json::from_reader(BufReader::new(file)).map_err(io::Error::other)?;
    Ok(config.appearance)
}

#[cfg(test)]
pub(crate) fn save_folder_paths(path: &Path, folders: &[ProjectFolder]) -> io::Result<()> {
    save_folder_config(
        path,
        folders,
        None,
        FolderView::default(),
        &AppearanceSettings::default(),
    )
}

pub(crate) fn save_folder_config(
    path: &Path,
    folders: &[ProjectFolder],
    sidebar_width: Option<f32>,
    folder_view: FolderView,
    appearance: &AppearanceSettings,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let config = FolderConfig {
        folders: folders.iter().map(|folder| folder.path.clone()).collect(),
        sidebar_width,
        folder_view,
        appearance: appearance.clone(),
    };
    let file = File::create(path)?;
    serde_json::to_writer_pretty(file, &config).map_err(io::Error::other)
}

pub(crate) fn load_startup_folders() -> (Vec<ProjectFolder>, Option<PathBuf>, String) {
    let config_path = match folder_config_path() {
        Ok(path) => path,
        Err(error) => {
            return (
                Vec::new(),
                None,
                format!("No se pudo encontrar la configuración de carpetas: {error}").into(),
            );
        }
    };

    match load_saved_folders(&config_path) {
        Ok((folders, 0)) => (folders, Some(config_path), "".into()),
        Ok((folders, unavailable)) => (
            folders,
            Some(config_path),
            if unavailable == 1 {
                "Se omitió una carpeta guardada que no se pudo abrir.".into()
            } else {
                format!("Se omitieron {unavailable} carpetas guardadas que no se pudieron abrir.")
                    .into()
            },
        ),
        Err(error) => (
            Vec::new(),
            Some(config_path),
            format!("No se pudieron cargar las carpetas guardadas: {error}").into(),
        ),
    }
}

pub(crate) fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

pub(crate) fn display_path(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(relative) = path.strip_prefix(home)
    {
        return format!("~/{}", relative.display());
    }

    path.display().to_string()
}
