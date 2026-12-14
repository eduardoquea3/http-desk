use super::super::*;

impl HttpDesk {
    pub(crate) fn render_workspace(
        &self,
        folder: ProjectFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let folder_name = folder_name(&folder.path);
        let sidebar_width =
            clamp_sidebar_width(self.sidebar_width, window.viewport_size().width.as_f32());
        let visible_sidebar_width = if self.sidebar_collapsed {
            0.0
        } else {
            sidebar_width
        };
        let sidebar_target_width = if self.sidebar_collapsed {
            0.0
        } else {
            sidebar_width + 7.0
        };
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
                let file_stem = std::path::Path::new(file)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| file.clone());
                let file_badge = file_stem.chars().take(2).collect::<String>().to_uppercase();
                let mut group = div().w_full().flex().flex_col().gap_0().child(
                    div()
                        .id(format!("file-group-{file_index}"))
                        .group(format!("file-group-{file_index}"))
                        .w_full()
                        .h(px(34.))
                        .px_2()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_color(rgb(0xbbc3cf))
                        .text_size(fs(10.))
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
                                .relative()
                                .size(px(20.))
                                .flex_none()
                                .rounded_sm()
                                .border_1()
                                .border_color(rgb(0x32404d))
                                .bg(rgb(0x18212a))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(fs(8.))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(0x86b5d4))
                                        .group_hover(format!("file-group-{file_index}"), |style| {
                                            style.opacity(0.)
                                        })
                                        .child(file_badge),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .opacity(0.)
                                        .group_hover(format!("file-group-{file_index}"), |style| {
                                            style.opacity(1.)
                                        })
                                        .child(
                                            svg()
                                                .data(include_bytes!(
                                                    "../../assets/icons/chevron-right.svg"
                                                ))
                                                .size(px(12.))
                                                .text_color(rgb(0xc4ccd8))
                                                .with_spring(
                                                    format!("file-chevron-{file}"),
                                                    SpringAnimation::new(SpringConfig::new(
                                                        420.0, 42.0, 1.0,
                                                    ))
                                                    .to(if expanded {
                                                        std::f32::consts::FRAC_PI_2
                                                    } else {
                                                        0.0
                                                    }),
                                                    |icon, angle| {
                                                        icon.with_transformation(
                                                            Transformation::rotate(radians(angle)),
                                                        )
                                                    },
                                                ),
                                        ),
                                ),
                        )
                        .child(div().flex_1().child(file_stem))
                        .child(
                            div()
                                .text_size(fs(9.))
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
                                this.request_section = RequestSection::Headers;
                                this.workspace_notice = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(34.))
                                    .text_size(fs(8.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(method_color))
                                    .child(request.method.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_size(fs(9.))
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
        let title_editable = active_request.is_some();
        let title_editing = self.request_title_editing && title_editable;
        let title_focused = title_editing && self.request_title_focus.is_focused(window);
        let request_title = if title_editable {
            self.request_title.clone()
        } else {
            "No request selected".to_string()
        };
        let title_selected = self.request_title_selected_all && title_focused;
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
                .w_full()
                .px_3()
                .py_2()
                .rounded_sm()
                .bg(if selected {
                    rgb(background)
                } else {
                    rgb(0x151922)
                })
                .text_size(fs(9.))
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
        let max_url_chars = ((window.viewport_size().width.as_f32() - visible_sidebar_width - 287.)
            / 6.6)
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
        let request_bar = div().w_full().flex().flex_col().gap_1().child(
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
                        .relative()
                        .flex_none()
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
                                .text_size(fs(10.))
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
                        .when(self.method_menu_open, |wrapper| {
                            wrapper.child(
                                gpui::deferred(
                                    div()
                                        .absolute()
                                        .top(px(40.))
                                        .left_0()
                                        .w(px(140.))
                                        .p_1()
                                        .occlude()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(rgb(0x272d38))
                                        .bg(rgb(0x151922))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .children(method_options),
                                )
                                .with_priority(10),
                            )
                        }),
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
                        .text_size(fs(11.))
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
                        .text_size(fs(10.))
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
                )
                .child(
                    div()
                        .id("save-request")
                        .role(gpui::Role::Button)
                        .aria_label("Save request")
                        .focusable()
                        .flex_none()
                        .px_4()
                        .h(px(36.))
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(0x303743))
                        .bg(rgb(0x151922))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(fs(10.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xc4ccd8))
                        .cursor_pointer()
                        .hover(|style| style.border_color(rgb(0x536d38)).text_color(rgb(0xb6f36b)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_active_request();
                            cx.notify();
                        }))
                        .child("Save"),
                ),
        );

        let section_tabs = [
            (RequestSection::Headers, "Headers"),
            (RequestSection::Body, "Body"),
        ]
        .into_iter()
        .map(|(section, label)| {
            let selected = self.request_section == section;
            let count = active_request.map(|request| match section {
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
                .text_size(fs(10.))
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
                    .text_size(fs(10.))
                    .text_color(rgb(0x778391))
                    .child(if active_request.is_none() {
                        "Select a request to inspect its definition."
                    } else {
                        match self.request_section {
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
                        .text_size(fs(10.))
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
            .relative()
            .when_some(self.appearance.font_family.clone(), |root, family| {
                root.font_family(family)
            })
            .bg(rgb(0x0b0d12))
            .text_color(rgb(0xeef1f6))
            .flex()
            .flex_col()
            .key_context("Workspace")
            .track_focus(&self.workspace_focus)
            .on_action(cx.listener(HttpDesk::toggle_sidebar))
            .child(app_titlebar(
                Some(folder_name.clone()),
                cx.listener(HttpDesk::open_settings),
            ))
            .child(
                div()
                    .id("workspace-layout")
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .p_2()
                    .on_key_down(cx.listener(
                        |this, event: &KeyDownEvent, window, cx| {
                            let uses_control = event.keystroke.modifiers.control
                                || event.keystroke.modifiers.platform;
                            if uses_control
                                && event.keystroke.key.eq_ignore_ascii_case("k")
                            {
                                window.focus(&this.search_focus, cx);
                                cx.notify();
                            }
                        },
                    ))
                    .child(
                        div()
                            .id("sidebar-shell")
                            .h_full()
                            .flex_none()
                            .overflow_hidden()
                            .flex()
                            .child(
                        div()
                            .w(px(sidebar_width))
                            .min_w(px(MIN_SIDEBAR_WIDTH))
                            .h_full()
                            .flex_none()
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(0x272d38))
                            .overflow_hidden()
                            .bg(rgb(0x10131a))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("file-search")
                                    .role(gpui::Role::TextInput)
                                    .aria_label("Filter requests")
                                    .track_focus(&self.search_focus)
                                    .focusable()
                                    .h(px(34.))
                                    .mx_3()
                                    .mt_3()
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
                                    .text_size(fs(10.))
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
                                            .text_size(fs(8.))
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
                                    .text_size(fs(9.))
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
                                                .text_size(fs(10.))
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
                                    .h(px(44.))
                                    .flex_none()
                                    .border_t_1()
                                    .border_color(rgb(0x252b37))
                                    .p_1()
                                    .child(
                                        div()
                                            .id("back-to-folders")
                                            .role(gpui::Role::Button)
                                            .aria_label("Back to selected folders")
                                            .focusable()
                                            .size_full()
                                            .px_3()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(rgb(0x303743))
                                            .bg(rgb(0x151922))
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_size(fs(10.))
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
                            .with_spring(
                                "sidebar-toggle",
                                SpringAnimation::new(SpringConfig::new(420.0, 42.0, 1.0))
                                    .to(sidebar_target_width),
                                |element, width| element.w(px(width.max(0.))),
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
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(0x272d38))
                            .bg(rgb(0x0e1117))
                            .px_6()
                            .py_5()
                                    .child(
                                        div()
                                            .w_full()
                                            .flex_1()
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
                                                                    .group("request-title-row")
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_2()
                                                                    .child(
                                                                div()
                                                                    .id("request-title-input")
                                                                    .role(gpui::Role::TextInput)
                                                                    .aria_label("Request title")
                                                                    .aria_value(request_title.clone())
                                                                    .track_focus(&self.request_title_focus)
                                                                    .focusable()
                                                                    .flex()
                                                                    .items_center()
                                                                    .px_2()
                                                                    .py_1()
                                                                    .rounded_md()
                                                                    .border_1()
                                                                    .border_color(if title_focused {
                                                                        rgb(0x536d38)
                                                                    } else {
                                                                        rgb(0x0e1117)
                                                                    })
                                                                    .text_size(fs(23.))
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                        .when(title_editing, |title| {
                                                                        title
                                                                            .cursor_text()
                                                                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                                                                this.request_title_editing = false;
                                                                                this.request_title_selected_all = false;
                                                                                cx.notify();
                                                                            }))
                                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                                this.method_menu_open = false;
                                                                                this.request_title_selected_all = false;
                                                                                window.focus(&this.request_title_focus, cx);
                                                                                cx.notify();
                                                                            }))
                                                                            .on_key_down(cx.listener(
                                                                                |this, event: &KeyDownEvent, window, cx| {
                                                                                    this.handle_request_title_key(event, window, cx);
                                                                                },
                                                                            ))
                                                                    })
                                                                    .when(title_selected, |title| {
                                                                        title.child(
                                                                            div()
                                                                                .px_1()
                                                                                .rounded_xs()
                                                                                .bg(rgb(0x35452a))
                                                                                .child(request_title.clone()),
                                                                        )
                                                                    })
                                                                    .when(!title_selected, |title| {
                                                                        title
                                                                            .child(request_title.clone())
                                                                            .when(title_focused, |title| {
                                                                                title.child(
                                                                                    div()
                                                                                        .w(px(2.))
                                                                                        .h(px(24.))
                                                                                        .bg(rgb(0xb6f36b)),
                                                                                )
                                                                            })
                                                                    }),
                                                                    )
                                                                    .when(title_editable && !title_editing, |row| {
                                                                        row.child(
                                                                            div()
                                                                                .id("edit-request-title")
                                                                                .role(gpui::Role::Button)
                                                                                .aria_label("Edit request title")
                                                                                .focusable()
                                                                                .size(px(28.))
                                                                                .flex_none()
                                                                                .rounded_md()
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .opacity(0.)
                                                                                .group_hover("request-title-row", |style| {
                                                                                    style.opacity(1.)
                                                                                })
                                                                                .cursor_pointer()
                                                                                .hover(|style| style.bg(rgb(0x252b37)))
                                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                                    this.method_menu_open = false;
                                                                                    this.request_title_editing = true;
                                                                                    this.request_title_selected_all = false;
                                                                                    window.focus(&this.request_title_focus, cx);
                                                                                    cx.notify();
                                                                                }))
                                                                                .child(ui_icon(UiIcon::Edit, 14., 0xbac3cf)),
                                                                        )
                                                                    }),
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
                                                    .text_size(fs(9.))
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
                                                                    .text_size(fs(10.))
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
                                                                    .text_size(fs(9.))
                                                                    .font_family("monospace")
                                                                    .text_color(rgb(0x8c95a5))
                                                                    .child("Not sent"),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(fs(9.))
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
                                                    .text_size(fs(10.))
                                                    .font_family("monospace")
                                                    .text_color(rgb(0x788292))
                                                    .child(
                                                        "Send a request to see its response. Request execution is not connected yet.",
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(fs(9.))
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
            .when(self.settings_open, |root| {
                root.child(self.render_settings_modal(cx))
            })
    }
}
