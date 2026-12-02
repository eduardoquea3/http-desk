use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use gpui::{
    AnimationExt as _, App, Bounds, Context, DragMoveEvent, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, PathPromptOptions, Render, SharedString,
    SpringAnimation, SpringConfig, StatefulInteractiveElement as _, Transformation, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, radians, rgb, size, svg,
};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
struct ProjectFolder {
    path: PathBuf,
    http_files: Vec<String>,
    request_count: usize,
    requests: Vec<HttpRequest>,
}

#[derive(Clone)]
struct HttpRequest {
    file: String,
    method: String,
    url: String,
    label: String,
    line: usize,
    source_start_line: usize,
    source_lines: Vec<String>,
    headers: Vec<String>,
    body: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct FolderConfig {
    folders: Vec<PathBuf>,
    #[serde(default)]
    sidebar_width: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FolderView {
    List,
    Grid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RequestSection {
    Request,
    Headers,
    Body,
}

#[derive(Clone, Copy)]
enum UiIcon {
    Folder,
    List,
    Grid,
    Search,
    ArrowLeft,
    ArrowRight,
    Plus,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
}

fn ui_icon(icon: UiIcon, size: f32, color: u32) -> impl IntoElement {
    let data: &'static [u8] = match icon {
        UiIcon::Folder => include_bytes!("../assets/icons/folder.svg"),
        UiIcon::List => include_bytes!("../assets/icons/list.svg"),
        UiIcon::Grid => include_bytes!("../assets/icons/grid.svg"),
        UiIcon::Search => include_bytes!("../assets/icons/search.svg"),
        UiIcon::ArrowLeft => include_bytes!("../assets/icons/arrow-left.svg"),
        UiIcon::ArrowRight => include_bytes!("../assets/icons/arrow-right.svg"),
        UiIcon::Plus => include_bytes!("../assets/icons/plus.svg"),
        UiIcon::WindowMinimize => include_bytes!("../assets/icons/window-minimize.svg"),
        UiIcon::WindowMaximize => include_bytes!("../assets/icons/window-maximize.svg"),
        UiIcon::WindowClose => include_bytes!("../assets/icons/window-close.svg"),
    };

    svg().data(data).size(px(size)).text_color(rgb(color))
}

fn window_control_button(
    id: &'static str,
    label: &'static str,
    area: gpui::WindowControlArea,
    icon: UiIcon,
) -> impl IntoElement {
    let hover_background = if matches!(icon, UiIcon::WindowClose) {
        0xc42b1c
    } else {
        0x252b37
    };

    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .focusable()
        .window_control_area(area)
        .occlude()
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(hover_background)))
        .child(ui_icon(icon, 10., 0xbac3cf))
}

fn window_caption_controls() -> impl IntoElement {
    div()
        .h_full()
        .flex()
        .when(cfg!(target_os = "windows"), |controls| {
            controls
                .ml_2()
                .child(window_control_button(
                    "window-minimize",
                    "Minimize window",
                    gpui::WindowControlArea::Min,
                    UiIcon::WindowMinimize,
                ))
                .child(window_control_button(
                    "window-maximize",
                    "Maximize window",
                    gpui::WindowControlArea::Max,
                    UiIcon::WindowMaximize,
                ))
                .child(window_control_button(
                    "window-close",
                    "Close window",
                    gpui::WindowControlArea::Close,
                    UiIcon::WindowClose,
                ))
        })
}

fn window_drag_region() -> impl IntoElement {
    div()
        .flex_1()
        .h_full()
        .when(cfg!(target_os = "windows"), |region| {
            region.window_control_area(gpui::WindowControlArea::Drag)
        })
}

fn app_titlebar() -> impl IntoElement {
    div()
        .w_full()
        .h(px(40.))
        .pl_6()
        .border_b_1()
        .border_color(rgb(0x252b37))
        .bg(rgb(0x0f1219))
        .flex()
        .items_center()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(28.))
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(0x536d38))
                        .bg(rgb(0x1a2417))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xb6f36b))
                        .child("H/"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .child("HTTP Desk"),
                        )
                        .child(div().size(px(1.)).h(px(14.)).bg(rgb(0x303743)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(0x8c95a5))
                                .child("Local API workspace"),
                        ),
                ),
        )
        .child(window_drag_region())
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(0x252b37))
                        .bg(rgb(0x11141b))
                        .text_size(px(11.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(0x8c95a5))
                        .child("Interface concept"),
                )
                .child(window_caption_controls()),
        )
}

const WIDE_GRID_MIN_WIDTH: f32 = 1200.0;
const DEFAULT_SIDEBAR_WIDTH: f32 = 286.0;
const MIN_SIDEBAR_WIDTH: f32 = 200.0;
const MIN_WORKSPACE_WIDTH: f32 = 320.0;
const MAX_SIDEBAR_WIDTH: f32 = 520.0;

#[derive(Clone, Copy)]
struct SidebarResizeDrag {
    start_mouse_x: gpui::Pixels,
    start_width: f32,
}

struct SidebarResizePreview;

impl Render for SidebarResizePreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(1.))
    }
}

fn clamp_sidebar_width(width: f32, viewport_width: f32) -> f32 {
    let maximum = (viewport_width - MIN_WORKSPACE_WIDTH)
        .min(MAX_SIDEBAR_WIDTH)
        .max(MIN_SIDEBAR_WIDTH);
    width.clamp(MIN_SIDEBAR_WIDTH, maximum)
}

