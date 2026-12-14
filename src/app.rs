use std::{
    collections::HashSet,
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

use gpui::{
    AnimationExt as _, App, Bounds, Context, DragMoveEvent, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, PathPromptOptions, Render, SharedString,
    SpringAnimation, SpringConfig, StatefulInteractiveElement as _, Transformation, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, radians, size, svg,
};

use crate::{
    folders::{
        display_path, folder_name, load_saved_appearance, load_saved_folder_view,
        load_saved_sidebar_width, load_startup_folders, project_folder_in, save_folder_config,
    },
    http_requests::{request_line, requests_for_file, update_request},
    models::{
        AppearanceSettings, FolderView, HttpRequest, MAX_FONT_SIZE, MIN_FONT_SIZE, ProjectFolder,
        RequestSection, SettingsTab, Theme,
    },
    theme::{self, fs, rgb},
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
    Settings,
    Edit,
    ChevronDown,
    Check,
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
        UiIcon::Settings => include_bytes!("../assets/icons/settings.svg"),
        UiIcon::Edit => include_bytes!("../assets/icons/edit.svg"),
        UiIcon::ChevronDown => include_bytes!("../assets/icons/chevron-down.svg"),
        UiIcon::Check => include_bytes!("../assets/icons/check.svg"),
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

fn app_titlebar(
    folder_badge: Option<String>,
    on_settings: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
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
                            .text_size(fs(13.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("HTTP Desk"),
                    ),
                )
                .when_some(folder_badge, |row, name| {
                    row.child(
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(0x32404d))
                            .bg(rgb(0x18212a))
                            .text_size(fs(10.))
                            .text_color(rgb(0x86b5d4))
                            .child(name),
                    )
                }),
        )
        .child(window_drag_region())
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .child(
                    div()
                        .id("open-settings")
                        .role(gpui::Role::Button)
                        .aria_label("Open settings")
                        .focusable()
                        .occlude()
                        .w(px(46.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0x252b37)))
                        .on_click(on_settings)
                        .child(ui_icon(UiIcon::Settings, 14., 0xe4e9f0)),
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
    settings_open: bool,
    settings_tab: SettingsTab,
    font_menu_open: bool,
    font_menu_closed_at: Option<Instant>,
    system_fonts: Vec<String>,
    appearance: AppearanceSettings,
    request_section: RequestSection,
    search_focus: FocusHandle,
    request_url_focus: FocusHandle,
    request_title: String,
    request_title_selected_all: bool,
    request_title_editing: bool,
    request_title_focus: FocusHandle,
    workspace_focus: FocusHandle,
    workspace_notice: Option<String>,
    status: SharedString,
}

impl Render for HttpDesk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(folder) = self.active_folder.clone() {
            // Key contexts only dispatch along the focus path, so keep focus inside the workspace.
            if window.focused(cx).is_none() {
                window.focus(&self.workspace_focus, cx);
            }
            self.render_workspace(folder, window, cx).into_any_element()
        } else {
            self.render_home(window, cx).into_any_element()
        }
    }
}

impl HttpDesk {
    fn open_settings(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = !self.settings_open;
        self.font_menu_open = false;
        cx.notify();
    }

