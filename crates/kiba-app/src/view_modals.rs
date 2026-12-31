//! Right-side Yazi/Dolphin Preview Pane, Bottom ACID Status Bar,
//! Right-Click Context Menu, and `.occlude()` Modals (Bulk Rename, Quick Look, Properties, Prompt, Confirm).

use crate::state::{
    BatchField, BatchRenameModal, ClipOp, ConfirmDeleteModal, ContextMenu, InputFocus, KibaApp,
    ModalState, PromptModal,
};
use gpui::{Context, Div, FontWeight, MouseButton, Window, div, prelude::*, px, relative};
use kiba_core::{
    ArchiveFormat, BatchRenameMode, FileProperties, PreviewData, format_eta, format_size,
    format_timestamp, is_archive_file,
};
use kiba_system::{copy_text_to_clipboard, open_terminal_in};
use kiba_ui::{Icon, icon_tinted, render_preview_body};
use std::path::PathBuf;

impl KibaApp {
    pub fn render_preview_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let width = self.config.preview_width.round();

        let content = match &self.preview {
            Some(data) => {
                let dir_sz = self.dir_sizes.get(&data.entry.path).copied();
                let thumb = if matches!(data.kind, kiba_core::PreviewKind::Image { .. })
                    && !kiba_system::is_gvfs_path(&data.entry.path)
                {
                    self.thumbnails.get(
                        (
                            data.entry.path.clone(),
                            data.entry.modified,
                            data.entry.size,
                        ),
                        cx,
                    )
                } else {
                    None
                };
                render_preview_body(data, dir_sz, 220.0, p, thumb)
            }
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .text_color(p.text_dim)
                .child("Selecione um item para visualizar"),
        };

