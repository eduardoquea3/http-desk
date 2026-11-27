use std::path::Path;

use gpui::{
    App, Bounds, Context, IntoElement, PathPromptOptions, Render, SharedString, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};

struct HttpDesk {
    project: Option<String>,
    requests: Vec<String>,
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
            && path.extension().is_some_and(|extension| extension == "http")
        {
            if let Ok(relative) = path.strip_prefix(directory) {
                files.push(relative.display().to_string());
            }
        }
    }
    files.sort();
    Ok(files)
}

impl Render for HttpDesk {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x111827))
            .text_color(rgb(0xe5e7eb))
            .p_8()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("HTTP Desk"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x9ca3af))
                            .child("A lightweight REST client"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Choose a project directory"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x9ca3af))
                            .child("Select a folder to find its .http request files."),
                    )
                    .child(
                        div()
                            .id("choose-project")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(0x2563eb))
                            .text_color(rgb(0xffffff))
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
                                        if let Some(path) = paths.first() {
                                            let directory = path.clone();
                                            let project = directory.display().to_string();
                                            let result = http_files_in(&directory);
                                            let _ = this.update(cx, |this, _| match result {
                                                Ok(requests) => {
                                                    this.project = Some(project);
                                                    this.requests = requests;
                                                    this.status = "Project loaded".into();
                                                }
                                                Err(error) => {
                                                    this.status =
                                                        format!("Could not read project: {error}")
                                                            .into();
                                                }
                                            });
                                        }
                                    }
                                    Ok(Ok(None)) => {
                                        let _ = this.update(cx, |this, _| {
                                            this.status = "Project selection canceled".into();
                                        });
                                    }
                                    Ok(Err(error)) => {
                                        let _ = this.update(cx, |this, _| {
                                            this.status =
                                                format!("Could not open project picker: {error}")
                                                    .into();
                                        });
                                    }
                                    Err(_) => {}
                                })
                                .detach();
                            }))
                            .child("Select project folder"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .p_4()
                    .rounded_md()
                    .bg(rgb(0x0b1220))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div().text_sm().text_color(rgb(0x9ca3af)).child(
                            self.project
                                .clone()
                                .unwrap_or_else(|| "No project selected".to_string()),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(if self.project.is_none() {
                                vec![
                                    div()
                                        .text_sm()
                                        .text_color(rgb(0x6b7280))
                                        .child("Select a project to list its .http files."),
                                ]
                            } else if self.requests.is_empty() {
                                vec![
                                    div()
                                        .text_sm()
                                        .text_color(rgb(0x6b7280))
                                        .child("No .http request files found in this directory."),
                                ]
                            } else {
                                self.requests
                                    .iter()
                                    .map(|request| div().text_sm().child(request.clone()))
                                    .collect()
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x9ca3af))
                            .child(self.status.clone()),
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
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| HttpDesk {
                    project: None,
                    requests: Vec::new(),
                    status: "Ready".into(),
                })
            },
        )
        .expect("failed to open HTTP Desk window");
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::http_files_in;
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
}
