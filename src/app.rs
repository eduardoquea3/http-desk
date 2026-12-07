use std::{collections::HashSet, io, path::PathBuf};

use gpui::{
    AnimationExt as _, App, Bounds, Context, DragMoveEvent, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, PathPromptOptions, Render, SharedString,
    SpringAnimation, SpringConfig, StatefulInteractiveElement as _, Transformation, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, radians, rgb, size, svg,
};

use crate::{
    folders::{
        display_path, folder_name, load_saved_folder_view, load_saved_sidebar_width,
        load_startup_folders, project_folder_in, save_folder_config,
    },
    http_requests::{request_line, requests_for_file},
    models::{FolderView, HttpRequest, ProjectFolder, RequestSection},
};

#[path = "views/mod.rs"]
mod views;

actions!(http_desk, [ToggleSidebar]);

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
                    svg()
                        .data(include_bytes!("../assets/icons/app-mark.svg"))
                        .size(px(20.))
                        .text_color(rgb(0xffffff)),
                )
                .child(
                    div().flex().items_center().gap_2().child(
                        div()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("HTTP Desk"),
                    ),
                ),
        )
        .child(window_drag_region())
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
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

pub(crate) fn clamp_sidebar_width(width: f32, viewport_width: f32) -> f32 {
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

pub(crate) fn visible_text_range(text: &str, cursor: usize, max_chars: usize) -> (usize, usize) {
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

pub(crate) fn folder_grid_columns(viewport_width: f32) -> usize {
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
    sidebar_collapsed: bool,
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

impl Render for HttpDesk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(folder) = self.active_folder.clone() {
            self.render_workspace(folder, window, cx).into_any_element()
        } else {
            self.render_home(window, cx).into_any_element()
        }
    }
}

impl HttpDesk {
    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    fn persist_folders(&self) -> io::Result<()> {
        let config_path = self
            .folder_config_path
            .as_deref()
            .ok_or_else(|| io::Error::other("could not determine the user config directory"))?;

        save_folder_config(
            config_path,
            &self.folders,
            Some(self.sidebar_width),
            self.folder_view,
        )
    }

    fn persist_sidebar_width(&mut self) {
        if let Some(config_path) = self.folder_config_path.as_deref()
            && let Err(error) = save_folder_config(
                config_path,
                &self.folders,
                Some(self.sidebar_width),
                self.folder_view,
            )
        {
            self.workspace_notice = Some(format!("Could not save sidebar width: {error}"));
        }
    }

    fn set_folder_view(&mut self, folder_view: FolderView) {
        self.folder_view = folder_view;
        if let Err(error) = self.persist_folders() {
            self.status = format!("Could not save folder view: {error}").into();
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
                    Ok(()) => "Lista de carpetas guardada".into(),
                    Err(error) => {
                        format!("Carpeta abierta, pero no se pudo guardar la lista: {error}").into()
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
                        .child("Último acceso"),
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
                if files == 1 { "archivo" } else { "archivos" }
            ))
            .child(div().size(px(3.)).rounded_full().bg(rgb(0x566071)))
            .child(format!(
                "{requests} {}",
                if requests == 1 {
                    "solicitud"
                } else {
                    "solicitudes"
                }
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
}

pub(crate) fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.bind_keys([KeyBinding::new("ctrl-b", ToggleSidebar, Some("Workspace"))]);
        let (folders, folder_config_path, status) = load_startup_folders();
        let sidebar_width = folder_config_path
            .as_deref()
            .and_then(|path| load_saved_sidebar_width(path).ok().flatten())
            .unwrap_or(DEFAULT_SIDEBAR_WIDTH);
        let folder_view = folder_config_path
            .as_deref()
            .and_then(|path| load_saved_folder_view(path).ok())
            .unwrap_or_default();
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
                    folder_view,
                    folder_config_path,
                    sidebar_width,
                    sidebar_collapsed: false,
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
                    status: status.into(),
                })
            },
        )
        .expect("failed to open HTTP Desk window");
        cx.activate(true);
    });
}
