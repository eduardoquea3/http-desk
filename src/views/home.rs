use super::super::*;

impl HttpDesk {
    pub(crate) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let viewport_width = window.viewport_size().width;
        let grid_columns = folder_grid_columns(viewport_width.as_f32());
        let container_width = if viewport_width >= px(990.) {
            px(990.)
        } else {
            viewport_width
        };
        let grid_card_width = (container_width - px(48.) - px(12.) * (grid_columns - 1))
            / px(grid_columns as f32)
            - 0.5;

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
            .child(app_titlebar(None, cx.listener(HttpDesk::open_settings)))
            .child(
                div()
                    .flex_1()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(990.))
                            .mx_auto()
                            .px_6()
                            .pt(px(48.))
                            .pb_8()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .gap_4()
                                    .child(div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(fs(30.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child("Tus proyectos"),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(600.))
                                            .text_size(fs(13.))
                                            .text_color(rgb(0x8c95a5))
                                            .child("Selecciona una carpeta para ver sus solicitudes HTTP."),
                                    ),)
                                    .child(div()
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
                                                            .aria_label("Vista de lista")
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
                                                            .text_size(fs(13.))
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
                                                                    this.set_folder_view(FolderView::List);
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
                                                            .aria_label("Vista de cuadrícula")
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
                                                            .text_size(fs(13.))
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
                                                                    this.set_folder_view(FolderView::Grid);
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
                                                    ),),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_4()
                                    .child(
                                        if self.folders.is_empty() {
                                            div()
                                                .w_full()
                                                .p_4()
                                                .rounded_lg()
                                                .border_1()
                                                .border_color(rgb(0x272d38))
                                                .bg(rgb(0x11141b))
                                                .text_size(fs(13.))
                                                .text_color(rgb(0x8c95a5))
                                                .child("Aún no hay carpetas. Agrega una para comenzar.")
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
                                            .text_size(fs(13.))
                                            .text_color(rgb(0xc5ccd7))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|_this, _, _, cx| {
                                                let prompt = cx.prompt_for_paths(PathPromptOptions {
                                                    files: false,
                                                    directories: true,
                                                    multiple: false,
                                                     prompt: Some("Seleccionar proyecto HTTP".into()),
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
                                                                                 "Carpeta agregada a la lista".into()
                                                                            }
                                                                            Err(error) => format!(
                                                                                 "Carpeta agregada, pero no se pudo guardar la lista: {error}"
                                                                            )
                                                                            .into(),
                                                                        };
                                                                    }
                                                                    Err(error) => {
                                                                         this.status = format!(
                                                                             "No se pudo leer el proyecto: {error}"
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
                                                                "Selección de carpeta cancelada".into();
                                                            cx.notify();
                                                        });
                                                    }
                                                    Ok(Err(error)) => {
                                                        let _ = this.update(cx, |this, cx| {
                                                            this.status = format!(
                                                                "No se pudo abrir el selector de proyectos: {error}"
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
                                            .child("Agregar carpeta"),
                                    )
                                    .child(
                                        div()
                                            .text_size(fs(11.))
                                            .text_color(rgb(0x697384))
                                            .text_center()
                                            .child(self.status.clone()),
                                    ),
                            ),
                    ),
            )
            .when(self.settings_open, |root| {
                root.child(self.render_settings_modal(cx))
            })
            .into_any_element()
    }
}