    fn update_appearance(
        &mut self,
        change: impl FnOnce(&mut AppearanceSettings),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.appearance);
        theme::apply(&self.appearance);
        if let Err(error) = self.persist_folders() {
            self.workspace_notice = Some(format!("Could not save appearance: {error}"));
        }
        cx.notify();
    }

    fn render_settings_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.settings_tab;
        let nav = [
            (SettingsTab::Appearance, "Appearance"),
            (SettingsTab::Shortcuts, "Keyboard shortcuts"),
        ]
        .into_iter()
        .map(|(target, label)| {
            let selected = target == tab;
            div()
                .id(format!("settings-nav-{label}"))
                .role(gpui::Role::Button)
                .aria_label(label)
                .focusable()
                .w_full()
                .h(px(34.))
                .px_3()
                .rounded_md()
                .flex()
                .items_center()
                .text_size(fs(11.))
                .bg(if selected {
                    rgb(0x1a2417)
                } else {
                    rgb(0x11151d)
                })
                .text_color(if selected {
                    rgb(0xb6f36b)
                } else {
                    rgb(0xaeb7c4)
                })
                .cursor_pointer()
                .hover(|style| style.bg(rgb(0x191e27)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_tab = target;
                    this.font_menu_open = false;
                    cx.notify();
                }))
                .child(label)
        })
        .collect::<Vec<_>>();

        let (title, content) = match tab {
            SettingsTab::Appearance => (
                "Appearance",
                self.render_appearance_settings(cx).into_any_element(),
            ),
            SettingsTab::Shortcuts => (
                "Keyboard shortcuts",
                render_shortcut_settings().into_any_element(),
            ),
        };

        // The overlay starts below the 40px app bar so window controls stay usable.
        div()
            .id("settings-backdrop")
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .bg(gpui::rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("settings-modal")
                    .role(gpui::Role::Dialog)
                    .aria_label("Settings")
                    .w(px(680.))
                    .h(px(440.))
                    .max_w_full()
                    .max_h_full()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(0x272d38))
                    .bg(rgb(0x11151d))
                    .overflow_hidden()
                    .flex()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .w(px(190.))
                            .h_full()
                            .flex_none()
                            .border_r_1()
                            .border_color(rgb(0x252b37))
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .h(px(40.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(ui_icon(UiIcon::Settings, 14., 0xe4e9f0))
                                    .child(
                                        div()
                                            .text_size(fs(13.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("Settings"),
                                    ),
                            )
                            .children(nav),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .h(px(48.))
                                    .px_5()
                                    .flex_none()
                                    .border_b_1()
                                    .border_color(rgb(0x252b37))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(fs(13.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .id("close-settings")
                                            .role(gpui::Role::Button)
                                            .aria_label("Close settings")
                                            .focusable()
                                            .size(px(28.))
                                            .rounded_md()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|style| style.bg(rgb(0x252b37)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.settings_open = false;
                                                cx.notify();
                                            }))
                                            .child(ui_icon(UiIcon::WindowClose, 10., 0xbac3cf)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-content")
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_y_scroll()
                                    .p_5()
                                    .flex()
                                    .flex_col()
                                    .gap_5()
                                    .child(content),
                            ),
                    ),
            )
    }

    fn render_appearance_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = &self.appearance;

        let themes = [(Theme::Dark, "Dark"), (Theme::Light, "Light")]
            .into_iter()
            .map(|(theme, label)| {
                settings_option(
                    format!("settings-theme-{label}"),
                    label,
                    appearance.theme == theme,
                    None,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.update_appearance(|appearance| appearance.theme = theme, cx);
                }))
            })
            .collect::<Vec<_>>();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_5()
            .child(settings_group(
                "Theme",
                "Switch between the dark and light color schemes.",
                div().flex().flex_wrap().gap_2().children(themes),
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(settings_heading(
                        "Font size",
                        format!(
                            "Adjust the interface font size ({MIN_FONT_SIZE}-{MAX_FONT_SIZE}px)."
                        ),
                    ))
                    .child(self.render_font_size_stepper(cx)),
            )
            .child(settings_group(
                "Font family",
                "Code and URLs always use the monospace font.",
                self.render_font_family_select(cx),
            ))
    }

    fn render_font_size_stepper(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.appearance.font_size;
        let step =
            |id: &'static str, label: &'static str, icon: UiIcon, delta: i32, enabled: bool| {
                div()
                    .id(id)
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .focusable()
                    .w(px(38.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(enabled, |button| {
                        button
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x191e27)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.update_appearance(
                                    |appearance| {
                                        appearance.font_size = (appearance.font_size as i32 + delta)
                                            .clamp(MIN_FONT_SIZE as i32, MAX_FONT_SIZE as i32)
                                            as u32;
                                    },
                                    cx,
                                );
                            }))
                    })
                    .child(ui_icon(
                        icon,
                        12.,
                        if enabled { 0xc4ccd8 } else { 0x4f5968 },
                    ))
            };

        div()
            .h(px(38.))
            .flex_none()
            .flex()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(0x272d38))
            .bg(rgb(0x151922))
            .overflow_hidden()
            .child(step(
                "font-size-decrease",
                "Decrease font size",
                UiIcon::WindowMinimize,
                -1,
                size > MIN_FONT_SIZE,
            ))
            .child(
                div()
                    .h_full()
                    .w(px(76.))
                    .border_x_1()
                    .border_color(rgb(0x272d38))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        div()
                            .text_size(fs(12.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(size.to_string()),
                    )
                    .child(
                        div()
                            .text_size(fs(10.))
                            .text_color(rgb(0x778391))
                            .child("px"),
                    ),
            )
            .child(step(
                "font-size-increase",
                "Increase font size",
                UiIcon::Plus,
                1,
                size < MAX_FONT_SIZE,
            ))
    }

    fn render_font_family_select(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.font_menu_open;
        let current = self.appearance.font_family.clone();
        let label = current
            .clone()
            .unwrap_or_else(|| "System default".to_string());

        let rows = open.then(|| {
            std::iter::once(None)
                .chain(self.system_fonts.iter().cloned().map(Some))
                .enumerate()
                .map(|(index, family)| {
                    let selected = family == current;
                    let name = family
                        .clone()
                        .unwrap_or_else(|| "System default".to_string());
                    div()
                        .id(format!("font-option-{index}"))
                        .role(gpui::Role::Button)
                        .aria_label(name.clone())
                        .focusable()
                        .w_full()
                        .h(px(32.))
                        .flex_none()
                        .px_3()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(fs(11.))
                        .bg(if selected {
                            rgb(0x1a2417)
                        } else {
                            rgb(0x0e1117)
                        })
                        .text_color(if selected {
                            rgb(0xb6f36b)
                        } else {
                            rgb(0xc4ccd8)
                        })
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0x191e27)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.font_menu_open = false;
                            this.update_appearance(
                                |appearance| appearance.font_family = family.clone(),
                                cx,
                            );
                        }))
                        .child(name)
                        .when(selected, |row| {
                            row.child(ui_icon(UiIcon::Check, 12., 0xb6f36b))
                        })
                })
                .collect::<Vec<_>>()
        });

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(
                        div()
                            .id("font-family-select")
                            .role(gpui::Role::Button)
                            .aria_label("Select font family")
                            .focusable()
                            .w_full()
                            .h(px(40.))
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(if open { rgb(0x536d38) } else { rgb(0x272d38) })
                            .bg(rgb(0x0e1117))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(fs(11.))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                // The press that closes the layer from outside also lands
                                // here as a click; don't reopen it right away.
                                let just_closed = this
                                    .font_menu_closed_at
                                    .is_some_and(|at| at.elapsed() < Duration::from_millis(250));
                                if this.font_menu_open {
                                    this.font_menu_open = false;
                                } else if !just_closed {
                                    this.font_menu_open = true;
                                    // Enumerated once, on first open: the platform query is not free.
                                    if this.system_fonts.is_empty() {
                                        this.system_fonts = cx
                                            .text_system()
                                            .all_font_names()
                                            .into_iter()
                                            .filter(|name| !name.starts_with(['.', '@']))
                                            .collect();
                                    }
                                }
                                cx.notify();
                            }))
                            .child(label)
                            .child(ui_icon(UiIcon::ChevronDown, 14., 0x8c95a5)),
                    )
                    .when_some(rows, |select, rows| {
                        // Deferred so the list paints above the modal instead of taking space in it.
                        select.child(
                            gpui::deferred(
                                div()
                                    .id("font-family-list")
                                    .absolute()
                                    .top(px(44.))
                                    .left_0()
                                    .w_full()
                                    .max_h(px(240.))
                                    .overflow_y_scroll()
                                    .occlude()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(rgb(0x303743))
                                    .bg(rgb(0x0e1117))
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                        this.font_menu_open = false;
                                        this.font_menu_closed_at = Some(Instant::now());
                                        cx.notify();
                                    }))
                                    .children(rows),
                            )
                            .with_priority(10),
                        )
                    }),
            )
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_3()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x252b37))
                    .text_size(fs(12.))
                    .text_color(rgb(0xc4ccd8))
                    .when_some(current, |preview, family| preview.font_family(family))
                    .child("The quick brown fox jumps over the lazy dog"),
            )
            .when(!self.system_fonts.is_empty(), |select| {
                select.child(
                    div()
                        .text_size(fs(10.))
                        .text_color(rgb(0x778391))
                        .child(format!(
                            "{} installed fonts available",
                            self.system_fonts.len()
                        )),
                )
            })
    }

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
            &self.appearance,
        )
    }

    fn persist_sidebar_width(&mut self) {
        if let Some(config_path) = self.folder_config_path.as_deref()
            && let Err(error) = save_folder_config(
                config_path,
                &self.folders,
                Some(self.sidebar_width),
                self.folder_view,
                &self.appearance,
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

    fn save_active_request(&mut self) {
        let (Some(folder), Some(request)) =
            (self.active_folder.clone(), self.active_request.clone())
        else {
            self.workspace_notice = Some("Select a request before saving.".to_string());
            return;
        };

        let url = self.request_url.trim().to_string();
        if url.is_empty() || url.contains(char::is_whitespace) {
            self.workspace_notice = Some("The URL cannot be empty or contain spaces.".to_string());
            return;
        }

        let title = self.request_title.trim().to_string();
        if title.is_empty() {
            self.workspace_notice = Some("The title cannot be empty.".to_string());
            return;
        }
        let new_title = (title != request.label).then_some(title.as_str());

        let path = folder.path.join(&request.file);
        let result = std::fs::read_to_string(&path).and_then(|contents| {
            update_request(
                &contents,
                request.line,
                request.source_start_line,
                new_title,
                &self.request_method,
                &url,
            )
            .ok_or_else(|| io::Error::other("the request line no longer exists"))
        });
        let (updated, saved_line) = match result {
            Ok(result) => result,
            Err(error) => {
                self.workspace_notice = Some(format!("Could not save {}: {error}", request.file));
                return;
            }
        };
        if let Err(error) = std::fs::write(&path, updated) {
            self.workspace_notice = Some(format!("Could not save {}: {error}", request.file));
            return;
        }

        match project_folder_in(&folder.path) {
            Ok(reloaded) => {
                let saved = reloaded
                    .requests
                    .iter()
                    .find(|candidate| {
                        candidate.file == request.file && candidate.line == saved_line
                    })
                    .cloned();
                if let Some(entry) = self
                    .folders
                    .iter_mut()
                    .find(|entry| entry.path == reloaded.path)
                {
                    *entry = reloaded.clone();
                }
                self.active_folder = Some(reloaded);
                self.select_request(saved);
                self.workspace_notice = Some(format!("Saved {}.", request.file));
            }
            Err(error) => {
                self.workspace_notice = Some(format!("Saved, but reloading failed: {error}"));
            }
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
        self.request_title = self
            .active_request
            .as_ref()
            .map(|request| request.label.clone())
            .unwrap_or_default();
        self.request_title_selected_all = false;
        self.request_title_editing = false;
        self.method_menu_open = false;
    }

    fn handle_request_title_key(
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
        let mut inserted: Option<String> = None;

        if modified && key == "a" {
            self.request_title_selected_all = !self.request_title.is_empty();
        } else if modified && key == "v" {
            inserted = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .map(|text| text.replace(['\n', '\r'], " "));
            if inserted.is_none() {
                return;
            }
        } else if modified || modifiers.alt {
            return;
        } else {
            match key.as_str() {
                "backspace" | "delete" if self.request_title_selected_all => {
                    self.request_title.clear();
                    self.request_title_selected_all = false;
                }
                "backspace" => {
                    if self.request_title.pop().is_none() {
                        return;
                    }
                }
                "escape" if self.request_title_selected_all => {
                    self.request_title_selected_all = false;
                }
                "escape" | "enter" => {
                    self.request_title_editing = false;
                }
                _ => match event.keystroke.key_char.as_deref() {
                    Some(text) if !text.is_empty() && key != "enter" => {
                        inserted = Some(text.to_string());
                    }
                    _ => return,
                },
            }
        }

        if let Some(text) = inserted {
            if self.request_title_selected_all {
                self.request_title.clear();
                self.request_title_selected_all = false;
            }
            self.request_title.push_str(&text);
        }
        window.prevent_default();
        self.workspace_notice = None;
        cx.notify();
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
                this.request_section = RequestSection::Headers;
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
            .flex_none()
            .rounded_lg()
            .border_1()
            .border_color(rgb(0x353c48))
            .bg(rgb(0x1b2029))
            .flex()
            .items_center()
            .justify_center()
            .child(ui_icon(UiIcon::Folder, 20., 0xd1bd87));
        let name_row = div()
            .w_full()
            .min_w(px(0.))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(fs(13.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(name),
            )
            .children(if index == 0 {
                vec![
                    div()
                        .flex_none()
                        .px_2()
                        .py(px(2.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(0x303844))
                        .text_size(fs(11.))
                        .text_color(rgb(0x8c95a5))
                        .child("Último acceso"),
                ]
            } else {
                Vec::new()
            });
        let folder_details = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_1()
            .child(name_row)
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(fs(11.))
                    .text_color(rgb(0x697384))
                    .child(shown_path),
            );
        let folder_meta = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .text_size(fs(11.))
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
            .flex_none()
            .child(ui_icon(UiIcon::ArrowRight, 16., 0x7d8796));

        let card = if self.folder_view == FolderView::Grid {
            div()
                .id(format!("folder-card-{index}"))
                .w(px(grid_card_width))
                .p_4()
                .rounded_lg()
                .border_1()
                .border_color(rgb(0x272d38))
                .bg(rgb(0x12161e))
                .flex()
                .flex_col()
                .gap_3()
                .cursor_pointer()
                .hover(|style| style.border_color(rgb(0x3a4352)).bg(rgb(0x151a23)))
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
                .hover(|style| style.border_color(rgb(0x3a4352)).bg(rgb(0x151a23)))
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
        let appearance = folder_config_path
            .as_deref()
            .and_then(|path| load_saved_appearance(path).ok())
            .unwrap_or_default();
        theme::apply(&appearance);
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
                    settings_open: false,
                    settings_tab: SettingsTab::Appearance,
                    font_menu_open: false,
                    font_menu_closed_at: None,
                    system_fonts: Vec::new(),
                    appearance,
                    request_section: RequestSection::Headers,
                    search_focus: cx.focus_handle(),
                    request_url_focus: cx.focus_handle(),
                    request_title: String::new(),
                    request_title_selected_all: false,
                    request_title_editing: false,
                    request_title_focus: cx.focus_handle(),
                    workspace_focus: cx.focus_handle(),
                    workspace_notice: None,
                    status: status.into(),
                })
            },
        )
        .expect("failed to open HTTP Desk window");
        cx.activate(true);
    });
}

