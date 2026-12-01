use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::{
    App, Bounds, Context, InteractiveElement as _, IntoElement, PathPromptOptions, Render,
    SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size, svg,
};

#[derive(Clone)]
struct ProjectFolder {
    path: PathBuf,
    http_files: Vec<String>,
    request_count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FolderView {
    List,
    Grid,
}

#[derive(Clone, Copy)]
enum UiIcon {
    Folder,
    List,
    Grid,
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

fn http_request_count(directory: &Path, files: &[String]) -> io::Result<usize> {
    let mut count = 0;

    for file in files {
        let contents = fs::read_to_string(directory.join(file))?;
        count += contents
            .lines()
            .filter(|line| {
                let mut parts = line.split_whitespace();
                let Some(method) = parts.next() else {
                    return false;
                };
                if parts.next().is_none() {
                    return false;
                }

                matches!(
                    method.to_ascii_uppercase().as_str(),
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
                )
            })
            .count();
    }

    Ok(count)
}

fn project_folder_in(directory: &Path) -> io::Result<ProjectFolder> {
    let http_files = http_files_in(directory)?;
    let request_count = http_request_count(directory, &http_files)?;

    Ok(ProjectFolder {
        path: directory.to_path_buf(),
        http_files,
        request_count,
    })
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
            return self.render_folder(folder, cx).into_any_element();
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
                                                                        this.status =
                                                                            "Folder added to your list".into();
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
                this.active_folder = Some(folder);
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

    fn render_folder(&self, folder: ProjectFolder, cx: &mut Context<Self>) -> impl IntoElement {
        let path = folder.path.clone();
        let name = folder_name(&path);
        let shown_path = display_path(&path);
        let files = folder
            .http_files
            .iter()
            .map(|file| {
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x272d38))
                    .bg(rgb(0x12161e))
                    .text_sm()
                    .text_color(rgb(0xbac3cf))
                    .child(file.clone())
            })
            .collect::<Vec<_>>();

        div()
            .size_full()
            .bg(rgb(0x0b0d12))
            .text_color(rgb(0xeef1f6))
            .flex()
            .flex_col()
            .child(app_titlebar())
            .child(
                div()
                    .w_full()
                    .h(px(58.))
                    .px_6()
                    .border_b_1()
                    .border_color(rgb(0x252b37))
                    .bg(rgb(0x0f1219))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("back-to-folders")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .text_sm()
                            .text_color(rgb(0xc5ccd7))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_folder = None;
                                cx.notify();
                            }))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(ui_icon(UiIcon::ArrowLeft, 14., 0xc5ccd7))
                            .child("Selected folders"),
                    ),
            )
            .child(
                div().flex_1().child(
                    div()
                        .w_full()
                        .max_w(px(990.))
                        .mx_auto()
                        .px_6()
                        .pt(px(56.))
                        .pb_8()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(div().text_xs().text_color(rgb(0x697384)).child(shown_path))
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(name),
                        )
                        .child(div().text_sm().text_color(rgb(0x8c95a5)).child(format!(
                            "{} .http {} · {} {}",
                            folder.http_files.len(),
                            if folder.http_files.len() == 1 {
                                "file"
                            } else {
                                "files"
                            },
                            folder.request_count,
                            if folder.request_count == 1 {
                                "request"
                            } else {
                                "requests"
                            }
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(if files.is_empty() {
                                    vec![
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0x8c95a5))
                                            .child("No .http request files found in this folder."),
                                    ]
                                } else {
                                    files
                                }),
                        ),
                ),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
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
            |_, cx| {
                cx.new(|_| HttpDesk {
                    folders: Vec::new(),
                    active_folder: None,
                    folder_view: FolderView::List,
                    status:
                        "Choose a project directory. HTTP Desk will find its .http files recursively."
                            .into(),
                })
            },
        )
        .expect("failed to open HTTP Desk window");
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::{folder_grid_columns, http_files_in, http_request_count};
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
}