fn previous_char_boundary(text: &str, offset: usize) -> usize {
    text[..offset]
        .char_indices()
        .next_back()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_char_boundary(text: &str, offset: usize) -> usize {
    text[offset..]
        .char_indices()
        .nth(1)
        .map(|(index, _)| offset + index)
        .unwrap_or(text.len())
}

fn visible_text_range(text: &str, cursor: usize, max_chars: usize) -> (usize, usize) {
    let char_count = text.chars().count();
    let visible_chars = max_chars.max(1).min(char_count);
    let cursor_char = text[..cursor].chars().count();
    let start_char = cursor_char
        .saturating_sub(visible_chars / 2)
        .min(char_count - visible_chars);
    let end_char = start_char + visible_chars;
    let start = text
        .char_indices()
        .nth(start_char)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    let end = text
        .char_indices()
        .nth(end_char)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    (start, end)
}

fn folder_grid_columns(viewport_width: f32) -> usize {
    if viewport_width >= WIDE_GRID_MIN_WIDTH {
        3
    } else {
        2
    }
}

struct HttpDesk {
    folders: Vec<ProjectFolder>,
    active_folder: Option<ProjectFolder>,
    folder_view: FolderView,
    folder_config_path: Option<PathBuf>,
    sidebar_width: f32,
    file_filter: String,
    expanded_files: HashSet<String>,
    active_request: Option<HttpRequest>,
    request_method: String,
    request_url: String,
    request_url_cursor: usize,
    request_url_selected_all: bool,
    method_menu_open: bool,
    request_section: RequestSection,
    search_focus: FocusHandle,
    request_url_focus: FocusHandle,
    workspace_notice: Option<String>,
    status: SharedString,
}

fn http_files_in(directory: &Path) -> std::io::Result<Vec<String>> {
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

fn request_line(line: &str) -> Option<(String, String)> {
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let url = parts.next()?;
    if !matches!(
        method.as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    ) {
        return None;
    }

    Some((method, url.to_string()))
}

fn parse_http_requests(file: &str, contents: &str) -> Vec<HttpRequest> {
    let lines = contents.lines().collect::<Vec<_>>();
    let mut requests = Vec::new();
    let mut pending_label = None;
    let mut index = 0;

    while index < lines.len() {
        let trimmed = lines[index].trim();
        if let Some(label) = trimmed.strip_prefix("###") {
            pending_label = Some((label.trim().to_string(), index));
            index += 1;
            continue;
        }

        let Some((method, url)) = request_line(trimmed) else {
            index += 1;
            continue;
        };

        let request_line_number = index + 1;
        let (label, source_start) = pending_label
            .take()
            .unwrap_or_else(|| (String::new(), index));
        let mut source_lines = lines[source_start..=index]
            .iter()
            .map(|line| (*line).to_string())
            .collect::<Vec<_>>();
        let mut headers = Vec::new();
        let mut body = Vec::new();
        let mut reading_body = false;
        let mut next_index = index + 1;

        while next_index < lines.len() {
            let line = lines[next_index];
            let trimmed = line.trim();
            if trimmed.starts_with("###") || request_line(trimmed).is_some() {
                break;
            }

            source_lines.push(line.to_string());
            if trimmed.is_empty() {
                reading_body = true;
            } else if reading_body {
                body.push(line.to_string());
            } else if trimmed.contains(':') {
                headers.push(line.to_string());
            }
            next_index += 1;
        }

        requests.push(HttpRequest {
            file: file.to_string(),
            method: method.clone(),
            url: url.clone(),
            label: if label.is_empty() {
                format!("{method} {url}")
            } else {
                label
            },
            line: request_line_number,
            source_start_line: source_start + 1,
            source_lines,
            headers,
            body,
        });
        index = next_index;
    }

    requests
}

fn requests_for_file(file: &str, requests: &[HttpRequest], filter: &str) -> Vec<HttpRequest> {
    let filter = filter.trim().to_lowercase();
    let file_matches = filter.is_empty() || file.to_lowercase().contains(&filter);

    requests
        .iter()
        .filter(|request| {
            request.file == file
                && (file_matches
                    || format!("{} {} {}", request.method, request.url, request.label)
                        .to_lowercase()
                        .contains(&filter))
        })
        .cloned()
        .collect()
}

fn http_requests_in(directory: &Path, files: &[String]) -> io::Result<Vec<HttpRequest>> {
    let mut requests = Vec::new();

    for file in files {
        let contents = fs::read_to_string(directory.join(file))?;
        requests.extend(parse_http_requests(file, &contents));
    }

    Ok(requests)
}

#[cfg(test)]
fn http_request_count(directory: &Path, files: &[String]) -> io::Result<usize> {
    Ok(http_requests_in(directory, files)?.len())
}

fn project_folder_in(directory: &Path) -> io::Result<ProjectFolder> {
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

fn folder_config_path() -> io::Result<PathBuf> {
    let project_dirs = ProjectDirs::from("", "", "http-desk")
        .ok_or_else(|| io::Error::other("could not determine the user config directory"))?;

    Ok(project_dirs.config_dir().join("folders.json"))
}

fn load_saved_folders(path: &Path) -> io::Result<(Vec<ProjectFolder>, usize)> {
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

fn load_saved_sidebar_width(path: &Path) -> io::Result<Option<f32>> {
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

#[cfg(test)]
fn save_folder_paths(path: &Path, folders: &[ProjectFolder]) -> io::Result<()> {
    save_folder_config(path, folders, None)
}

fn save_folder_config(
    path: &Path,
    folders: &[ProjectFolder],
    sidebar_width: Option<f32>,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let config = FolderConfig {
        folders: folders.iter().map(|folder| folder.path.clone()).collect(),
        sidebar_width,
    };
    let file = File::create(path)?;
    serde_json::to_writer_pretty(file, &config).map_err(io::Error::other)
}

fn load_startup_folders() -> (Vec<ProjectFolder>, Option<PathBuf>, SharedString) {
    let config_path = match folder_config_path() {
        Ok(path) => path,
        Err(error) => {
            return (
                Vec::new(),
                None,
                format!("Could not locate folder settings: {error}").into(),
            );
        }
    };

    match load_saved_folders(&config_path) {
        Ok((folders, 0)) => (
            folders,
            Some(config_path),
            "Choose a project directory. HTTP Desk will find its .http files recursively.".into(),
        ),
        Ok((folders, unavailable)) => (
            folders,
            Some(config_path),
            format!(
                "Skipped {unavailable} saved {} that could not be opened.",
                if unavailable == 1 {
                    "folder"
                } else {
                    "folders"
                }
            )
            .into(),
        ),
        Err(error) => (
            Vec::new(),
            Some(config_path),
            format!("Could not load saved folders: {error}").into(),
        ),
    }
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

fn display_path(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(relative) = path.strip_prefix(home)
    {
        return format!("~/{}", relative.display());
    }

    path.display().to_string()
}

impl Render for HttpDesk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(folder) = self.active_folder.clone() {
            return self.render_folder(folder, window, cx).into_any_element();
        }

        let viewport_width = window.viewport_size().width;
        let grid_columns = folder_grid_columns(viewport_width.as_f32());
        let container_width = if viewport_width >= px(990.) {
            px(990.)
        } else {
            viewport_width
        };
        let grid_card_width =
            (container_width - px(48.) - px(12.) * (grid_columns - 1)) / px(grid_columns as f32);

        let folder_cards = self
            .folders
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, folder)| {
                self.render_folder_card(folder, index, grid_card_width, cx)
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let folder_list = if self.folder_view == FolderView::Grid {
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap_3()
                .children(folder_cards)
        } else {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .children(folder_cards)
        };

        let folder_count = self.folders.len();
        let folder_count_text = format!(
            "{:02} {}",
            folder_count,
            if folder_count == 1 {
                "FOLDER"
            } else {
                "FOLDERS"
            }
        );

        div()
            .size_full()
            .bg(rgb(0x0b0d12))
            .text_color(rgb(0xeef1f6))
            .flex()
            .flex_col()
            .child(app_titlebar())
            .child(
                div()
                    .flex_1()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(990.))
                            .mx_auto()
                            .px_6()
                            .pt(px(72.))
                            .pb_8()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .size(px(6.))
                                                    .rounded_full()
                                                    .bg(rgb(0xb6f36b)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(0xb6f36b))
                                                    .child("YOUR LOCAL WORKSPACES"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(38.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("Pick up where you left off."),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(500.))
                                            .text_sm()
                                            .text_color(rgb(0x8c95a5))
                                            .child(
                                                "Open a selected folder to browse its HTTP requests. Your files stay on your machine.",
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .child("Selected folders"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(0x697384))
                                                            .child(folder_count_text),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .p(px(3.))
                                                            .rounded_md()
                                                            .border_1()
                                                            .border_color(rgb(0x252b37))
                                                            .bg(rgb(0x11141b))
                                                            .child(
                                                                div()
                                                                    .id("folder-view-list")
                                                                    .role(gpui::Role::Button)
                                                                    .aria_label("List view")
                                                                    .focusable()
                                                                    .size(px(27.))
                                                                    .rounded_sm()
                                                                    .bg(if self.folder_view
                                                                        == FolderView::List
                                                                    {
                                                                        rgb(0x252c37)
                                                                    } else {
                                                                        rgb(0x11141b)
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_sm()
                                                                    .text_color(if self.folder_view
                                                                        == FolderView::List
                                                                    {
                                                                        rgb(0xb6f36b)
                                                                    } else {
                                                                        rgb(0x737d8d)
                                                                    })
                                                                    .cursor_pointer()
                                                                    .on_click(cx.listener(
                                                                        |this, _, _, cx| {
                                                                            this.folder_view =
                                                                                FolderView::List;
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(ui_icon(
                                                                        UiIcon::List,
                                                                        14.,
                                                                        if self.folder_view
                                                                            == FolderView::List
                                                                        {
                                                                            0xb6f36b
                                                                        } else {
                                                                            0x737d8d
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("folder-view-grid")
                                                                    .role(gpui::Role::Button)
                                                                    .aria_label("Grid view")
                                                                    .focusable()
                                                                    .size(px(27.))
                                                                    .rounded_sm()
                                                                    .bg(if self.folder_view
                                                                        == FolderView::Grid
                                                                    {
                                                                        rgb(0x252c37)
                                                                    } else {
                                                                        rgb(0x11141b)
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_sm()
                                                                    .text_color(if self.folder_view
                                                                        == FolderView::Grid
                                                                    {
                                                                        rgb(0xb6f36b)
                                                                    } else {
                                                                        rgb(0x737d8d)
                                                                    })
                                                                    .cursor_pointer()
                                                                    .on_click(cx.listener(
                                                                        |this, _, _, cx| {
                                                                            this.folder_view =
                                                                                FolderView::Grid;
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(ui_icon(
                                                                        UiIcon::Grid,
                                                                        14.,
                                                                        if self.folder_view
                                                                            == FolderView::Grid
                                                                        {
                                                                            0xb6f36b
                                                                        } else {
                                                                            0x737d8d
                                                                        },
                                                                    )),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        if self.folders.is_empty() {
                                            div()
                                                .w_full()
                                                .p_4()
                                                .rounded_lg()
                                                .border_1()
                                                .border_color(rgb(0x272d38))
                                                .bg(rgb(0x11141b))
                                                .text_sm()
                                                .text_color(rgb(0x8c95a5))
                                                .child("No folders selected yet. Add a project folder to get started.")
                                        } else {
                                            folder_list
                                        },
                                    )
                                    .child(
                                        div()
                                            .id("add-folder")
                                            .w_full()
                                            .h(px(54.))
                                            .rounded_lg()
                                            .border_1()
                                            .border_dashed()
                                            .border_color(rgb(0x353d49))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap_2()
                                            .text_sm()
                                            .text_color(rgb(0xc5ccd7))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|_this, _, _, cx| {
                                                let prompt = cx.prompt_for_paths(PathPromptOptions {
                                                    files: false,
                                                    directories: true,
                                                    multiple: false,
                                                    prompt: Some("Choose HTTP project".into()),
                                                });
                                                cx.spawn(async move |this, cx| match prompt.await {
                                                    Ok(Ok(Some(paths))) => {
                                                        if let Some(directory) = paths.first() {
                                                            let result = project_folder_in(directory);
                                                            let _ = this.update(cx, |this, cx| {
                                                                match result {
                                                                    Ok(folder) => {
                                                                        this.folders.retain(|existing| {
                                                                            existing.path != folder.path
                                                                        });
                                                                        this.folders.insert(0, folder);
                                                                        this.status = match this
                                                                            .persist_folders()
                                                                        {
                                                                            Ok(()) => {
                                                                                "Folder added to your list".into()
                                                                            }
                                                                            Err(error) => format!(
                                                                                "Folder added, but could not save the folder list: {error}"
                                                                            )
                                                                            .into(),
                                                                        };
                                                                    }
                                                                    Err(error) => {
                                                                        this.status = format!(
                                                                            "Could not read project: {error}"
                                                                        )
                                                                        .into();
                                                                    }
                                                                }
                                                                cx.notify();
                                                            });
                                                        }
                                                    }
                                                    Ok(Ok(None)) => {
                                                        let _ = this.update(cx, |this, cx| {
                                                            this.status =
                                                                "Folder selection canceled".into();
                                                            cx.notify();
                                                        });
                                                    }
                                                    Ok(Err(error)) => {
                                                        let _ = this.update(cx, |this, cx| {
                                                            this.status = format!(
                                                                "Could not open project picker: {error}"
                                                            )
                                                            .into();
                                                            cx.notify();
                                                        });
                                                    }
                                                    Err(_) => {}
                                                })
                                                .detach();
                                            }))
                                            .child(ui_icon(UiIcon::Plus, 16., 0xc5ccd7))
                                            .child("Add a folder"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x697384))
                                            .text_center()
                                            .child(self.status.clone()),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl HttpDesk {
    fn persist_folders(&self) -> io::Result<()> {
        let config_path = self
            .folder_config_path
            .as_deref()
            .ok_or_else(|| io::Error::other("could not determine the user config directory"))?;

        save_folder_config(config_path, &self.folders, Some(self.sidebar_width))
    }

    fn persist_sidebar_width(&mut self) {
        if let Some(config_path) = self.folder_config_path.as_deref()
            && let Err(error) =
                save_folder_config(config_path, &self.folders, Some(self.sidebar_width))
        {
            self.workspace_notice = Some(format!("Could not save sidebar width: {error}"));
        }
    }

    fn select_request(&mut self, request: Option<HttpRequest>) {
        self.active_request = request;
        self.request_method = self
            .active_request
            .as_ref()
            .map(|request| request.method.clone())
            .unwrap_or_default();
        self.request_url = self
            .active_request
            .as_ref()
            .map(|request| request.url.clone())
            .unwrap_or_default();
        self.request_url_cursor = self.request_url.len();
        self.request_url_selected_all = false;
        self.method_menu_open = false;
    }

    fn insert_request_url_text(&mut self, text: &str) {
        if self.request_url_selected_all {
            self.request_url.clear();
            self.request_url_cursor = 0;
            self.request_url_selected_all = false;
        }

        let text = text.replace('\n', " ").replace('\r', " ");
        self.request_url.insert_str(self.request_url_cursor, &text);
        self.request_url_cursor += text.len();
    }

    fn handle_request_url_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_request.is_none() {
            return;
        }

        let key = event.keystroke.key.to_ascii_lowercase();
        let modifiers = event.keystroke.modifiers;
        let modified = modifiers.control || modifiers.platform;
        let mut changed = false;
        let mut show_execution_notice = false;

        if modified && key == "a" {
            self.request_url_selected_all = !self.request_url.is_empty();
            self.request_url_cursor = self.request_url.len();
            changed = true;
        } else if modified && key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                self.insert_request_url_text(&text);
                changed = true;
            }
        } else {
            match key.as_str() {
                "backspace" if self.request_url_selected_all => {
                    self.request_url.clear();
                    self.request_url_cursor = 0;
                    self.request_url_selected_all = false;
                    changed = true;
                }
                "backspace" if self.request_url_cursor > 0 => {
                    let previous =
                        previous_char_boundary(&self.request_url, self.request_url_cursor);
                    self.request_url
                        .replace_range(previous..self.request_url_cursor, "");
                    self.request_url_cursor = previous;
                    changed = true;
                }
                "delete" if self.request_url_selected_all => {
                    self.request_url.clear();
                    self.request_url_cursor = 0;
                    self.request_url_selected_all = false;
                    changed = true;
                }
                "delete" if self.request_url_cursor < self.request_url.len() => {
                    let next = next_char_boundary(&self.request_url, self.request_url_cursor);
                    self.request_url
                        .replace_range(self.request_url_cursor..next, "");
                    changed = true;
                }
                "left" => {
                    if self.request_url_selected_all {
                        self.request_url_cursor = 0;
                        self.request_url_selected_all = false;
                    } else {
                        self.request_url_cursor =
                            previous_char_boundary(&self.request_url, self.request_url_cursor);
                    }
                    changed = true;
                }
                "right" => {
                    if self.request_url_selected_all {
                        self.request_url_cursor = self.request_url.len();
                        self.request_url_selected_all = false;
                    } else {
                        self.request_url_cursor =
                            next_char_boundary(&self.request_url, self.request_url_cursor);
                    }
                    changed = true;
                }
                "home" => {
                    self.request_url_cursor = 0;
                    self.request_url_selected_all = false;
                    changed = true;
                }
                "end" => {
                    self.request_url_cursor = self.request_url.len();
                    self.request_url_selected_all = false;
                    changed = true;
                }
                "enter" => {
                    show_execution_notice = true;
                    changed = true;
                }
                "escape" if self.request_url_selected_all => {
                    self.request_url_selected_all = false;
                    changed = true;
                }
                _ if !modifiers.alt && !modified => {
                    if let Some(text) = event.keystroke.key_char.as_deref() {
                        if !text.is_empty() {
                            self.insert_request_url_text(text);
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
        }

        if changed {
            window.prevent_default();
            self.workspace_notice = if show_execution_notice {
                Some("Request execution is not connected yet.".to_string())
            } else {
                None
            };
            cx.notify();
        }
    }

    fn render_folder_card(
        &self,
        folder: ProjectFolder,
        index: usize,
        grid_card_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let path = folder.path.clone();
        let name = folder_name(&path);
        let shown_path = display_path(&path);
        let files = folder.http_files.len();
        let requests = folder.request_count;
        let open_folder = cx.listener(move |this, _, _, cx| {
            if let Some(index) = this.folders.iter().position(|folder| folder.path == path) {
                let folder = this.folders.remove(index);
                this.folders.insert(0, folder.clone());
                this.select_request(folder.requests.first().cloned());
                this.expanded_files.clear();
                if let Some(request) = &this.active_request {
                    this.expanded_files.insert(request.file.clone());
                }
                this.file_filter.clear();
                this.request_section = RequestSection::Request;
                this.workspace_notice = None;
                this.active_folder = Some(folder);
                this.status = match this.persist_folders() {
                    Ok(()) => "Folder list saved".into(),
                    Err(error) => {
                        format!("Folder opened, but could not save the folder list: {error}").into()
                    }
                };
            }
            cx.notify();
        });

        let folder_icon = div()
            .size(px(42.))
            .rounded_lg()
            .border_1()
            .border_color(rgb(0x353c48))
            .bg(rgb(0x1b2029))
            .flex()
            .items_center()
            .justify_center()
            .child(ui_icon(UiIcon::Folder, 20., 0xd1bd87));
        let name_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(name),
            )
            .children(if index == 0 {
                vec![
                    div()
                        .px_2()
                        .py(px(2.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(0x303844))
                        .text_xs()
                        .text_color(rgb(0x8c95a5))
                        .child("Last opened"),
                ]
            } else {
                Vec::new()
            });
        let folder_details = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(name_row)
            .child(div().text_xs().text_color(rgb(0x697384)).child(shown_path));
        let folder_meta = div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(rgb(0x8c95a5))
            .child(format!(
                "{files} {}",
                if files == 1 { "file" } else { "files" }
            ))
            .child(div().size(px(3.)).rounded_full().bg(rgb(0x566071)))
            .child(format!(
                "{requests} {}",
                if requests == 1 { "request" } else { "requests" }
            ));
        let arrow = div()
            .pl_2()
            .child(ui_icon(UiIcon::ArrowRight, 16., 0x7d8796));

        let card = if self.folder_view == FolderView::Grid {
            div()
                .id(format!("folder-card-{index}"))
                .w(px(grid_card_width))
                .min_h(px(138.))
                .p_4()
                .rounded_lg()
                .border_1()
                .border_color(rgb(0x272d38))
                .bg(rgb(0x12161e))
                .flex()
                .flex_col()
                .gap_4()
                .cursor_pointer()
                .on_click(open_folder)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(folder_icon)
                        .child(folder_details)
                        .child(arrow),
                )
                .child(
                    div()
                        .w_full()
                        .pt_3()
                        .border_t_1()
                        .border_color(rgb(0x252b37))
                        .child(folder_meta),
                )
                .into_any_element()
        } else {
            div()
                .id(format!("folder-card-{index}"))
                .w_full()
                .min_h(px(76.))
                .px_4()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(rgb(0x272d38))
                .bg(rgb(0x12161e))
                .flex()
                .items_center()
                .gap_4()
                .cursor_pointer()
                .on_click(open_folder)
                .child(folder_icon)
                .child(folder_details)
                .child(folder_meta)
                .child(arrow)
                .into_any_element()
        };

        card
    }

    fn render_folder(
        &self,
        folder: ProjectFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let folder_name = folder_name(&folder.path);
        let folder_path = display_path(&folder.path);
        let sidebar_width =
            clamp_sidebar_width(self.sidebar_width, window.viewport_size().width.as_f32());
        let search_focused = self.search_focus.is_focused(window);
        let request_url_focused = self.request_url_focus.is_focused(window);
        let filter = self.file_filter.trim().to_lowercase();
        let filtered_files = folder
            .http_files
            .iter()
            .map(|file| {
                let file_matches = filter.is_empty() || file.to_lowercase().contains(&filter);
                let requests = requests_for_file(file, &folder.requests, &filter);
                (file.clone(), requests, file_matches)
            })
            .filter(|(_, requests, file_matches)| {
                filter.is_empty() || *file_matches || !requests.is_empty()
            })
            .collect::<Vec<_>>();

        let file_groups = filtered_files
            .iter()
            .enumerate()
            .map(|(file_index, (file, requests, _))| {
                let expanded = !filter.is_empty() || self.expanded_files.contains(file);
                let file_to_toggle = file.clone();
                let mut group = div().w_full().flex().flex_col().gap_0().child(
                    div()
                        .id(format!("file-group-{file_index}"))
                        .w_full()
                        .h(px(34.))
                        .px_2()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_color(rgb(0xbbc3cf))
                        .text_size(px(10.))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0x191e27)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.expanded_files.remove(&file_to_toggle) {
                                this.expanded_files.insert(file_to_toggle.clone());
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(16.))
                                .h(px(16.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .data(include_bytes!("../assets/icons/chevron-right.svg"))
                                        .size(px(12.))
                                        .text_color(rgb(0x778391))
                                        .with_spring(
                                            format!("file-chevron-{file}"),
                                            SpringAnimation::new(SpringConfig::new(
                                                420.0, 42.0, 1.0,
                                            ))
                                            .to(
                                                if expanded {
                                                    std::f32::consts::FRAC_PI_2
                                                } else {
                                                    0.0
                                                },
                                            ),
                                            |icon, angle| {
                                                icon.with_transformation(Transformation::rotate(
                                                    radians(angle),
                                                ))
                                            },
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .size(px(18.))
                                .rounded_sm()
                                .border_1()
                                .border_color(rgb(0x32404d))
                                .bg(rgb(0x18212a))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(7.))
                                .text_color(rgb(0x86b5d4))
                                .child(".H"),
                        )
                        .child(div().flex_1().child(file.clone()))
                        .child(
                            div()
                                .text_size(px(9.))
                                .text_color(rgb(0x657080))
                                .child(requests.len().to_string()),
                        ),
                );

                let request_rows = requests
                    .iter()
                    .enumerate()
                    .map(|(request_index, request)| {
                        let request_to_select = request.clone();
                        let active = self.active_request.as_ref().is_some_and(|selected| {
                            selected.file == request.file && selected.line == request.line
                        });
                        let method_color = match request.method.as_str() {
                            "POST" => 0xe9bd77,
                            "PUT" | "PATCH" => 0x91bcf2,
                            "DELETE" => 0xff8d93,
                            _ => 0x7be0a3,
                        };
                        div()
                            .id(format!("request-{file_index}-{request_index}"))
                            .w_full()
                            .min_h(px(34.))
                            .ml(px(15.))
                            .pl_3()
                            .pr_2()
                            .rounded_sm()
                            .flex()
                            .items_center()
                            .gap_2()
                            .bg(if active { rgb(0x202a24) } else { rgb(0x10131a) })
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x191e27)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_request(Some(request_to_select.clone()));
                                this.request_section = RequestSection::Request;
                                this.workspace_notice = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(34.))
                                    .text_size(px(8.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(method_color))
                                    .child(request.method.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_size(px(9.))
                                    .text_color(if active { rgb(0xe2eadb) } else { rgb(0xaeb7c4) })
                                    .child(request.label.clone()),
                            )
                    })
                    .collect::<Vec<_>>();
                let content_height = requests.len() as f32 * 38.0;
                let target_height = if expanded { content_height } else { 0.0 };
                let file_id = file.clone();
                group = group.child(
                    div()
                        .id(format!("file-requests-{file_id}"))
                        .w_full()
                        .pt_1()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(request_rows)
                        .with_spring(
                            format!("file-requests-animation-{file_id}"),
                            SpringAnimation::new(SpringConfig::new(420.0, 42.0, 1.0))
                                .to(target_height),
                            move |element, height| {
                                let height = height.max(0.0);
                                let opacity = if content_height > 0.0 {
                                    (height / content_height).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                element.h(px(height)).opacity(opacity)
                            },
                        ),
                );

                group
            })
            .collect::<Vec<_>>();

        let request_count_text = format!("{:02}", filtered_files.len());
        let search_hint = if cfg!(target_os = "macos") {
            "⌘ K"
        } else {
            "Ctrl K"
        };
        let active_request = self.active_request.as_ref();
        let request_title = active_request
            .map(|request| request.label.clone())
            .unwrap_or_else(|| "No request selected".to_string());
        let request_context = active_request
            .map(|request| format!("{}  /  line {}", request.file, request.line))
            .unwrap_or_else(|| folder_name.clone());
        let request_method = if active_request.is_some() {
            self.request_method.clone()
        } else {
            "—".to_string()
        };
        let request_url = if active_request.is_some() {
            self.request_url.clone()
        } else {
            "Select a request from the sidebar.".to_string()
        };
        let method_color = match request_method.as_str() {
            "POST" => 0xe9bd77,
            "PUT" | "PATCH" => 0x91bcf2,
            "DELETE" => 0xff8d93,
            "GET" | "HEAD" | "OPTIONS" => 0x7be0a3,
            _ => 0x8c95a5,
        };
        let method_background = match request_method.as_str() {
            "POST" => 0x2d2618,
            "PUT" | "PATCH" => 0x192334,
            "DELETE" => 0x2b1b1d,
            "GET" | "HEAD" | "OPTIONS" => 0x17231e,
            _ => 0x1a1d24,
        };
        let method_options = [
            ("GET", 0x7be0a3, 0x17231e),
            ("POST", 0xe9bd77, 0x2d2618),
            ("PUT", 0x91bcf2, 0x192334),
            ("PATCH", 0x91bcf2, 0x192334),
            ("DELETE", 0xff8d93, 0x2b1b1d),
            ("HEAD", 0x8c95a5, 0x1a1d24),
            ("OPTIONS", 0x8c95a5, 0x1a1d24),
        ]
        .into_iter()
        .map(|(method, color, background)| {
            let method_value = method.to_string();
            let selected = request_method == method;
            div()
                .id(format!("request-method-option-{method}"))
                .role(gpui::Role::Button)
                .aria_label(format!("Use {method} method"))
                .focusable()
                .px_3()
                .py_2()
                .rounded_sm()
                .bg(if selected {
                    rgb(background)
                } else {
                    rgb(0x151922)
                })
                .text_size(px(9.))
                .font_family("monospace")
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(color))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(0x202a24)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_method = method_value.clone();
                    this.method_menu_open = false;
                    this.workspace_notice = None;
                    cx.notify();
                }))
                .child(method)
        })
        .collect::<Vec<_>>();
        let max_url_chars = ((window.viewport_size().width.as_f32() - sidebar_width - 287.) / 6.6)
            .floor()
            .max(8.) as usize;
        let (url_visible_start, url_visible_end) =
            visible_text_range(&self.request_url, self.request_url_cursor, max_url_chars);
        let url_prefix = self
            .request_url
            .get(url_visible_start..self.request_url_cursor)
            .unwrap_or_default()
            .to_string();
        let url_suffix = self
            .request_url
            .get(self.request_url_cursor..url_visible_end)
            .unwrap_or_default()
            .to_string();
        let url_content = div()
            .flex()
            .items_center()
            .overflow_hidden()
            .when(self.request_url.is_empty(), |content| {
                content.text_color(rgb(0x737d8c)).child(request_url.clone())
            })
            .when(
                !self.request_url.is_empty()
                    && self.request_url_selected_all
                    && request_url_focused,
                |content| {
                    content.child(
                        div()
                            .px_1()
                            .rounded_xs()
                            .bg(rgb(0x35452a))
                            .text_color(rgb(0xeef1f6))
                            .child(self.request_url.clone()),
                    )
                },
            )
            .when(
                !self.request_url.is_empty()
                    && (!self.request_url_selected_all || !request_url_focused),
                |content| {
                    content
                        .when(url_visible_start > 0, |content| content.child("…"))
                        .child(url_prefix.clone())
                        .when(request_url_focused, |content| {
                            content.child(div().w(px(1.)).h(px(13.)).bg(rgb(0xb6f36b)))
                        })
                        .child(url_suffix.clone())
                        .when(url_visible_end < self.request_url.len(), |content| {
                            content.child("…")
                        })
                },
            );
        let request_bar = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("request-bar")
                    .w_full()
                    .min_h(px(58.))
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(0x272d38))
                    .bg(rgb(0x11151d))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("request-method-select")
                            .role(gpui::Role::Button)
                            .aria_label("Select HTTP method")
                            .focusable()
                            .w(px(100.))
                            .h(px(36.))
                            .flex_none()
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(method_color))
                            .bg(rgb(method_background))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_size(px(10.))
                            .font_family("monospace")
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(method_color))
                            .cursor_pointer()
                            .hover(|style| style.border_color(rgb(0x536d38)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.active_request.is_some() {
                                    this.method_menu_open = !this.method_menu_open;
                                    this.request_url_selected_all = false;
                                    cx.notify();
                                }
                            }))
                            .child(request_method.clone())
                            .child(
                                div()
                                    .text_color(rgb(0x8c95a5))
                                    .child(if self.method_menu_open { "⌃" } else { "⌄" }),
                            ),
                    )
                    .child(
                        div()
                            .id("request-url-input")
                            .role(gpui::Role::TextInput)
                            .aria_label("Request URL")
                            .aria_value(request_url.clone())
                            .track_focus(&self.request_url_focus)
                            .focusable()
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(36.))
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(if request_url_focused {
                                rgb(0x536d38)
                            } else {
                                rgb(0x252b37)
                            })
                            .bg(rgb(0x0e1117))
                            .flex()
                            .items_center()
                            .font_family("monospace")
                            .text_size(px(11.))
                            .cursor_text()
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.active_request.is_some() {
                                    this.method_menu_open = false;
                                    this.request_url_selected_all = false;
                                    this.request_url_cursor = this.request_url.len();
                                    window.focus(&this.request_url_focus, cx);
                                    cx.notify();
                                }
                            }))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                this.handle_request_url_key(event, window, cx);
                            }))
                            .child(
                                div()
                                    .w_full()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .text_color(if self.request_url.is_empty() {
                                        rgb(0x737d8c)
                                    } else {
                                        rgb(0xdbe1e9)
                                    })
                                    .child(url_content),
                            ),
                    )
                    .child(
                        div()
                            .id("send-request")
                            .role(gpui::Role::Button)
                            .aria_label("Run request")
                            .focusable()
                            .flex_none()
                            .px_4()
                            .h(px(36.))
                            .rounded_md()
                            .bg(rgb(0xb6f36b))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .text_size(px(10.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(0x17200f))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0xc4ff77)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.method_menu_open = false;
                                this.workspace_notice =
                                    Some("Request execution is not connected yet.".to_string());
                                cx.notify();
                            }))
                            .child(ui_icon(UiIcon::ArrowRight, 12., 0x17200f))
                            .child("Run"),
                    ),
            )
            .when(self.method_menu_open, |bar| {
                bar.child(
                    div()
                        .w_full()
                        .px_2()
                        .py_2()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(0x272d38))
                        .bg(rgb(0x11151d))
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(method_options),
                )
            });

        let section_tabs = [
            (RequestSection::Request, "Request"),
            (RequestSection::Headers, "Headers"),
            (RequestSection::Body, "Body"),
        ]
        .into_iter()
        .map(|(section, label)| {
            let selected = self.request_section == section;
            let count = active_request.map(|request| match section {
                RequestSection::Request => None,
                RequestSection::Headers => Some(request.headers.len()),
                RequestSection::Body => None,
            });
            let tab_label = match count.flatten() {
                Some(count) => format!("{label} {count}"),
                None => label.to_string(),
            };

            div()
                .id(format!("request-tab-{label}"))
                .h_full()
                .px_2()
                .border_b_2()
                .border_color(if selected {
                    rgb(0xb6f36b)
                } else {
                    rgb(0x11151d)
                })
                .flex()
                .items_center()
                .text_size(px(10.))
                .text_color(if selected {
                    rgb(0xe4e9f0)
                } else {
                    rgb(0x8c96a5)
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_section = section;
                    cx.notify();
                }))
                .child(tab_label)
        })
        .collect::<Vec<_>>();

        let request_lines = active_request
            .map(|request| match self.request_section {
                RequestSection::Request => request
                    .source_lines
                    .iter()
                    .enumerate()
                    .map(|(index, line)| {
                        let line_number = request.source_start_line + index;
                        let line = if line_number == request.line {
                            format!("{} {}", self.request_method, self.request_url)
                        } else {
                            line.clone()
                        };
                        (line_number, line)
                    })
                    .collect::<Vec<_>>(),
                RequestSection::Headers => request
                    .headers
                    .iter()
                    .enumerate()
                    .map(|(index, line)| (index + 1, line.clone()))
                    .collect::<Vec<_>>(),
                RequestSection::Body => request
                    .body
                    .iter()
                    .enumerate()
                    .map(|(index, line)| (index + 1, line.clone()))
                    .collect::<Vec<_>>(),
            })
            .unwrap_or_default();
        let code_rows = if request_lines.is_empty() {
            vec![
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .text_size(px(10.))
                    .text_color(rgb(0x778391))
                    .child(if active_request.is_none() {
                        "Select a request to inspect its definition."
                    } else {
                        match self.request_section {
                            RequestSection::Request => "No request source is available.",
                            RequestSection::Headers => "This request has no headers.",
                            RequestSection::Body => "This request has no body.",
                        }
                    }),
            ]
        } else {
            request_lines
                .iter()
                .map(|(line_number, line)| {
                    let line_color = if line.trim_start().starts_with("###") {
                        0x778391
                    } else if let Some((method, _)) = request_line(line) {
                        match method.as_str() {
                            "POST" => 0xe9bd77,
                            "PUT" | "PATCH" => 0x91bcf2,
                            "DELETE" => 0xff8d93,
                            _ => 0x7be0a3,
                        }
                    } else {
                        0xb8c1cd
                    };
                    div()
                        .w_full()
                        .flex()
                        .gap_3()
                        .px_3()
                        .py(px(2.))
                        .font_family("monospace")
                        .text_size(px(10.))
                        .child(
                            div()
                                .w(px(28.))
                                .flex_none()
                                .text_right()
                                .text_color(rgb(0x4f5968))
                                .child(line_number.to_string()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_color(rgb(line_color))
                                .child(line.clone()),
                        )
                })
                .collect::<Vec<_>>()
        };
        let header_count = active_request
            .map(|request| request.headers.len())
            .unwrap_or_default();
        let body_type = active_request
            .filter(|request| !request.body.is_empty())
            .map(|request| {
                if request
                    .headers
                    .iter()
                    .any(|header| header.to_ascii_lowercase().contains("application/json"))
                {
                    "json"
                } else {
                    "text"
                }
            })
            .unwrap_or("none");

        div()
            .size_full()
            .bg(rgb(0x0b0d12))
            .text_color(rgb(0xeef1f6))
            .flex()
            .flex_col()
            .child(app_titlebar())
            .child(
                div()
                    .id("workspace-layout")
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .on_key_down(cx.listener(
                        |this, event: &KeyDownEvent, window, cx| {
                            let shortcut = event.keystroke.key.eq_ignore_ascii_case("k")
                                && (event.keystroke.modifiers.control
                                    || event.keystroke.modifiers.platform);
                            if shortcut {
                                window.focus(&this.search_focus, cx);
                                cx.notify();
                            }
                        },
                    ))
                    .child(
                        div()
                            .w(px(sidebar_width))
                            .min_w(px(MIN_SIDEBAR_WIDTH))
                            .h_full()
                            .flex_none()
                            .bg(rgb(0x10131a))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .px_4()
                                    .pt_5()
                                    .pb_4()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(9.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(0x697384))
                                            .child("CURRENT FOLDER"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(folder_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_size(px(9.))
                                            .font_family("monospace")
                                            .text_color(rgb(0x697384))
                                            .child(ui_icon(UiIcon::Folder, 12., 0xb59f6b))
                                            .child(folder_path),
                                    ),
                            )
                            .child(
                                div()
                                    .id("file-search")
                                    .role(gpui::Role::TextInput)
                                    .aria_label("Filter requests")
                                    .track_focus(&self.search_focus)
                                    .focusable()
                                    .h(px(34.))
                                    .mx_3()
                                    .mb_4()
                                    .px_2()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(if search_focused {
                                        rgb(0x536d38)
                                    } else {
                                        rgb(0x2a303b)
                                    })
                                    .bg(rgb(0x151922))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(10.))
                                    .cursor_text()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        window.focus(&this.search_focus, cx);
                                        cx.notify();
                                    }))
                                    .on_key_down(cx.listener(
                                        |this, event: &KeyDownEvent, _, cx| {
                                            if event.keystroke.key == "backspace" {
                                                this.file_filter.pop();
                                            } else if event.keystroke.key == "escape" {
                                                this.file_filter.clear();
                                            } else if !event.keystroke.modifiers.control
                                                && !event.keystroke.modifiers.alt
                                                && !event.keystroke.modifiers.platform
                                                && let Some(text) = &event.keystroke.key_char
                                            {
                                                this.file_filter.push_str(text);
                                            } else {
                                                return;
                                            }
                                            cx.notify();
                                        },
                                    ))
                                    .child(ui_icon(UiIcon::Search, 13., 0x768191))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_color(if self.file_filter.is_empty() {
                                                rgb(0x737d8c)
                                            } else {
                                                rgb(0xeef1f6)
                                            })
                                            .child(if self.file_filter.is_empty() {
                                                "Filter requests...".to_string()
                                            } else {
                                                self.file_filter.clone()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(8.))
                                            .font_family("monospace")
                                            .text_color(rgb(0x687282))
                                            .child(search_hint),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .px_4()
                                    .pb_2()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(9.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0x7d8796))
                                    .child("REQUEST FILES")
                                    .child(
                                        div()
                                            .font_family("monospace")
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgb(0x677180))
                                            .child(request_count_text),
                                    ),
                            )
                            .child(
                                div()
                                    .id("request-files")
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_y_scroll()
                                    .px_2()
                                    .pb_3()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .children(if filtered_files.is_empty() {
                                        vec![
                                            div()
                                                .px_2()
                                                .py_3()
                                                .text_size(px(10.))
                                                .text_color(rgb(0x8c95a5))
                                                .child(if folder.http_files.is_empty() {
                                                    "No .http files found in this folder."
                                                } else {
                                                    "No requests match this filter."
                                                }),
                                        ]
                                    } else {
                                        file_groups
                                    }),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex_none()
                                    .border_t_1()
                                    .border_color(rgb(0x252b37))
                                    .px_3()
                                    .py_3()
                                    .child(
                                        div()
                                            .id("back-to-folders")
                                            .role(gpui::Role::Button)
                                            .aria_label("Back to selected folders")
                                            .focusable()
                                            .w_full()
                                            .h(px(36.))
                                            .px_2()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(rgb(0x303743))
                                            .bg(rgb(0x151922))
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_size(px(10.))
                                            .text_color(rgb(0xc4ccd8))
                                            .cursor_pointer()
                                            .hover(|style| {
                                                style
                                                    .border_color(rgb(0x46513f))
                                                    .text_color(rgb(0xb6f36b))
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.active_folder = None;
                                                cx.notify();
                                            }))
                                            .child(ui_icon(UiIcon::ArrowLeft, 14., 0xc5ccd7))
                                            .child("Back to folders"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("sidebar-resizer")
                            .role(gpui::Role::Splitter)
                            .aria_label("Resize request sidebar")
                            .aria_orientation(gpui::Orientation::Vertical)
                            .aria_numeric_value(sidebar_width as f64)
                            .aria_min_numeric_value(MIN_SIDEBAR_WIDTH as f64)
                            .aria_max_numeric_value(
                                clamp_sidebar_width(
                                    f32::MAX,
                                    window.viewport_size().width.as_f32(),
                                ) as f64,
                            )
                            .focusable()
                            .w(px(7.))
                            .h_full()
                            .flex_none()
                            .bg(rgb(0x10131a))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_col_resize()
                            .hover(|style| style.bg(rgb(0x1a2417)))
                            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                            })
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.persist_sidebar_width();
                                    cx.notify();
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.persist_sidebar_width();
                                    cx.notify();
                                }),
                            )
                            .on_key_down(cx.listener(
                                |this, event: &KeyDownEvent, window, cx| {
                                    let viewport_width = window.viewport_size().width.as_f32();
                                    let maximum =
                                        clamp_sidebar_width(f32::MAX, viewport_width);
                                    let step = if event.keystroke.modifiers.shift {
                                        48.
                                    } else {
                                        16.
                                    };
                                    let next_width = match event.keystroke.key.as_str() {
                                        "left" => Some(this.sidebar_width - step),
                                        "right" => Some(this.sidebar_width + step),
                                        "home" => Some(MIN_SIDEBAR_WIDTH),
                                        "end" => Some(maximum),
                                        _ => None,
                                    };
                                    if let Some(width) = next_width {
                                        this.sidebar_width =
                                            clamp_sidebar_width(width, viewport_width);
                                        this.persist_sidebar_width();
                                        window.prevent_default();
                                        cx.notify();
                                    }
                                },
                            ))
                            .on_drag(
                                SidebarResizeDrag {
                                    start_mouse_x: window.mouse_position().x,
                                    start_width: sidebar_width,
                                },
                                |_, _, _, cx| cx.new(|_| SidebarResizePreview),
                            )
                            .on_drag_move::<SidebarResizeDrag>(cx.listener(
                                |this, event: &DragMoveEvent<SidebarResizeDrag>, window, cx| {
                                    let drag = event.drag(cx);
                                    let delta =
                                        (event.event.position.x - drag.start_mouse_x).as_f32();
                                    this.sidebar_width = clamp_sidebar_width(
                                        drag.start_width + delta,
                                        window.viewport_size().width.as_f32(),
                                    );
                                    cx.notify();
                                },
                            ))
                            .child(
                                div()
                                    .w(px(2.))
                                    .h(px(36.))
                                    .rounded_full()
                                    .bg(rgb(0x353d49)),
                            ),
                    )
                    .child(
                        div()
                            .id("workspace-content")
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .px_8()
                            .py_7()
                                    .child(
                                        div()
                                            .w_full()
                                            .flex_1()
                                            .min_h(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap_4()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .mb_1()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_4()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_2()
                                                            .child(
                                                                div()
                                                                    .text_size(px(9.))
                                                                    .font_family("monospace")
                                                                    .text_color(rgb(0x697384))
                                                                    .child(request_context),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(23.))
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .child(request_title),
                                                            ),
                                                    ),
                                            )
                                            .child(request_bar)
                                            .child(
                                                div()
                                                    .w_full()
                                                    .rounded_lg()
                                                    .border_1()
                                                    .border_color(rgb(0x272d38))
                                                    .bg(rgb(0x11151d))
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .h(px(42.))
                                                            .px_3()
                                                            .border_b_1()
                                                            .border_color(rgb(0x252b37))
                                                            .flex()
                                                            .items_center()
                                                            .gap_3()
                                                            .children(section_tabs),
                                                    )
                                            .child(
                                                div()
                                                    .id("request-code-lines")
                                                    .w_full()
                                                    .max_h(px(300.))
                                                    .overflow_y_scroll()
                                                    .border_t_1()
                                                    .border_color(rgb(0x252b37))
                                                    .bg(rgb(0x0e1117))
                                                    .py_3()
                                                    .flex()
                                                    .flex_col()
                                                    .children(code_rows),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(px(38.))
                                                    .px_3()
                                                    .border_t_1()
                                                    .border_color(rgb(0x252b37))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_size(px(9.))
                                                    .text_color(rgb(0x778191))
                                                    .child(format!("Body  {body_type}"))
                                                    .child(format!("Headers  {header_count}")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .flex_1()
                                            .min_h(px(180.))
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(rgb(0x272d38))
                                            .bg(rgb(0x11151d))
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .h(px(43.))
                                                    .px_4()
                                                    .border_b_1()
                                                    .border_color(rgb(0x252b37))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_3()
                                                            .child(
                                                                div()
                                                                    .text_size(px(10.))
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .child("Response"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px_2()
                                                                    .py(px(1.))
                                                                    .rounded_sm()
                                                                    .border_1()
                                                                    .border_color(rgb(0x303743))
                                                                    .text_size(px(9.))
                                                                    .font_family("monospace")
                                                                    .text_color(rgb(0x8c95a5))
                                                                    .child("Not sent"),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(9.))
                                                            .font_family("monospace")
                                                            .text_color(rgb(0x7e8998))
                                                            .child("JSON"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex_1()
                                                    .min_h(px(0.))
                                                    .p_4()
                                                    .flex()
                                                    .items_start()
                                                    .text_size(px(10.))
                                                    .font_family("monospace")
                                                    .text_color(rgb(0x788292))
                                                    .child(
                                                        "Send a request to see its response. Request execution is not connected yet.",
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.))
                                            .text_color(rgb(0x687281))
                                            .child(self.workspace_notice.clone().unwrap_or_else(
                                                || {
                                                    "Requests are read from the selected .http files."
                                                        .to_string()
                                                },
                                            )),
                                    ),
                            ),
                    ),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let (folders, folder_config_path, status) = load_startup_folders();
        let sidebar_width = folder_config_path
            .as_deref()
            .and_then(|path| load_saved_sidebar_width(path).ok().flatten())
            .unwrap_or(DEFAULT_SIDEBAR_WIDTH);
        let bounds = Bounds::centered(None, size(px(1000.), px(700.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("HTTP Desk".into()),
                    appears_transparent: cfg!(target_os = "windows"),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(move |cx| HttpDesk {
                    folders,
                    active_folder: None,
                    folder_view: FolderView::List,
                    folder_config_path,
                    sidebar_width,
                    file_filter: String::new(),
                    expanded_files: HashSet::new(),
                    active_request: None,
                    request_method: String::new(),
                    request_url: String::new(),
                    request_url_cursor: 0,
                    request_url_selected_all: false,
                    method_menu_open: false,
                    request_section: RequestSection::Request,
                    search_focus: cx.focus_handle(),
                    request_url_focus: cx.focus_handle(),
                    workspace_notice: None,
                    status,
                })
            },
        )
        .expect("failed to open HTTP Desk window");
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::{
        clamp_sidebar_width, folder_grid_columns, http_files_in, http_request_count,
        load_saved_folders, load_saved_sidebar_width, parse_http_requests, project_folder_in,
        requests_for_file, save_folder_config, save_folder_paths, visible_text_range,
    };
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn lists_sorted_http_files_recursively_and_ignores_other_entries() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("http-desk-test-{unique}"));
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("z.http"), "").unwrap();
        fs::write(directory.join("a.http"), "").unwrap();
        fs::write(directory.join("ignore.txt"), "").unwrap();
        fs::write(directory.join(".gitignore"), "ignored.http\nignored-dir/\n").unwrap();
        fs::write(directory.join("ignored.http"), "").unwrap();
        let git = directory.join(".git");
        fs::create_dir(&git).unwrap();
        fs::write(git.join("internal.http"), "").unwrap();
        let ignored_dir = directory.join("ignored-dir");
        fs::create_dir(&ignored_dir).unwrap();
        fs::write(ignored_dir.join("secret.http"), "").unwrap();
        let nested = directory.join("requests");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("users.http"), "").unwrap();

        let result = http_files_in(&directory).unwrap();
        assert_eq!(result, vec!["a.http", "requests/users.http", "z.http"]);

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn counts_http_request_lines_in_selected_folder() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("http-desk-count-test-{unique}"));
        fs::create_dir(&directory).unwrap();
        fs::write(
            directory.join("requests.http"),
            "### list users\nGET https://example.test/users\n\n### create user\nPOST /users\n{}\nGET",
        )
        .unwrap();

        let files = vec!["requests.http".to_string()];
        assert_eq!(http_request_count(&directory, &files).unwrap(), 2);

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn selects_grid_column_count_from_window_width() {
        assert_eq!(folder_grid_columns(1920.0), 3);
        assert_eq!(folder_grid_columns(1200.0), 3);
        assert_eq!(folder_grid_columns(1199.0), 2);
        assert_eq!(folder_grid_columns(1000.0), 2);
    }

    #[test]
    fn clamps_sidebar_width_to_supported_and_responsive_bounds() {
        assert_eq!(clamp_sidebar_width(120.0, 1000.0), 200.0);
        assert_eq!(clamp_sidebar_width(600.0, 1000.0), 520.0);
        assert_eq!(clamp_sidebar_width(600.0, 700.0), 380.0);
        assert_eq!(clamp_sidebar_width(600.0, 300.0), 200.0);
    }

    #[test]
    fn persists_sidebar_width_and_accepts_legacy_folder_config() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("http-desk-sidebar-config-{unique}"));
        let config_path = directory.join("folders.json");

        save_folder_config(&config_path, &[], Some(412.0)).unwrap();
        assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), Some(412.0));

        fs::write(&config_path, r#"{"folders":[],"sidebar_width":640}"#).unwrap();
        assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), None);

        fs::write(&config_path, r#"{"folders":[]}"#).unwrap();
        assert_eq!(load_saved_sidebar_width(&config_path).unwrap(), None);

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn keeps_url_cursor_visible_inside_long_unicode_values() {
        let url = "abçdefghij";
        let cursor = "abçd".len();
        let (start, end) = visible_text_range(url, cursor, 4);

        assert_eq!(&url[start..end], "çdef");
        assert_eq!(&url[start..cursor], "çd");
    }

    #[test]
    fn saves_and_restores_folder_order_with_fresh_http_metadata() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("http-desk-config-test-{unique}"));
        let first = directory.join("first");
        let second = directory.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("users.http"), "GET /users\n").unwrap();
        fs::write(second.join("orders.http"), "GET /orders\n").unwrap();

        let folders = vec![
            project_folder_in(&second).unwrap(),
            project_folder_in(&first).unwrap(),
        ];
        let config_path = directory.join("config/folders.json");
        save_folder_paths(&config_path, &folders).unwrap();

        fs::write(first.join("users.http"), "GET /users\nPOST /users\n").unwrap();
        let (restored, unavailable) = load_saved_folders(&config_path).unwrap();

        assert_eq!(unavailable, 0);
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].path, second);
        assert_eq!(restored[1].path, first);
        assert_eq!(restored[1].request_count, 2);

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn missing_folder_config_starts_with_an_empty_list() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let config_path =
            std::env::temp_dir().join(format!("http-desk-missing-config-{unique}/folders.json"));

        let (folders, unavailable) = load_saved_folders(&config_path).unwrap();

        assert!(folders.is_empty());
        assert_eq!(unavailable, 0);
    }

    #[test]
    fn parses_named_http_requests_with_headers_and_body() {
        let requests = parse_http_requests(
            "users.http",
            "# @baseUrl = https://example.test\n### List users\nGET {{baseUrl}}/users\nAccept: application/json\n\n### Create user\nPOST /users\nContent-Type: application/json\n\n{\"name\":\"Ada\"}\n",
        );

        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].file, "users.http");
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].label, "List users");
        assert_eq!(requests[0].line, 3);
        assert_eq!(requests[0].headers, vec!["Accept: application/json"]);
        assert!(requests[0].body.is_empty());
        assert_eq!(requests[1].method, "POST");
        assert_eq!(requests[1].label, "Create user");
        assert_eq!(requests[1].headers, vec!["Content-Type: application/json"]);
        assert_eq!(requests[1].body, vec![r#"{"name":"Ada"}"#]);
    }

    #[test]
    fn keeps_sidebar_requests_grouped_by_their_source_file() {
        let mut requests = parse_http_requests(
            "auth.http",
            "### Login\nPOST /login\n\n### Logout\nPOST /logout\n",
        );
        requests.extend(parse_http_requests(
            "users.http",
            "### List users\nGET /users\n",
        ));

        assert_eq!(requests_for_file("auth.http", &requests, "").len(), 2);
        assert_eq!(requests_for_file("users.http", &requests, "").len(), 1);
        assert_eq!(requests_for_file("auth.http", &requests, "logout").len(), 1);
        assert!(requests_for_file("users.http", &requests, "logout").is_empty());
    }
}