const SHORTCUTS: [(&str, &[&str]); 8] = [
    ("Toggle sidebar", &["Ctrl", "B"]),
    ("Focus request filter", &["Ctrl", "K"]),
    ("Select all in a text field", &["Ctrl", "A"]),
    ("Paste into a text field", &["Ctrl", "V"]),
    ("Move to the start of the URL", &["Home"]),
    ("Move to the end of the URL", &["End"]),
    ("Confirm title edit", &["Enter"]),
    ("Clear filter / cancel selection", &["Esc"]),
];

fn settings_option(
    id: String,
    label: &str,
    selected: bool,
    family: Option<&str>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label.to_string())
        .focusable()
        .h(px(32.))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(if selected {
            rgb(0x536d38)
        } else {
            rgb(0x272d38)
        })
        .bg(if selected {
            rgb(0x1a2417)
        } else {
            rgb(0x151922)
        })
        .flex()
        .items_center()
        .text_size(fs(11.))
        .text_color(if selected {
            rgb(0xb6f36b)
        } else {
            rgb(0xc4ccd8)
        })
        .cursor_pointer()
        .hover(|style| style.border_color(rgb(0x46513f)))
        .when_some(family.map(str::to_string), |option, family| {
            option.font_family(family)
        })
        .child(label.to_string())
}

fn settings_heading(title: &'static str, description: String) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(fs(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .child(title),
        )
        .child(
            div()
                .text_size(fs(10.))
                .text_color(rgb(0x778391))
                .child(description),
        )
}

fn settings_group(
    title: &'static str,
    description: &'static str,
    content: impl IntoElement,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(settings_heading(title, description.to_string()))
        .child(content)
}

fn render_shortcut_settings() -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .children(
            SHORTCUTS
                .into_iter()
                .enumerate()
                .map(|(index, (name, keys))| {
                    div()
                        .id(format!("shortcut-{index}"))
                        .w_full()
                        .h(px(40.))
                        .border_b_1()
                        .border_color(rgb(0x1d222c))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(fs(11.))
                                .text_color(rgb(0xc4ccd8))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .children(keys.iter().map(|key| {
                                    div()
                                        .min_w(px(24.))
                                        .h(px(22.))
                                        .px_2()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(rgb(0x303743))
                                        .bg(rgb(0x0e1117))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family("monospace")
                                        .text_size(fs(10.))
                                        .text_color(rgb(0xe4e9f0))
                                        .child(*key)
                                })),
                        )
                }),
        )
}