        div()
            .w(px(width))
            .flex_shrink_0()
            .h_full()
            .bg(p.surface)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .h(px(38.0))
                    .px(px(16.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child("Prévia"),
                    )
                    .child(
                        div()
                            .id("preview-close")
                            .text_size(px(11.5))
                            .text_color(p.text_dim)
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.text))
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_preview(cx)))
                            .child(icon_tinted(Icon::Close, 11.5, p.text_dim, p)),
                    ),
            )
            .child(
                div()
                    .id("preview-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.preview_scroll)
                    .px(px(15.))
                    .pb(px(14.))
                    .child(content),
            )
    }

    pub fn render_status_bar(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let active = self.active();
        let total = match active.location {
            kiba_core::PaneLocation::Trash => active.trash_rows.len(),
            kiba_core::PaneLocation::Recent => active.recent_rows.len(),
            kiba_core::PaneLocation::Devices => self.storage.devices.len(),
            _ => active.rows.len(),
        };
        let (sel_count, sel_bytes) = active.selected_total_bytes();
        let free_str = active
            .free_space
            .map(|(avail, tot)| format!("{} livres / {}", format_size(avail), format_size(tot)))
            .unwrap_or_default();

        let mut bar = div()
            .h(px(32.0))
            .w_full()
            .px(px(10.0))
            .bg(p.surface)
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .text_size(px(11.5))
            .text_color(p.text_muted);

        // Left: counts + selection + toast
        let mut left = div()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(p.text)
                    .child(if total == 1 {
                        "1 item".to_string()
                    } else {
                        format!("{total} itens")
                    }),
            );

        if sel_count > 0 {
            left = left.child(
                div()
                    .px(px(6.0))
                    .bg(p.selected)
                    .border_1()
                    .border_color(p.border_active)
                    .text_color(p.accent)
                    .child(format!("{sel_count} sel · {}", format_size(sel_bytes))),
            );
        }

        if let Some(ref clip) = self.clipboard {
            let tag = if clip.op == ClipOp::Cut {
                "Recortado"
            } else {
                "Copiado"
            };
            left = left.child(
                div()
                    .text_color(p.warn)
                    .child(format!("{tag}: {}", clip.paths.len())),
            );
        }

        if let Some(ref toast) = self.toast {
            left = left.child(
                div()
                    .px(px(6.0))
                    .bg(if toast.is_error { p.danger_bg } else { p.bg })
                    .border_1()
                    .border_color(if toast.is_error {
                        p.danger
                    } else {
                        p.border_subtle
                    })
                    .text_color(if toast.is_error { p.danger } else { p.ok })
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(toast.message.clone()),
            );
        }

        // Center: Live Transfer Progress Bar (ONLY shown during active transfer)
        let center = if let Some(ref tr) = self.active_transfer {
            let (frac, speed, eta) = tr.stats();
            let tr_cancel = tr.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(div().text_color(p.accent).child(tr.label()))
                .child(
                    div()
                        .w(px(120.0))
                        .h(px(6.0))
                        .bg(p.bar_track)
                        .border_1()
                        .border_color(p.border_subtle)
                        .child(div().h_full().w(relative(frac)).bg(p.accent)),
                )
                .child(div().text_color(p.text_muted).child(format!(
                    "{}/s · ETA {}",
                    format_size(speed as u64),
                    format_eta(eta)
                )))
                .child(
                    div()
                        .id("btn-cancel-tr")
                        .px(px(5.0))
                        .border_1()
                        .border_color(p.danger)
                        .text_color(p.danger)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            tr_cancel.cancel();
                            this.set_toast("Cancelando…", false, cx);
                        }))
                        .child("Cancelar"),
                )
        } else {
            div()
        };

        // Right: Free disk space
        let right = div().flex_shrink_0().text_color(p.text_dim).child(free_str);

        bar = bar.child(left);
        if self.toast.is_none() || self.active_transfer.is_some() {
            bar = bar.child(center);
        }
        if self.active_transfer.is_none() {
            bar = bar.child(right);
        }
        bar
    }

    pub fn render_context_menu(
        &mut self,
        menu: ContextMenu,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let left_px: f32 = menu.position.x.into();
        let top_px: f32 = menu.position.y.into();
        let clamped_x = left_px
            .min(f32::from(window.viewport_size().width) - 236.)
            .max(8.0);
        let clamped_y = top_px
            .min(f32::from(window.viewport_size().height) - 490.)
            .max(36.0);

        let target = menu.target.clone();
        let is_dir = menu.target_is_dir;
        let pane_idx = menu.pane_idx;
        let sel_count = self.pane(pane_idx).selected.len();
        let cur_dir = self.pane(pane_idx).current_dir().cloned();

        let mut box_el = div()
            .id("ctx-menu-card")
            .rounded(px(13.))
            .px(px(5.))
            .max_h(window.viewport_size().height - px(44.))
            .overflow_y_scroll()
            .occlude()
            .absolute()
            .left(px(clamped_x))
            .top(px(clamped_y))
            .w(px(228.0))
            .bg(p.surface_alt)
            .border_1()
            .border_color(p.border_subtle)
            .shadow_lg()
            .py(px(4.0))
            .flex()
            .flex_col()
            .text_size(px(11.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        if let Some(ref path) = target {
            let p_open = path.clone();
            box_el = box_el.child(self.ctx_item(
                "ctx-open",
                Icon::Open,
                if is_dir { "Abrir Pasta" } else { "Abrir" },
                "Enter",
                cx.listener(move |this, _, _w, cx| {
                    this.context_menu = None;
                    this.activate_path(pane_idx, p_open.clone(), is_dir, cx);
                }),
            ));

            let ext = path
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !is_dir && matches!(ext.as_str(), "exe" | "msi" | "bat") {
                let file = path.clone();
                box_el = box_el.child(self.ctx_item(
                    "ctx-wine",
                    Icon::Wine,
                    "Abrir com Wine",
                    "",
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        if let Err(e) = kiba_system::desktop::open_wine(&file) {
                            this.set_toast(e, true, cx);
                        }
                        cx.notify();
                    }),
                ));
            }
            if !is_dir && ext == "iso" {
                let file = path.clone();
                box_el = box_el.child(self.ctx_item(
                    "ctx-iso",
                    Icon::FileDisc,
                    "Montar ISO (somente leitura)",
                    "",
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        let file = file.clone();
                        this.set_toast("Montando ISO…", false, cx);
                        cx.spawn(async move |this, cx| {
                            let result = cx
                                .background_executor()
                                .spawn(async move { kiba_system::devices::mount_iso(&file) })
                                .await;
                            let _ = this.update(cx, |app, cx| {
                                match result {
                                    Ok(dir) => {
                                        app.navigate_to(
                                            pane_idx,
                                            kiba_core::PaneLocation::Dir(dir),
                                            cx,
                                        );
                                        app.set_toast("ISO montada", false, cx);
                                    }
                                    Err(e) => app.set_toast(e, true, cx),
                                }
                                app.refresh_storage(cx);
                            });
                        })
                        .detach();
                    }),
                ));
            }
            if is_dir {
                if path.to_str().is_some() {
                    let mut colors = div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .child("Cor");
                    for (index, shade) in [
                        None,
                        Some(0xe68279),
                        Some(0xe5af51),
                        Some(0x70bc87),
                        Some(0x629fe4),
                        Some(0xb08bec),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let folder = path.clone();
                        colors = colors.child(
                            div()
                                .id(("folder-color", index))
                                .cursor_pointer()
                                .rounded_full()
                                .size(px(18.))
                                .bg(shade.map(gpui::rgb).unwrap_or(self.palette.accent))
                                .when(index == 0, |x| {
                                    x.text_center().text_color(self.palette.bg).child("×")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(value) = shade {
                                        this.config.folder_colors.insert(folder.clone(), value);
                                    } else {
                                        this.config.folder_colors.remove(&folder);
                                    }
                                    this.context_menu = None;
                                    this.save_config();
                                    cx.notify();
                                })),
                        );
                    }
                    box_el = box_el.child(colors);
                }
                let pin = path.clone();
                let pinned = self.config.favorites.iter().any(|f| f.path == pin);
                box_el = box_el.child(self.ctx_item(
                    "ctx-pin",
                    if pinned {
                        Icon::Star
                    } else {
                        Icon::StarOutline
                    },
                    if pinned {
                        "Remover dos favoritos"
                    } else {
                        "Favoritar pasta"
                    },
                    "",
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        if pinned {
                            this.config.favorites.retain(|f| f.path != pin);
                            this.save_config();
                            cx.notify();
                        } else {
                            this.pin(pin.clone(), String::new(), cx);
                        }
                    }),
                ));
                let p_term = path.clone();
                box_el = box_el.child(self.ctx_item(
                    "ctx-term-dir",
                    Icon::Terminal,
                    "Abrir Terminal Aqui",
                    "F4",
                    cx.listener(move |this, _, _w, cx| {
                        this.context_menu = None;
                        if let Err(e) = open_terminal_in(&p_term) {
                            this.set_toast(e, true, cx);
                        }
                    }),
                ));
            }

            box_el = box_el
                .child(div().my(px(3.0)).h(px(1.0)).bg(p.border_subtle))
                .child(self.ctx_item(
                    "ctx-copy",
                    Icon::Copy,
                    "Copiar",
                    "Ctrl+C",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.copy_selected(ClipOp::Copy, cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-cut",
                    Icon::Cut,
                    "Recortar",
                    "Ctrl+X",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.copy_selected(ClipOp::Cut, cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-dup",
                    Icon::Duplicate,
                    "Duplicar",
                    "",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.duplicate_selected(cx);
                    }),
                ));

            let p_cpath = path.clone();
            box_el = box_el.child(self.ctx_item(
                "ctx-cpath",
                Icon::CopyPath,
                "Copiar Caminho",
                "Shift+C",
                cx.listener(move |this, _, _w, cx| {
                    this.context_menu = None;
                    copy_text_to_clipboard(&p_cpath.to_string_lossy());
                    this.set_toast("Caminho copiado", false, cx);
                }),
            ));

            box_el = box_el.child(div().my(px(3.0)).h(px(1.0)).bg(p.border_subtle));

            box_el = box_el.child(self.ctx_item(
                "ctx-rename",
                Icon::Rename,
                if sel_count > 1 {
                    "Renomear em Lote…"
                } else {
                    "Renomear"
                },
                "F2",
                cx.listener(|this, _, _w, cx| {
                    this.context_menu = None;
                    this.open_rename_or_bulk(cx);
                }),
            ));

            if sel_count <= 1 {
                let paths_all = self.pane(pane_idx).selected_paths_ordered();
                box_el = box_el.child(self.ctx_item(
                    "ctx-bulk-single",
                    Icon::BatchRename,
                    "Renomear em Lote (Thunar)…",
                    "Ctrl+R",
                    cx.listener(move |this, _, _w, cx| {
                        this.context_menu = None;
                        this.open_bulk_rename(paths_all.clone(), cx);
                    }),
                ));
            }

            if !is_dir && is_archive_file(path) {
                let arch1 = path.clone();
                let arch2 = path.clone();
                box_el = box_el
                    .child(self.ctx_item(
                        "ctx-ext-sub",
                        Icon::Extract,
                        "Extrair em Subpasta",
                        "",
                        cx.listener(move |this, _, _w, cx| {
                            this.context_menu = None;
                            this.start_extract(arch1.clone(), true, cx);
                        }),
                    ))
                    .child(self.ctx_item(
                        "ctx-ext-here",
                        Icon::Extract,
                        "Extrair Aqui",
                        "",
                        cx.listener(move |this, _, _w, cx| {
                            this.context_menu = None;
                            this.start_extract(arch2.clone(), false, cx);
                        }),
                    ));
            }

            if let Some(ref dest) = cur_dir {
                let d1 = dest.clone();
                let d2 = dest.clone();
                box_el = box_el
                    .child(self.ctx_item(
                        "ctx-zip",
                        Icon::Compress,
                        "Compactar (.zip)",
                        "",
                        cx.listener(move |this, _, _w, cx| {
                            this.context_menu = None;
                            let srcs = this.pane(pane_idx).selected_paths_ordered();
                            this.start_compress(srcs, d1.clone(), ArchiveFormat::Zip, cx);
                        }),
                    ))
                    .child(self.ctx_item(
                        "ctx-zst",
                        Icon::Compress,
                        "Compactar (.tar.zst)",
                        "",
                        cx.listener(move |this, _, _w, cx| {
                            this.context_menu = None;
                            let srcs = this.pane(pane_idx).selected_paths_ordered();
                            this.start_compress(srcs, d2.clone(), ArchiveFormat::TarZst, cx);
                        }),
                    ));
            }

            if !is_dir {
                let is_exec = self
                    .pane(pane_idx)
                    .rows
                    .iter()
                    .find(|r| r.entry.path == *path)
                    .is_some_and(|r| r.entry.mode & 0o111 != 0);
                box_el = box_el.child(self.ctx_item(
                    "ctx-chmod",
                    Icon::FileExec,
                    if is_exec {
                        "Remover Executável (-x)"
                    } else {
                        "Tornar Executável (+x)"
                    },
                    "",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.toggle_executable_selected(cx);
                    }),
                ));
            }

            let p_prop = path.clone();
            box_el = box_el
                .child(div().my(px(3.0)).h(px(1.0)).bg(p.border_subtle))
                .child(self.ctx_item(
                    "ctx-trash",
                    Icon::Trash,
                    "Mover para Lixeira",
                    "Del",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.trash_selected(cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-del",
                    Icon::DeletePermanent,
                    "Excluir Permanentemente",
                    "Shift+Del",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.request_permanent_delete(cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-props",
                    Icon::Info,
                    "Propriedades",
                    "Alt+Enter",
                    cx.listener(move |this, _, _w, cx| {
                        this.context_menu = None;
                        this.open_properties(p_prop.clone(), cx);
                    }),
                ));
        } else {
            // Empty space context menu
            box_el = box_el
                .child(self.ctx_item(
                    "ctx-paste",
                    Icon::Paste,
                    "Colar",
                    "Ctrl+V",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.paste_into_active(cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-mkdir",
                    Icon::NewFolder,
                    "Nova Pasta",
                    "Ctrl+Shift+N",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.open_new_folder_prompt(cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-mkfile",
                    Icon::NewFile,
                    "Novo Arquivo",
                    "Ctrl+N",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.open_new_file_prompt(cx);
                    }),
                ))
                .child(self.ctx_item(
                    "ctx-fav",
                    Icon::Star,
                    "Fixar/Remover nos Favoritos",
                    "Ctrl+D",
                    cx.listener(|this, _, _w, cx| {
                        this.context_menu = None;
                        this.toggle_favorite_current(cx);
                    }),
                ));

            if let Some(dir) = cur_dir {
                box_el = box_el.child(self.ctx_item(
                    "ctx-term",
                    Icon::Terminal,
                    "Abrir Terminal Aqui",
                    "F4",
                    cx.listener(move |this, _, _w, cx| {
                        this.context_menu = None;
                        if let Err(e) = open_terminal_in(&dir) {
                            this.set_toast(e, true, cx);
                        }
                    }),
                ));
            }
        }

        div()
            .id("ctx-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _w, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _w, cx| {
                    this.context_menu = None;
                    cx.notify();
                }),
            )
            .child(box_el)
    }

    fn ctx_item(
        &self,
        id: &'static str,
        kind: Icon,
        label: &'static str,
        shortcut: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        div()
            .id(id)
            .h(px(26.0))
            .flex_shrink_0()
            .px(px(10.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .text_color(p.text)
            .hover(|s| s.bg(p.selected).text_color(p.accent))
            .on_click(on_click)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(14.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_tinted(kind, 14.0, p.accent_soft, p)),
                    )
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(p.text_dim)
                    .child(shortcut),
            )
    }

    fn theme_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use kiba_theme::{Palette, ThemeVariant};
        let p = self.palette;
        let mut card = div()
            .id("themes")
            .occlude()
            .p(px(20.))
            .w(px(520.))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .overflow_y_scroll()
            .rounded(px(20.))
            .shadow_lg()
            .bg(p.surface)
            .flex()
            .flex_col()
            .gap(px(10.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(6.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(18.))
                            .child("Aparência"),
                    )
                    .child(
                        div()
                            .id("theme-close")
                            .cursor_pointer()
                            .text_color(p.text_muted)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.modal = None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            );
        card = card.child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .flex_wrap()
                .gap(px(6.))
                .text_size(px(12.))
                .child("Ícones")
                .children(
                    ["Harmonia", "Minimal", "Pixel", "Clássico"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| {
                            div()
                                .id(("icon-style", i))
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .items_center()
                                .child(div().flex().items_center().gap(px(3.)).children(
                                    [kiba_ui::Icon::Folder, kiba_ui::Icon::FileImage].map(|kind| {
                                        kiba_ui::icon(
                                            kind,
                                            26.,
                                            Palette {
                                                icon_style: i as u8,
                                                ..p
                                            },
                                        )
                                    }),
                                ))
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(if i == self.config.icon_style as usize {
                                    p.selected
                                } else {
                                    p.bg
                                })
                                .child(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.palette.icon_style = i as u8;
                                    this.config.icon_style = i as u8;
                                    this.save_config();
                                    cx.notify();
                                }))
                        }),
                ),
        );
        card = card.child(
            div()
                .id("customize")
                .flex_shrink_0()
                .cursor_pointer()
                .p(px(9.))
                .rounded(px(8.))
                .bg(p.selected)
                .text_color(p.accent)
                .text_size(px(13.))
                .child("+ Personalizar a partir do tema atual")
                .on_click(cx.listener(|this, _, _, cx| this.start_editor(cx))),
        );
        for (i, t) in self.customs.iter().enumerate() {
            let theme = t.clone();
            let remove_name = t.name.clone();
            let selected = self.config.custom.as_deref() == Some(t.name.as_str());
            let q = t.palette().ok();
            card = card.child(
                div()
                    .id(("custom", i))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(if selected { p.accent } else { p.border_subtle })
                    .bg(if selected { p.selected } else { p.surface_alt })
                    .hover(|s| s.border_color(p.accent))
                    .text_size(px(13.))
                    .text_color(if selected { p.accent } else { p.text })
                    .on_click(
                        cx.listener(move |this, _, window, cx| match theme.palette() {
                            Ok(mut pal) => {
                                pal.icon_style = this.config.icon_style;
                                this.config.custom = Some(theme.name.clone());
                                this.palette = pal;
                                this.save_config();
                                this.modal = None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }
                            Err(e) => this.set_toast(e, true, cx),
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .when_some(q, |el, q| {
                                el.child(
                                    div()
                                        .size(px(14.))
                                        .rounded_full()
                                        .bg(q.bg)
                                        .border_1()
                                        .border_color(q.accent),
                                )
                            })
                            .child(t.name.clone()),
                    )
                    .child(
                        div()
                            .id(("custom-del", i))
                            .px(px(5.))
                            .rounded(px(6.))
                            .text_color(p.text_dim)
                            .hover(|s| s.bg(p.danger_bg).text_color(p.danger))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Err(e) =
                                    kiba_system::config::CustomTheme::delete(&remove_name)
                                {
                                    this.set_toast(e, true, cx);
                                    return;
                                }
                                if this.config.custom.as_deref() == Some(remove_name.as_str()) {
                                    this.config.custom = None;
                                    this.palette = Palette::for_variant(this.config.theme);
                                    this.palette.icon_style = this.config.icon_style;
                                    this.save_config();
                                }
                                this.customs = kiba_system::config::CustomTheme::load_all();
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            );
        }
        for (row, variants) in ThemeVariant::ALL.chunks(3).enumerate() {
            let mut band = div().flex().gap(px(10.)).flex_shrink_0();
            for (i, &variant) in variants.iter().enumerate() {
                let q = Palette::for_variant(variant);
                let selected = self.config.custom.is_none() && variant == self.config.theme;
                let sample = div()
                    .w_full()
                    .h(px(48.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(q.bg)
                    .flex()
                    .child(
                        div()
                            .h_full()
                            .w(relative(0.26))
                            .bg(q.surface)
                            .p(px(6.))
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(div().w_full().h(px(5.)).rounded_full().bg(q.accent))
                            .child(
                                div()
                                    .w(relative(0.7))
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(q.text_muted),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p(px(7.))
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(div().w(relative(0.58)).h(px(5.)).rounded_full().bg(q.text))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(9.))
                                    .rounded(px(3.))
                                    .bg(q.selected)
                                    .child(div().w(px(5.)).h_full().bg(q.accent)),
                            )
                            .child(
                                div()
                                    .w(relative(0.72))
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(q.accent_soft),
                            ),
                    );
                band = band.child(
                    div()
                        .id(("theme", row * 3 + i))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .p(px(7.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(if selected { p.accent } else { p.border_subtle })
                        .bg(if selected { p.selected } else { p.surface_alt })
                        .hover(|s| s.border_color(p.accent))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.config.theme = variant;
                            this.config.custom = None;
                            this.palette = Palette::for_variant(variant);
                            this.palette.icon_style = this.config.icon_style;
                            this.save_config();
                            this.modal = None;
                            this.restore_focus(window, cx);
                            cx.notify();
                        }))
                        .child(sample)
                        .child(
                            div()
                                .pt(px(6.))
                                .text_size(px(12.))
                                .text_center()
                                .text_color(if selected { p.accent } else { p.text })
                                .child(variant.label()),
                        ),
                );
            }
            card = card.child(band);
        }
        card
    }

    /// Escolhe o ícone de um favorito da barra lateral.
    fn render_favorite_icon_picker(
        &mut self,
        path: &PathBuf,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let cx_for_items: &Context<Self> = cx;
        let current: &str = self
            .config
            .favorites
            .iter()
            .find(|f| f.path == *path)
            .map(|f| f.icon.as_str())
            .unwrap_or("");

        let candidates: Vec<(kiba_ui::Icon, &'static str)> = vec![
            (kiba_ui::Icon::Folder, "Pasta"),
            (kiba_ui::Icon::Home, "Início"),
            (kiba_ui::Icon::Downloads, "Downloads"),
            (kiba_ui::Icon::Documents, "Documentos"),
            (kiba_ui::Icon::Pictures, "Imagens"),
            (kiba_ui::Icon::Screenshots, "Capturas de tela"),
            (kiba_ui::Icon::Videos, "Vídeos"),
            (kiba_ui::Icon::Music, "Músicas"),
            (kiba_ui::Icon::Projects, "Projetos"),
            (kiba_ui::Icon::Desktop, "Área de trabalho"),
        ];

        let mut card = div()
            .id("favorite-icon-picker")
            .occlude()
            .w(px(520.0))
            .max_w(relative(0.92))
            .rounded(px(20.))
            .bg(p.surface)
            .shadow_lg()
            .border_1()
            .border_color(p.border_subtle)
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(6.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(18.))
                            .text_color(p.accent)
                            .child("Ícone do favorito"),
                    )
                    .child(
                        div()
                            .id("fav-icon-close")
                            .cursor_pointer()
                            .text_color(p.text_muted)
                            .hover(|s| s.text_color(p.text))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.modal = None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child("Escolha o ícone que vai representar este favorito na barra lateral."),
            )
            .child(
                div()
                    .id("fav-icon-grid")
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(
                        candidates
                            .into_iter()
                            .enumerate()
                            .map(move |(i, (kind, label))| {
                                let glyph = kind.classic_glyph();
                                let selected = current == glyph;
                                let path = path.clone();
                                let kind_label = label.to_string();
                                div()
                                    .id(("fav-icon", i))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(6.))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(10.))
                                    .rounded(px(10.))
                                    .border_1()
                                    .border_color(if selected {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    })
                                    .bg(if selected {
                                        p.selected
                                    } else {
                                        p.surface_alt
                                    })
                                    .hover(|s| s.border_color(p.accent))
                                    .on_click(
                                        cx_for_items.listener(
                                            move |this, _, window, cx| {
                                                if let Some(fav) = this
                                                    .config
                                                    .favorites
                                                    .iter_mut()
                                                    .find(|f| f.path == path)
                                                {
                                                    fav.icon = kind.classic_glyph().into();
                                                }
                                                this.save_config();
                                                this.modal = None;
                                                this.restore_focus(window, cx);
                                                cx.notify();
                                            },
                                        ),
                                    )
                                    .child(kiba_ui::icon(kind, 24., p))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(if selected {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if selected {
                                                p.accent
                                            } else {
                                                p.text
                                            })
                                            .child(kind_label),
                                    )
                            }),
                    ),
            );

        card = card.child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.))
                .pt(px(6.))
                .child(
                    div()
                        .id("fav-icon-cancel")
                        .px(px(12.0))
                        .py(px(5.0))
                        .border_1()
                        .border_color(p.border_subtle)
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.border).text_color(p.text))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.modal = None;
                            this.restore_focus(window, cx);
                            cx.notify();
                        }))
                        .child("Cancelar"),
                ),
        );

        div()
            .id("fav-icon-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.modal = None;
                    this.input_focus = InputFocus::None;
                    this.restore_focus(window, cx);
                    cx.notify();
                }),
            )
            .child(card)
    }

    pub fn render_modal(&mut self, modal: ModalState, cx: &mut Context<Self>) -> impl IntoElement {
        let card: gpui::AnyElement = match modal {
            ModalState::Editor => self.editor(cx).into_any_element(),
            ModalState::Commands => self.commands(cx).into_any_element(),
            ModalState::Themes => self.theme_picker(cx).into_any_element(),
            ModalState::Prompt(pm) => self.render_prompt_card(pm, cx).into_any_element(),
            ModalState::BatchRename(br) => self.render_bulk_rename_card(br, cx).into_any_element(),
            ModalState::QuickLook(data) => self.render_quick_look_card(data, cx).into_any_element(),
            ModalState::Properties(props) => {
                self.render_properties_card(props, cx).into_any_element()
            }
            ModalState::ConfirmDelete(cfg) => {
                self.render_confirm_delete_card(cfg, cx).into_any_element()
            }
            ModalState::FavoriteIconPicker { path } => {
                self.render_favorite_icon_picker(&path, cx).into_any_element()
            }
        };

        div()
            .id("modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x000000aa))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if matches!(
                        &this.modal,
                        Some(ModalState::Prompt(PromptModal {
                            kind: crate::state::PromptKind::ThemeField(_),
                            ..
                        }))
                    ) {
                        this.modal = Some(ModalState::Editor);
                        this.input_focus = InputFocus::None;
                        cx.notify();
                        return;
                    }
                    this.modal = None;
                    this.input_focus = InputFocus::None;
                    this.restore_focus(window, cx);
                    cx.notify();
                }),
            )
            .child(card)
    }

    fn render_prompt_card(&self, pm: PromptModal, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let mut card = div()
            .id("prompt-card")
            .occlude()
            .w(px(460.0))
            .max_w(relative(0.94))
            .rounded(px(16.))
            .bg(p.surface)
            .shadow_lg()
            .border_1()
            .border_color(p.border_subtle)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.accent)
                    .child(pm.title),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child(pm.subtitle),
            )
            .child(
                div()
                    .h(px(32.0))
                    .px(px(10.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border_active)
                    .flex()
                    .items_center()
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(self.with_cursor(&pm.value)),
            );

        if let Some(err) = pm.error {
            card = card.child(div().text_size(px(11.5)).text_color(p.danger).child(err));
        }

        card.child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .pt(px(4.0))
                .child(
                    div()
                        .id("prompt-cancel")
                        .px(px(12.0))
                        .py(px(5.0))
                        .border_1()
                        .border_color(p.border_subtle)
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.border).text_color(p.text))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if matches!(
                                &this.modal,
                                Some(ModalState::Prompt(PromptModal {
                                    kind: crate::state::PromptKind::ThemeField(_),
                                    ..
                                }))
                            ) {
                                this.modal = Some(ModalState::Editor);
                                this.input_focus = InputFocus::None;
                                cx.notify();
                                return;
                            }
                            this.modal = None;
                            this.input_focus = InputFocus::None;
                            this.restore_focus(window, cx);
                            cx.notify();
                        }))
                        .child("Cancelar"),
                )
                .child(
                    div()
                        .id("prompt-ok")
                        .px(px(14.0))
                        .py(px(5.0))
                        .bg(p.accent)
                        .text_color(p.accent_fg)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| this.submit_prompt(window, cx)))
                        .child("Confirmar"),
                ),
        )
    }

    fn render_bulk_rename_card(
        &self,
        br: BatchRenameModal,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let form = &br.form;
        let mode = form.mode;
        let active_field = match self.input_focus {
            InputFocus::BatchField(f) => Some(f),
            _ => None,
        };

        let mut mode_bar = div().flex().flex_row().gap(px(4.0));
        for m in [
            BatchRenameMode::FindReplace,
            BatchRenameMode::PrefixSuffix,
            BatchRenameMode::Numbering,
            BatchRenameMode::CaseTransform,
        ] {
            let active = mode == m;
            mode_bar = mode_bar.child(
                div()
                    .id(("br-mode", m as usize))
                    .px(px(10.0))
                    .py(px(4.0))
                    .border_1()
                    .border_color(if active {
                        p.border_active
                    } else {
                        p.border_subtle
                    })
                    .bg(if active { p.selected } else { p.bg })
                    .text_color(if active { p.accent } else { p.text_muted })
                    .text_size(px(11.5))
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        if let Some(ModalState::BatchRename(ref mut modal)) = this.modal {
                            modal.form.mode = m;
                            this.input_focus = match m {
                                BatchRenameMode::FindReplace => {
                                    InputFocus::BatchField(BatchField::Find)
                                }
                                BatchRenameMode::PrefixSuffix | BatchRenameMode::Numbering => {
                                    InputFocus::BatchField(BatchField::Prefix)
                                }
                                BatchRenameMode::CaseTransform => InputFocus::None,
                            };
                        }
                        this.recompute_bulk_preview();
                        cx.notify();
                    }))
                    .child(m.label()),
            );
        }

        let controls = match mode {
            BatchRenameMode::FindReplace => div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(self.batch_field_box(
                            "br-find",
                            "Buscar",
                            &form.find,
                            active_field == Some(BatchField::Find),
                            BatchField::Find,
                            cx,
                        ))
                        .child(self.batch_field_box(
                            "br-rep",
                            "Substituir por",
                            &form.replace,
                            active_field == Some(BatchField::Replace),
                            BatchField::Replace,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(self.batch_toggle(
                            "br-regex",
                            "Regex (.*)",
                            form.use_regex,
                            cx.listener(|this, _, _w, cx| {
                                if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                                    m.form.use_regex = !m.form.use_regex;
                                }
                                this.recompute_bulk_preview();
                                cx.notify();
                            }),
                        ))
                        .child(self.batch_toggle(
                            "br-cs",
                            "Diferenciar Maiúsc.",
                            form.case_sensitive,
                            cx.listener(|this, _, _w, cx| {
                                if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                                    m.form.case_sensitive = !m.form.case_sensitive;
                                }
                                this.recompute_bulk_preview();
                                cx.notify();
                            }),
                        ))
                        .child(self.batch_toggle(
                            "br-stem",
                            "Preservar Extensão",
                            form.stem_only,
                            cx.listener(|this, _, _w, cx| {
                                if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                                    m.form.stem_only = !m.form.stem_only;
                                }
                                this.recompute_bulk_preview();
                                cx.notify();
                            }),
                        )),
                ),
            BatchRenameMode::PrefixSuffix => div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .child(self.batch_field_box(
                    "br-pref",
                    "Prefixo",
                    &form.prefix,
                    active_field == Some(BatchField::Prefix),
                    BatchField::Prefix,
                    cx,
                ))
                .child(self.batch_field_box(
                    "br-suff",
                    "Sufixo",
                    &form.suffix,
                    active_field == Some(BatchField::Suffix),
                    BatchField::Suffix,
                    cx,
                )),
            BatchRenameMode::Numbering => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(self.batch_field_box(
                    "br-num-pref",
                    "Prefixo base",
                    &form.prefix,
                    active_field == Some(BatchField::Prefix),
                    BatchField::Prefix,
                    cx,
                ))
                .child(self.batch_toggle(
                    "br-keep",
                    "Manter Nome",
                    form.num_keep_name,
                    cx.listener(|this, _, _w, cx| {
                        if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                            m.form.num_keep_name = !m.form.num_keep_name;
                        }
                        this.recompute_bulk_preview();
                        cx.notify();
                    }),
                ))
                .child(self.batch_toggle(
                    "br-pad",
                    &format!("Dígitos: {}", form.num_pad),
                    true,
                    cx.listener(|this, _, _w, cx| {
                        if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                            m.form.num_pad = (m.form.num_pad % 5) + 1;
                        }
                        this.recompute_bulk_preview();
                        cx.notify();
                    }),
                )),
            BatchRenameMode::CaseTransform => {
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(self.batch_toggle(
                        "br-case-cycle",
                        &format!("Estilo: {} (clique p/ alternar)", form.case_mode.label()),
                        true,
                        cx.listener(|this, _, _w, cx| {
                            if let Some(ModalState::BatchRename(ref mut m)) = this.modal {
                                m.form.case_mode = m.form.case_mode.next();
                            }
                            this.recompute_bulk_preview();
                            cx.notify();
                        }),
                    ))
            }
        };

        let mut table = div()
            .id("br-preview-scroll")
            .h(px(230.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&br.scroll)
            .bg(p.bg)
            .border_1()
            .border_color(p.border_subtle)
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0));

        let changed_count = br.preview.iter().filter(|r| r.changed).count();
        let has_conflict = br.preview.iter().any(|r| r.conflict.is_some());

        for row in &br.preview {
            table = table.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(11.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(p.text_dim)
                            .child(row.old_name.clone()),
                    )
                    .child(div().text_color(p.accent).child("→"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(if row.conflict.is_some() {
                                p.danger
                            } else if row.changed {
                                p.accent
                            } else {
                                p.text_muted
                            })
                            .child(match &row.conflict {
                                Some(c) => format!("{} ({c})", row.new_name),
                                None => row.new_name.clone(),
                            }),
                    ),
            );
        }

        div()
            .id("bulk-rename-card")
            .occlude()
            .w(px(680.0))
            .max_w(relative(0.94))
            .rounded(px(16.))
            .bg(p.surface)
            .shadow_lg()
            .border_1()
            .border_color(p.border_subtle)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(format!(
                                "Renomear em lote · {} itens ({changed_count} alterados)",
                                br.preview.len()
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.text_dim)
                            .child("Tab troca campo · Enter aplica"),
                    ),
            )
            .child(mode_bar)
            .child(controls)
            .when_some(br.error, |el, e| {
                el.child(div().text_size(px(11.5)).text_color(p.danger).child(e))
            })
            .child(table)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("br-cancel")
                            .px(px(12.0))
                            .py(px(5.0))
                            .border_1()
                            .border_color(p.border_subtle)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.modal = None;
                                this.input_focus = InputFocus::None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }))
                            .child("Cancelar"),
                    )
                    .child(
                        div()
                            .id("br-apply")
                            .px(px(14.0))
                            .py(px(5.0))
                            .bg(if has_conflict || changed_count == 0 {
                                p.bar_track
                            } else {
                                p.accent
                            })
                            .text_color(if has_conflict || changed_count == 0 {
                                p.text_dim
                            } else {
                                p.accent_fg
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.apply_bulk_rename(window, cx);
                            }))
                            .child("Aplicar Renomeação"),
                    ),
            )
    }

    fn batch_field_box(
        &self,
        id: &'static str,
        label: &'static str,
        value: &str,
        focused: bool,
        field: BatchField,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.palette;
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(9.5)).text_color(p.text_dim).child(label))
            .child(
                div()
                    .id(id)
                    .h(px(28.0))
                    .px(px(8.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(if focused {
                        p.border_active
                    } else {
                        p.border_subtle
                    })
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .text_color(p.text)
                    .cursor_text()
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.edit_cursor = usize::MAX;
                        this.input_focus = InputFocus::BatchField(field);
                        cx.notify();
                    }))
                    .child(if focused {
                        self.with_cursor(&value)
                    } else {
                        value.to_string()
                    }),
            )
    }

    fn batch_toggle(
        &self,
        id: &'static str,
        label: &str,
        active: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        div()
            .id(id)
            .px(px(8.0))
            .py(px(3.0))
            .border_1()
            .border_color(if active {
                p.border_active
            } else {
                p.border_subtle
            })
            .bg(if active { p.selected } else { p.bg })
            .text_color(if active { p.accent } else { p.text_muted })
            .text_size(px(11.5))
            .cursor_pointer()
            .on_click(on_click)
            .child(label.to_string())
    }

    fn render_quick_look_card(
        &self,
        data: PreviewData,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let dir_sz = self.dir_sizes.get(&data.entry.path).copied();
        div()
            .id("quick-look-card")
            .occlude()
            .w(px(740.0))
            .max_w(relative(0.94))
            .rounded(px(16.))
            .max_h(px(620.0))
            .bg(p.surface)
            .shadow_lg()
            .border_1()
            .border_color(p.border_subtle)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(32.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child("Prévia rápida  ·  Espaço ou Esc para fechar"),
                    )
                    .child(
                        div()
                            .id("ql-close")
                            .px(px(6.0))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.danger))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.modal = None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }))
                            .child(icon_tinted(Icon::Close, 11.5, p.text_muted, p)),
                    ),
            )
            .child(
                div()
                    .id("ql-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.quick_look_scroll)
                    .p(px(16.0))
                    .child(render_preview_body(&data, dir_sz, 420.0, p, None)),
            )
    }

    fn render_properties_card(
        &self,
        props: FileProperties,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let row = |k: &'static str, v: String| {
            div()
                .flex()
                .flex_row()
                .justify_between()
                .gap(px(12.0))
                .py(px(4.0))
                .border_b_1()
                .border_color(p.border_subtle)
                .text_size(px(11.0))
                .child(div().text_color(p.text_dim).child(k))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(p.text)
                        .child(v),
                )
        };

        let mut card = div()
            .id("props-card")
            .occlude()
            .w(px(500.0))
            .max_w(relative(0.94))
            .rounded(px(16.))
            .bg(p.surface)
            .shadow_lg()
            .border_1()
            .border_color(p.border_subtle)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.accent)
                    .pb(px(6.0))
                    .child(format!("Propriedades · {}", props.name)),
            )
            .child(row("Caminho", props.path.to_string_lossy().into_owned()))
            .child(row("Tipo", props.kind))
            .child(row(
                "Tamanho",
                match props.item_count {
                    Some(c) => format!("{} ({c} itens)", format_size(props.size)),
                    None => format!("{} ({} bytes)", format_size(props.size), props.size),
                },
            ))
            .child(row(
                "Permissões",
                format!("{} ({:o})", props.permissions, props.mode & 0o7777),
            ))
            .child(row("UID / GID", format!("{} : {}", props.uid, props.gid)))
            .child(row("Modificado", format_timestamp(props.modified)))
            .child(row("Acessado", format_timestamp(props.accessed)));

        if let Some(target) = props.symlink_target {
            card = card.child(row("Destino Symlink", target));
        }
        if let Some(hash) = props.fnv1a_hex {
            card = card.child(row("Hash FNV-1a 64", hash));
        }

        card.child(
            div().pt(px(10.0)).flex().justify_end().child(
                div()
                    .id("props-close")
                    .px(px(14.0))
                    .py(px(5.0))
                    .bg(p.accent)
                    .text_color(p.accent_fg)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.modal = None;
                        this.restore_focus(window, cx);
                        cx.notify();
                    }))
                    .child("Fechar"),
            ),
        )
    }

    fn render_confirm_delete_card(
        &self,
        cfg: ConfirmDeleteModal,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let summary = if cfg.paths.len() == 1 {
            format!(
                "Excluir permanentemente '{}'?",
                cfg.paths[0]
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            )
        } else {
            format!(
                "Excluir permanentemente {} itens selecionados?",
                cfg.paths.len()
            )
        };

        div()
            .id("confirm-del-card")
            .occlude()
            .w(px(440.0))
            .max_w(relative(0.94))
            .rounded(px(16.))
            .bg(p.surface)
            .border_1()
            .border_color(p.danger)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.danger)
                    .child("Excluir permanentemente"),
            )
            .child(div().text_size(px(11.5)).text_color(p.text).child(summary))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child("Esta ação não passa pela Lixeira e não pode ser desfeita."),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(
                        div()
                            .id("del-cancel")
                            .px(px(12.0))
                            .py(px(5.0))
                            .border_1()
                            .border_color(p.border_subtle)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.modal = None;
                                this.restore_focus(window, cx);
                                cx.notify();
                            }))
                            .child("Cancelar"),
                    )
                    .child(
                        div()
                            .id("del-confirm")
                            .px(px(14.0))
                            .py(px(5.0))
                            .bg(p.danger)
                            .text_color(p.bg)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_permanent_delete(window, cx);
                            }))
                            .child("Excluir Agora"),
                    ),
            )
    }
}
