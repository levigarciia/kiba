//! Main file pane renderer: Filter/Search bar, Sortable Column Headers,
//! Virtualized `uniform_list` (`Arc<Vec<VisibleRow>>` — zero row cloning!),
//! inline expandable folders, drag-and-drop, plus Trash / Recent / Devices views.

use crate::state::{ClipOp, ContextMenu, InputFocus, KibaApp};
use ahash::AHashSet;
use gpui::{
    Context, Div, ExternalPaths, FontWeight, MouseButton, MouseDownEvent, div, prelude::*, px,
    uniform_list,
};
use crate::state::RubberBand;
use kiba_core::{PaneLocation, SortColumn, format_size, format_timestamp};
use kiba_system::{eject_block_device, mount_block_device, unmount_block_device};
use kiba_ui::{
    DragGhost, DraggedFiles, Icon, file_icon, file_icon_by_name, icon, icon_tinted, usage_bar,
};
use std::ops::Range;
use std::path::PathBuf;

impl KibaApp {
    pub fn render_pane(
        &mut self,
        pane_idx: usize,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let is_active = self.active_pane == pane_idx;
        let split = self.config.split_view;
        let loc = self.pane(pane_idx).location.clone();
        let current_dir = self.pane(pane_idx).current_dir().cloned();

        let mut container = div()
            .id(("pane-box", pane_idx))
            .on_scroll(cx.listener(move |this, ev: &gpui::ScrollEvent, _, cx| {
                if ev.modifiers.control && this.modal.is_none() {
                    let dy = f32::from(ev.delta.pixel_delta(px(32.)).y);
                    if dy != 0. {
                        this.zoom_by(pane_idx, if dy > 0. { 16 } else { -16 }, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .w(px(width))
            .flex_shrink_0()
            .min_w_0()
            .h_full()
            .bg(p.bg)
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(!self.config.fade, |d| d.rounded(px(16.)))
            .px(px(7.))
            .py(px(if self.config.fade && !self.config.zen {
                crate::view_chrome::PANEL_FADE
            } else {
                5.
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _w, cx| {
                    this.context_menu = None;
                    if this.input_focus != InputFocus::None {
                        this.input_focus = InputFocus::None;
                        cx.notify();
                    }
                    if this.active_pane != pane_idx {
                        this.active_pane = pane_idx;
                        if let Some(d) = this.pane(pane_idx).current_dir() {
                            this.address_input = d.to_string_lossy().into_owned();
                        }
                        this.schedule_preview_for_cursor(cx);
                        cx.notify();
                    }
                }),
            );

        if let Some(drop_dir) = current_dir {
            let dd1 = drop_dir.clone();
            let dd2 = drop_dir;
            container = container
                .drag_over::<DraggedFiles>(move |s, _, _, _| s.border_color(p.accent))
                .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(p.accent))
                .on_drop(cx.listener(move |this, drag: &DraggedFiles, window, cx| {
                    let m = window.modifiers();
                    this.perform_drop(drag, dd1.clone(), m.shift, m.control, cx);
                }))
                .on_drop(cx.listener(move |this, ext: &ExternalPaths, window, cx| {
                    let m = window.modifiers();
                    let drag = DraggedFiles {
                        paths: ext.paths().to_vec(),
                        label: "Externo".into(),
                    };
                    this.perform_drop(&drag, dd2.clone(), m.shift, m.control, cx);
                }));
        }

        // Split pane mini header (shows path when split view is active)
        if split {
            let title = match &loc {
                PaneLocation::Dir(d) => kiba_core::shorten_home(d, &self.home_dir),
                PaneLocation::Devices => "Dispositivos".into(),
                PaneLocation::Trash => "Lixeira".into(),
                PaneLocation::Recent => "Recentes".into(),
            };
            container = container.child(
                div()
                    .h(px(34.0))
                    .rounded(px(10.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .px(px(10.0))
                    .bg(if is_active { p.selected } else { p.bg })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.5))
                    .child(
                        div()
                            .font_weight(if is_active {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_active { p.accent } else { p.text_dim })
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_color(if is_active { p.accent } else { p.text_dim })
                            .child(if is_active { "●" } else { "○" }),
                    ),
            );
        }

        // Dolphin/Yazi toggleable Filter & Recursive Search Bar
        if self.pane(pane_idx).filter_visible {
            container = container.child(self.render_filter_bar(pane_idx, cx));
        }

        match loc {
            PaneLocation::Dir(_) => {
                let view = self.pane(pane_idx).view;
                let columns = if matches!(
                    view,
                    kiba_core::ViewMode::Grid | kiba_core::ViewMode::Gallery
                ) {
                    ((width - 14.) / (self.tile_size(pane_idx) + 22.))
                        .floor()
                        .max(1.) as usize
                } else {
                    1
                };
                if self.pane(pane_idx).columns != columns {
                    self.pane_mut(pane_idx).columns = columns;
                    self.scroll_cursor_into_view(pane_idx);
                }
                if self
                    .pane(pane_idx)
                    .current_dir()
                    .is_some_and(|d| d == std::path::Path::new("/"))
                {
                    container = container.child(
                        div()
                            .rounded(px(9.))
                            .p(px(8.))
                            .bg(p.danger_bg)
                            .text_color(p.danger)
                            .text_size(px(12.))
                            .child("⚠  Raiz do Linux · alterações podem afetar o sistema"),
                    );
                }
                if view == kiba_core::ViewMode::Details {
                    container = container.child(self.render_column_headers(pane_idx, width, cx));
                }
                container = container.child(self.render_file_list(pane_idx, width, cx));
            }
            PaneLocation::Trash => {
                container = container.child(self.render_trash_view(pane_idx, cx));
            }
            PaneLocation::Recent => {
                container = container.child(self.render_recent_view(pane_idx, cx));
            }
            PaneLocation::Devices => {
                container = container.child(self.render_devices_view(pane_idx, cx));
            }
        }

        container
    }

    fn render_filter_bar(&self, pane_idx: usize, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let pane = self.pane(pane_idx);
        let focused = self.input_focus == InputFocus::FilterBar(pane_idx);
        let rec = pane.filter_recursive;
        let reg = pane.filter_regex;
        let searching = pane.searching;

        div()
            .h(px(38.0))
            .flex_shrink_0()
            .w_full()
            .mb(px(4.0))
            .px(px(10.0))
            .rounded(px(10.))
            .bg(p.surface)
            .border_1()
            .border_color(if focused {
                p.border_active
            } else {
                p.border_subtle
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .text_size(px(11.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .text_color(p.accent)
                    .font_weight(FontWeight::BOLD)
                    .child(icon_tinted(
                        if rec { Icon::Search } else { Icon::Filter },
                        13.0,
                        p.accent,
                        p,
                    ))
                    .child(if rec { "Busca recursiva" } else { "Filtro" }),
            )
            .child(
                div()
                    .id(("filter-input", pane_idx))
                    .flex_1()
                    .min_w_0()
                    .h(px(26.0))
                    .rounded(px(8.))
                    .flex_shrink_0()
                    .overflow_hidden()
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
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.active_pane = pane_idx;
                        this.edit_cursor = usize::MAX;
                        this.input_focus = InputFocus::FilterBar(pane_idx);
                        cx.notify();
                    }))
                    .child(if pane.filter.is_empty() && !focused {
                        div().text_color(p.text_dim).child("Digite para filtrar…")
                    } else {
                        div().text_color(p.text).child(if focused {
                            self.with_cursor(&pane.filter)
                        } else {
                            pane.filter.clone()
                        })
                    }),
            )
            .child(
                div()
                    .id(("filter-rec", pane_idx))
                    .px(px(6.0))
                    .py(px(2.0))
                    .border_1()
                    .border_color(if rec {
                        p.border_active
                    } else {
                        p.border_subtle
                    })
                    .bg(if rec { p.selected } else { p.bg })
                    .text_color(if rec { p.accent } else { p.text_muted })
                    .text_size(px(11.5))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.pane_mut(pane_idx).filter_recursive = !rec;
                        this.refresh_pane(pane_idx, cx);
                    }))
                    .child("Recursivo"),
            )
            .child(
                div()
                    .id(("filter-regex", pane_idx))
                    .px(px(6.0))
                    .py(px(2.0))
                    .border_1()
                    .border_color(if reg {
                        p.border_active
                    } else {
                        p.border_subtle
                    })
                    .bg(if reg { p.selected } else { p.bg })
                    .text_color(if reg { p.accent } else { p.text_muted })
                    .text_size(px(11.5))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.pane_mut(pane_idx).filter_regex = !reg;
                        this.refresh_pane(pane_idx, cx);
                    }))
                    .child(".*"),
            )
            .when(searching, |el| {
                el.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.accent)
                        .child("Buscando…"),
                )
            })
            .child(
                div()
                    .id(("filter-close", pane_idx))
                    .px(px(5.0))
                    .text_color(p.text_dim)
                    .cursor_pointer()
                    .hover(|s| s.text_color(p.danger))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        let pane = this.pane_mut(pane_idx);
                        pane.filter.clear();
                        pane.filter_visible = false;
                        pane.filter_recursive = false;
                        if this.input_focus == InputFocus::FilterBar(pane_idx) {
                            this.input_focus = InputFocus::None;
                        }
                        this.refresh_pane(pane_idx, cx);
                    }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_tinted(Icon::Close, 11.0, p.text_dim, p)),
            )
    }

    fn render_column_headers(&self, pane_idx: usize, width: f32, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let sort_col = self.pane(pane_idx).sort_col;
        let sort_desc = self.pane(pane_idx).sort_desc;
        let compact = width < 610.;

        let arrow = |col: SortColumn| -> &'static str {
            if sort_col == col {
                if sort_desc { " ▼" } else { " ▲" }
            } else {
                ""
            }
        };

        let mut hdr = div()
            .h(px(34.0))
            .flex_shrink_0()
            .w_full()
            .px(px(10.0))
            .bg(p.bg)
            .border_b_1()
            .border_color(p.border_subtle)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .text_size(px(11.5))
            .font_weight(FontWeight::BOLD)
            .child(
                div()
                    .id(("col-name", pane_idx))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .text_color(if sort_col == SortColumn::Name {
                        p.accent
                    } else {
                        p.text_dim
                    })
                    .hover(|s| s.text_color(p.text))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.set_sort(pane_idx, SortColumn::Name, cx);
                    }))
                    .child(format!("Nome{}", arrow(SortColumn::Name))),
            );

        if !compact {
            hdr = hdr.child(
                div()
                    .id(("col-kind", pane_idx))
                    .w(px(84.0))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_color(if sort_col == SortColumn::Kind {
                        p.accent
                    } else {
                        p.text_dim
                    })
                    .hover(|s| s.text_color(p.text))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.set_sort(pane_idx, SortColumn::Kind, cx);
                    }))
                    .child(format!("Tipo{}", arrow(SortColumn::Kind))),
            );
        }

        if width < 340. {
            return hdr;
        }
        hdr = hdr.child(
            div()
                .id(("col-size", pane_idx))
                .w(px(76.0))
                .flex_shrink_0()
                .cursor_pointer()
                .text_color(if sort_col == SortColumn::Size {
                    p.accent
                } else {
                    p.text_dim
                })
                .hover(|s| s.text_color(p.text))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.set_sort(pane_idx, SortColumn::Size, cx);
                }))
                .child(format!("Tamanho{}", arrow(SortColumn::Size))),
        );
        if width < 490. {
            return hdr;
        }
        hdr.child(
            div()
                .id(("col-mod", pane_idx))
                .w(px(110.0))
                .flex_shrink_0()
                .cursor_pointer()
                .text_color(if sort_col == SortColumn::Modified {
                    p.accent
                } else {
                    p.text_dim
                })
                .hover(|s| s.text_color(p.text))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.set_sort(pane_idx, SortColumn::Modified, cx);
                }))
                .child(format!("Modificado{}", arrow(SortColumn::Modified))),
        )
    }

    fn render_file_list(
        &mut self,
        pane_idx: usize,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = self.palette;
        if let Some(ref err) = self.pane(pane_idx).error_msg {
            return div()
                .flex_1()
                .p(px(20.0))
                .text_size(px(12.0))
                .text_color(p.danger)
                .child(err.clone())
                .into_any_element();
        }

        let count = self.pane(pane_idx).rows.len();
        if count == 0 {
            let msg = if self.pane(pane_idx).searching {
                "Buscando arquivos…"
            } else if !self.pane(pane_idx).filter.is_empty() {
                "Nenhum item corresponde ao filtro."
            } else {
                "Pasta vazia. Clique com o botão direito ou pressione Ctrl+Shift+N."
            };
            return div()
                .id(("empty-pane", pane_idx))
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(p.text_dim)
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        this.active_pane = pane_idx;
                        this.input_focus = InputFocus::None;
                        this.context_menu = Some(ContextMenu {
                            pane_idx,
                            position: ev.position,
                            target: None,
                            target_is_dir: false,
                        });
                        cx.notify();
                    }),
                )
                .child(msg)
                .into_any_element();
        }

        let scroll_handle = self.pane(pane_idx).scroll.clone();
        let columns = self.pane(pane_idx).columns;
        let view = self.pane(pane_idx).view;
        let gallery = view == kiba_core::ViewMode::Gallery;
        let grid = gallery || view == kiba_core::ViewMode::Grid;
        let tile = self.tile_size(pane_idx).min((width - 36.).max(32.));
        let image_h = tile * if gallery { 0.8 } else { 0.72 };
        let root = self
            .pane(pane_idx)
            .current_dir()
            .is_some_and(|p| p == std::path::Path::new("/"));
        let dense = view == kiba_core::ViewMode::Compact;
        let list = uniform_list(
            ("file-ul", pane_idx),
            count.div_ceil(columns),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                // Captura o deslocamento da área de arquivos na janela para
                // converter coordenadas do mouse em coordenadas de conteúdo.
                this.list_wrap_offset[pane_idx] = window.element_offset();
                let p = this.palette;
                let is_active_pane = this.active_pane == pane_idx;
                let pane = this.pane(pane_idx);
                // O(1) Arc clone — ZERO Vec cloning even with 100,000 files!
                let rows = pane.rows.clone();
                let cursor_idx = pane.cursor_idx;
                let cut_set: AHashSet<PathBuf> = this
                    .clipboard
                    .as_ref()
                    .filter(|c| c.op == ClipOp::Cut)
                    .map(|c| c.paths.iter().cloned().collect())
                    .unwrap_or_default();
                let selected_ordered = if pane.selected.is_empty() {
                    None
                } else {
                    Some(pane.selected_paths_ordered())
                };

                let mut items = Vec::with_capacity(range.len());
                for line in range {
                    let mut strip = div().w_full().flex().flex_row().h(px(if grid {
                        image_h + if gallery { 42. } else { 58. }
                    } else if dense {
                        if this.config.spacious { 32. } else { 26. }
                    } else {
                        if this.config.spacious { 44. } else { 36. }
                    }));
                    for idx in line * columns..((line + 1) * columns).min(count) {
                        let Some(row) = rows.get(idx) else {
                            continue;
                        };
                        let e = &row.entry;
                        let is_sel = this.pane(pane_idx).selected.contains(&e.path);
                        let is_cursor = idx == cursor_idx;
                        let is_cut = cut_set.contains(&e.path);
                        let protected = root
                            && matches!(
                                e.name.as_str(),
                                "etc"
                                    | "boot"
                                    | "usr"
                                    | "bin"
                                    | "sbin"
                                    | "lib"
                                    | "lib64"
                                    | "sys"
                                    | "proc"
                                    | "dev"
                                    | "root"
                                    | "var"
                                    | "run"
                                    | "opt"
                            );
                        let label = if protected {
                            format!("⚠  {}", e.name)
                        } else {
                            e.name.clone()
                        };

                        let row_bg = if is_sel {
                            if is_active_pane {
                                p.selected
                            } else {
                                p.selected_inactive
                            }
                        } else if is_cursor && is_active_pane {
                            p.surface_alt
                        } else {
                            p.bg
                        };

                        let left_bar = if is_cursor && is_active_pane {
                            p.border_active
                        } else if is_sel {
                            p.accent_soft
                        } else {
                            gpui::rgba(0)
                        };

                        let indent_px = ((row.depth as f32) * 16.0).min((width - 250.).max(0.));
                        let path_click = e.path.clone();
                        let path_expand = e.path.clone();
                        let path_rclick = e.path.clone();
                        let is_dir = e.is_dir;
                        let mut p = p;
                        if protected {
                            p.accent = p.danger;
                        } else if is_dir
                            && let Some(&shade) = this.config.folder_colors.get(&e.path)
                        {
                            p.accent = gpui::rgb(shade);
                            p.accent_soft = p.accent;
                        }

                        let drag_paths = if is_sel {
                            selected_ordered
                                .clone()
                                .unwrap_or_else(|| vec![e.path.clone()])
                        } else {
                            vec![e.path.clone()]
                        };
                        let drag_label = if drag_paths.len() == 1 {
                            e.name.clone()
                        } else {
                            format!("{} itens", drag_paths.len())
                        };
                        let drag_payload = DraggedFiles {
                            paths: drag_paths,
                            label: drag_label,
                        };
                        let ghost_palette = p;

                        let size_str = if e.is_dir {
                            match this.dir_sizes.get(&e.path) {
                                Some((b, items_c)) => format!("{} ({items_c})", format_size(*b)),
                                None => "—".into(),
                            }
                        } else {
                            format_size(e.size)
                        };

                        let mut row_el = div()
                            .id(("row", pane_idx * 1_000_000 + idx))
                            .h_full()
                            .rounded(px(p.radius))
                            .overflow_hidden()
                            .w(gpui::relative(1. / columns as f32))
                            .px(px(8.0))
                            .bg(row_bg)
                            .border_1()
                            .border_color(if grid { left_bar } else { gpui::rgba(0) })
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.))
                            .cursor_pointer()
                            .hover(move |s| if is_sel { s } else { s.bg(p.hover) })
                            .on_drag(drag_payload, move |drag, _offset, _window, cx| {
                                cx.new(|_| DragGhost {
                                    drag: drag.clone(),
                                    palette: ghost_palette,
                                })
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                    cx.stop_propagation();
                                    this.context_menu = None;
                                    this.input_focus = InputFocus::None;
                                    this.active_pane = pane_idx;
                                    this.address_input = this
                                        .active()
                                        .current_dir()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_default();
                                    let mods = ev.modifiers;
                                    let pane = this.pane_mut(pane_idx);
                                    if mods.shift {
                                        let anchor = pane.anchor_idx.unwrap_or(pane.cursor_idx);
                                        pane.anchor_idx = Some(anchor);
                                        let lo = anchor.min(idx);
                                        let hi = anchor.max(idx);
                                        pane.selected.clear();
                                        for r in &pane.rows
                                            [lo..=hi.min(pane.rows.len().saturating_sub(1))]
                                        {
                                            pane.selected.insert(r.entry.path.clone());
                                        }
                                        pane.cursor_idx = idx;
                                    } else if mods.control {
                                        if !pane.selected.remove(&path_click) {
                                            pane.selected.insert(path_click.clone());
                                        }
                                        pane.cursor_idx = idx;
                                        pane.anchor_idx = Some(idx);
                                    } else {
                                        pane.selected.clear();
                                        pane.selected.insert(path_click.clone());
                                        pane.cursor_idx = idx;
                                        pane.anchor_idx = Some(idx);
                                    }
                                    if ev.click_count >= 2 {
                                        this.activate_path(
                                            pane_idx,
                                            path_click.clone(),
                                            is_dir,
                                            cx,
                                        );
                                    } else {
                                        this.schedule_preview_for_cursor(cx);
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                    cx.stop_propagation();
                                    this.active_pane = pane_idx;
                                    this.input_focus = InputFocus::None;
                                    this.address_input = this
                                        .active()
                                        .current_dir()
                                        .map(|p| p.display().to_string())
                                        .unwrap_or_default();
                                    let pane = this.pane_mut(pane_idx);
                                    if !pane.selected.contains(&path_rclick) {
                                        pane.selected.clear();
                                        pane.selected.insert(path_rclick.clone());
                                        pane.cursor_idx = idx;
                                    }
                                    this.context_menu = Some(ContextMenu {
                                        pane_idx,
                                        position: ev.position,
                                        target: Some(path_rclick.clone()),
                                        target_is_dir: is_dir,
                                    });
                                    cx.notify();
                                }),
                            );

                        // Drop target directly onto subfolders!
                        if is_dir {
                            let drop_sub = e.path.clone();
                            row_el = row_el
                                .drag_over::<DraggedFiles>(move |s, _, _, _| {
                                    s.bg(p.selected).border_1().border_color(p.accent)
                                })
                                .on_drop(cx.listener(
                                    move |this, drag: &DraggedFiles, window, cx| {
                                        cx.stop_propagation();
                                        let m = window.modifiers();
                                        this.perform_drop(
                                            drag,
                                            drop_sub.clone(),
                                            m.shift,
                                            m.control,
                                            cx,
                                        );
                                    },
                                ));
                        }

                        if grid {
                            let thumb = if !kiba_system::is_gvfs_path(&e.path)
                                && ((!is_dir && kiba_core::is_previewable_image(&e.path))
                                    || (gallery && is_dir && !root && !e.is_symlink))
                            {
                                this.thumbnails
                                    .get((e.path.clone(), e.modified, e.size), cx)
                            } else {
                                None
                            };
                            let visual = match thumb {
                                Some(img) => gpui::img(img)
                                    .size_full()
                                    .object_fit(if gallery {
                                        gpui::ObjectFit::Cover
                                    } else {
                                        gpui::ObjectFit::Contain
                                    })
                                    .into_any_element(),
                                None => file_icon(
                                    e,
                                    (image_h * if is_dir { 0.68 } else { 0.58 }).clamp(16., 180.),
                                    p,
                                ),
                            };
                            strip = strip.child(
                                row_el
                                    .flex_col()
                                    .py(px(8.))
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .h(px(image_h))
                                            .rounded(px(p.radius))
                                            .overflow_hidden()
                                            .w_full()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(visual),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .text_center()
                                            .text_size(px(11.))
                                            .line_height(px(14.))
                                            .h(px(if gallery { 15. } else { 28. }))
                                            .when(gallery, |d| {
                                                d.whitespace_nowrap().text_ellipsis()
                                            })
                                            .overflow_hidden()
                                            .text_color(if protected {
                                                p.danger
                                            } else if is_cut {
                                                p.text_dim
                                            } else {
                                                p.text
                                            })
                                            .child(label.clone()),
                                    ),
                            );
                            continue;
                        }
                        // Name cell: tree indent + inline expand chevron + icon + filename
                        let mut name_cell = div()
                            .flex_1()
                            .min_w_0()
                            .pl(px(indent_px))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0));

                        if is_dir {
                            name_cell = name_cell.child(
                                div()
                                    .id(("exp", pane_idx * 1_000_000 + idx))
                                    .w(px(14.0))
                                    .flex_shrink_0()
                                    .text_size(px(11.5))
                                    .text_color(if row.is_expanded {
                                        p.accent
                                    } else {
                                        p.text_dim
                                    })
                                    .hover(|s| s.text_color(p.accent))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _w, cx| {
                                            cx.stop_propagation();
                                            this.toggle_expand_dir(
                                                pane_idx,
                                                path_expand.clone(),
                                                cx,
                                            );
                                        }),
                                    )
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_tinted(
                                        if row.is_expanded {
                                            Icon::ChevronDown
                                        } else {
                                            Icon::ChevronRight
                                        },
                                        11.0,
                                        if row.is_expanded {
                                            p.accent
                                        } else {
                                            p.text_dim
                                        },
                                        p,
                                    )),
                            );
                        } else {
                            name_cell = name_cell.child(div().w(px(14.0)).flex_shrink_0());
                        }

                        name_cell = name_cell
                            .child(
                                div()
                                    .w(px(19.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(file_icon(e, 16., p)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_weight(if is_dir {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if protected {
                                        p.danger
                                    } else if is_cut {
                                        p.text_dim
                                    } else if is_sel {
                                        p.accent
                                    } else if e.is_hidden {
                                        p.text_muted
                                    } else {
                                        p.text
                                    })
                                    .child(label.clone()),
                            );

                        let compact = dense || width < 610.;
                        row_el = row_el.child(name_cell);
                        if !compact {
                            row_el = row_el.child(
                                div()
                                    .w(px(84.0))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(e.kind_label),
                            );
                        }
                        if !dense && width >= 340. {
                            row_el = row_el.child(
                                div()
                                    .w(px(76.0))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(11.5))
                                    .text_color(p.text_muted)
                                    .child(size_str),
                            );
                        }
                        if !dense && width >= 490. {
                            row_el = row_el.child(
                                div()
                                    .w(px(110.0))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(format_timestamp(e.modified)),
                            );
                        }
                        strip = strip.child(row_el);
                    }
                    items.push(strip);
                }
                items
            }),
        )
        .track_scroll(&scroll_handle)
        .size_full();

        let offset = self.list_wrap_offset[pane_idx];
        let mut wrap = div()
            .id(("list-wrap", pane_idx))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                    this.active_pane = pane_idx;
                    this.input_focus = InputFocus::None;
                    this.context_menu = Some(ContextMenu {
                        pane_idx,
                        position: ev.position,
                        target: None,
                        target_is_dir: false,
                    });
                    cx.notify();
                }),
            )
            // Arrastar no fundo da lista inicia a seleção por área (marquee).
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                    if this.rubber_band.is_some() {
                        return;
                    }
                    this.context_menu = None;
                    if this.input_focus != InputFocus::None {
                        this.input_focus = InputFocus::None;
                    }
                    this.active_pane = pane_idx;
                    this.rubber_band = Some(RubberBand {
                        pane_idx,
                        start: ev.position,
                        end: ev.position,
                    });
                    cx.notify();
                }),
            )
            .child(list);

        if let Some(band) = &self.rubber_band {
            if band.pane_idx == pane_idx {
                wrap = wrap.child(
                    div()
                        .absolute()
                        .left((band.start.x.min(band.end.x)) - offset.x)
                        .top((band.start.y.min(band.end.y)) - offset.y)
                        .w((band.end.x - band.start.x).abs())
                        .h((band.end.y - band.start.y).abs())
                        .border_1()
                        .border_color(p.accent)
                        .bg(gpui::Rgba {
                            r: p.accent.r,
                            g: p.accent.g,
                            b: p.accent.b,
                            a: 0.15,
                        }),
                );
            }
        }

        wrap.into_any_element()
    }

    /// Finaliza o arraste de área (marquee): seleciona todas as faixas de linhas
    /// cujo intervalo vertical se sobrepõe ao retângulo do arraste.
    pub fn apply_rubber_band(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let Some(band) = self.rubber_band.take() else {
            return;
        };
        // Um clique sem arrasto (ou arrasto abaixo do limiar) não seleciona área:
        // apenas limpa a seleção, como clicar no fundo da lista.
        let dx: f32 = (band.end.x - band.start.x).abs().into();
        let dy: f32 = (band.end.y - band.start.y).abs().into();
        if dx < 6.0 && dy < 6.0 {
            self.pane_mut(pane_idx).selected.clear();
            cx.notify();
            return;
        }
        // Lê os dados do painel dentro de um escopo para liberar o empréstimo
        // imutável antes de mutar a seleção abaixo.
        let (count, cursor_idx, rows, columns, strip_height, offset, scroll) = {
            let pane = self.pane(pane_idx);
            let count = pane.rows.len();
            let cursor_idx = pane.cursor_idx;
            if count == 0 {
                cx.notify();
                return;
            }
            let view = pane.view;
            let grid = matches!(view, kiba_core::ViewMode::Grid | kiba_core::ViewMode::Gallery);
            let columns = if grid { pane.columns.max(1) } else { 1 };
            let tile = self.tile_size(pane_idx);
            let image_h = tile * if view == kiba_core::ViewMode::Gallery { 0.8 } else { 0.72 };
            let strip_height = if grid {
                image_h + if view == kiba_core::ViewMode::Gallery { 42. } else { 58. }
            } else if view == kiba_core::ViewMode::Compact {
                if self.config.spacious { 32. } else { 26. }
            } else {
                if self.config.spacious { 44. } else { 36. }
            };
            let offset = self.list_wrap_offset[pane_idx];
            let scroll = pane.scroll.0.borrow().base_handle.offset().y;
            let rows = pane.rows.clone();
            (count, cursor_idx, rows, columns, strip_height, offset, scroll)
        };

        let band_top: f32 =
            f32::from(band.start.y.min(band.end.y) - offset.y + scroll).max(0.0);
        let band_bottom: f32 = f32::from(band.start.y.max(band.end.y) - offset.y + scroll);

        let mut selected = std::collections::HashSet::new();
        let num_strips = count.div_ceil(columns);
        for strip in 0..num_strips {
            let strip_top = strip as f32 * strip_height;
            let strip_bottom = strip_top + strip_height;
            if strip_bottom <= band_top || strip_top >= band_bottom {
                continue;
            }
            let lo = strip * columns;
            let hi = ((strip + 1) * columns).min(count);
            for idx in lo..hi {
                if let Some(row) = rows.get(idx) {
                    selected.insert(row.entry.path.clone());
                }
            }
        }

        if selected.is_empty() {
            // Nada sob o arraste: mantém a seleção atual (ou limpa se clicou sem arrastar).
            self.pane_mut(pane_idx).selected.clear();
        } else {
            self.pane_mut(pane_idx).selected.extend(selected);
        }
        self.pane_mut(pane_idx).cursor_idx = cursor_idx;
        cx.notify();
    }

    fn render_trash_view(&mut self, pane_idx: usize, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let rows = self.pane(pane_idx).trash_rows.clone();

        let header = div()
            .h(px(36.0))
            .px(px(12.0))
            .mb(px(4.0))
            .rounded(px(10.))
            .bg(p.surface)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .child(format!("{} item(ns) na Lixeira", rows.len())),
            )
            .when(!rows.is_empty(), |el| {
                el.child(
                    div()
                        .id(("btn-empty-trash", pane_idx))
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.danger)
                        .bg(p.danger_bg)
                        .text_color(p.danger)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _w, cx| this.empty_trash_now(cx)))
                        .child("Esvaziar Lixeira"),
                )
            });

        if rows.is_empty() {
            return div().flex_1().flex().flex_col().child(header).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(p.text_dim)
                    .child("A Lixeira está vazia."),
            );
        }

        let scroll = self.pane(pane_idx).scroll.clone();
        let count = rows.len();
        let ul = uniform_list(
            ("trash-ul", pane_idx),
            count,
            cx.processor(move |this, range: Range<usize>, _w, cx| {
                let p = this.palette;
                let rows = this.pane(pane_idx).trash_rows.clone();
                let mut out = Vec::with_capacity(range.len());
                for idx in range {
                    let Some(tr) = rows.get(idx) else { continue };
                    let name_restore = tr.trash_name.clone();
                    let name_del = tr.trash_name.clone();
                    let orig = kiba_core::shorten_home(&tr.original_path, &this.home_dir);
                    out.push(
                        div()
                            .id(("tr-row", pane_idx * 100_000 + idx))
                            .h(px(32.0))
                            .px(px(12.0))
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .text_size(px(11.0))
                            .hover(|s| s.bg(p.hover))
                            .child(file_icon_by_name(
                                &tr.display_name,
                                tr.is_dir,
                                false,
                                0,
                                if tr.is_dir { "󰉋" } else { "󰈔" },
                                16.0,
                                p,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(p.text)
                                    .child(tr.display_name.clone()),
                            )
                            .child(
                                div()
                                    .w(px(220.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(orig),
                            )
                            .child(
                                div()
                                    .w(px(125.0))
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(tr.deletion_date.clone()),
                            )
                            .child(
                                div()
                                    .id(("tr-res", pane_idx * 100_000 + idx))
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(p.border_active)
                                    .text_color(p.accent)
                                    .text_size(px(11.5))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.selected))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.restore_trash_items(vec![name_restore.clone()], cx);
                                    }))
                                    .child("Restaurar"),
                            )
                            .child(
                                div()
                                    .id(("tr-del", pane_idx * 100_000 + idx))
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(p.border_subtle)
                                    .text_color(p.danger)
                                    .text_size(px(11.5))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.danger_bg).border_color(p.danger))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.delete_trash_items(vec![name_del.clone()], cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_tinted(Icon::Close, 11.0, p.danger, p)),
                            ),
                    );
                }
                out
            }),
        )
        .track_scroll(&scroll)
        .size_full();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            .child(div().flex_1().min_h_0().child(ul))
    }

    fn render_recent_view(&mut self, pane_idx: usize, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let rows = self.pane(pane_idx).recent_rows.clone();
        if rows.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(p.text_dim)
                .child("Nenhum arquivo recente encontrado.");
        }

        let scroll = self.pane(pane_idx).scroll.clone();
        let ul = uniform_list(
            ("rec-ul", pane_idx),
            rows.len(),
            cx.processor(move |this, range: Range<usize>, _w, cx| {
                let p = this.palette;
                let rows = this.pane(pane_idx).recent_rows.clone();
                let mut out = Vec::with_capacity(range.len());
                for idx in range {
                    let Some(r) = rows.get(idx) else { continue };
                    let path_open = r.path.clone();
                    let parent_open = r.path.parent().map(|d| d.to_path_buf());
                    let is_dir = r.is_dir;
                    out.push(
                        div()
                            .id(("rec-row", pane_idx * 100_000 + idx))
                            .h(px(34.0))
                            .rounded(px(10.))
                            .px(px(12.0))
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .text_size(px(11.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.hover))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.activate_path(pane_idx, path_open.clone(), is_dir, cx);
                            }))
                            .child(file_icon_by_name(
                                &r.name, r.is_dir, false, 0, r.icon, 16.0, p,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(p.text)
                                    .child(r.name.clone()),
                            )
                            .child(
                                div()
                                    .w(px(220.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(r.parent_display.clone()),
                            )
                            .when_some(parent_open, |el, par| {
                                el.child(
                                    div()
                                        .id(("rec-go", pane_idx * 100_000 + idx))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(8.))
                                        .bg(p.surface_alt)
                                        .text_size(px(11.5))
                                        .text_color(p.text_muted)
                                        .hover(|s| {
                                            s.border_color(p.border_active).text_color(p.accent)
                                        })
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            cx.stop_propagation();
                                            this.navigate_to(
                                                pane_idx,
                                                PaneLocation::Dir(par.clone()),
                                                cx,
                                            );
                                        }))
                                        .child("Abrir pasta"),
                                )
                            })
                            .child(
                                div()
                                    .w(px(120.0))
                                    .text_size(px(11.5))
                                    .text_color(p.text_dim)
                                    .child(format_timestamp(r.modified)),
                            ),
                    );
                }
                out
            }),
        )
        .track_scroll(&scroll)
        .size_full();

        div().flex_1().min_h_0().child(ul)
    }

    fn render_devices_view(&mut self, pane_idx: usize, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let devs = self.storage.devices.clone();
        let scroll = self.pane(pane_idx).devices_scroll.clone();

        let mut grid = div()
            .id(("devs-scroll", pane_idx))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pb(px(6.0))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(format!("Dispositivos  ·  {}", devs.len())),
                    )
                    .child(
                        div()
                            .id(("devs-refresh", pane_idx))
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(8.))
                            .bg(p.surface_alt)
                            .border_color(p.border_subtle)
                            .text_size(px(11.5))
                            .text_color(p.text_muted)
                            .cursor_pointer()
                            .hover(|s| s.border_color(p.border_active).text_color(p.accent))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .on_click(cx.listener(|this, _, _w, cx| this.refresh_storage(cx)))
                            .child(icon_tinted(Icon::Refresh, 13.0, p.text_muted, p))
                            .child("Atualizar"),
                    ),
            );

        for (idx, dev) in devs.into_iter().enumerate() {
            let mp_open = dev.mount_point.clone();
            let dp_act = dev.device_path.clone();
            let is_mounted = dev.mount_point.is_some();
            let removable = dev.removable;
            let frac = dev.used_fraction();

            let mut card = div()
                .p(px(16.))
                .rounded(px(14.))
                .flex_shrink_0()
                .bg(p.surface)
                .border_color(p.border_subtle)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .hover(|s| s.border_color(p.border))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(icon(
                                    Icon::from_device(
                                        dev.is_network,
                                        dev.removable,
                                        &dev.device_path,
                                    ),
                                    22.0,
                                    p,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text)
                                                .child(dev.name.clone()),
                                        )
                                        .child(
                                            div().text_size(px(11.5)).text_color(p.text_dim).child(
                                                format!(
                                                    "{} · {} {}",
                                                    dev.device_path, dev.fs_type, dev.model
                                                ),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .when_some(mp_open, |el, mp| {
                                    el.child(
                                        div()
                                            .id(("dev-open", pane_idx * 1000 + idx))
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(8.))
                                            .bg(p.selected)
                                            .text_color(p.accent)
                                            .text_size(px(11.5))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.navigate_to(
                                                    pane_idx,
                                                    PaneLocation::Dir(mp.clone()),
                                                    cx,
                                                );
                                            }))
                                            .child("Abrir"),
                                    )
                                })
                                .when(!is_mounted || dev.can_detach, |el| {
                                    el.child(
                                        div()
                                            .id(("dev-toggle", pane_idx * 1000 + idx))
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(8.))
                                            .bg(p.surface_alt)
                                            .text_color(p.text_muted)
                                            .text_size(px(11.5))
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(p.border).text_color(p.text))
                                            .on_click(cx.listener(move |_this, _, _w, cx| {
                                                let dp = dp_act.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            if is_mounted {
                                                                if removable {
                                                                    eject_block_device(&dp)
                                                                } else {
                                                                    unmount_block_device(&dp)
                                                                }
                                                                .map(|_| None)
                                                            } else {
                                                                mount_block_device(&dp).map(Some)
                                                            }
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |app, cx| match res {
                                                        Ok(Some(mp)) => {
                                                            app.refresh_storage(cx);
                                                            app.navigate_to(
                                                                pane_idx,
                                                                PaneLocation::Dir(mp),
                                                                cx,
                                                            );
                                                        }
                                                        Ok(None) => {
                                                            app.set_toast("Desmontado", false, cx);
                                                            app.refresh_storage(cx);
                                                        }
                                                        Err(e) => app.set_toast(e, true, cx),
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child(if is_mounted {
                                                if removable { "Ejetar" } else { "Desmontar" }
                                            } else {
                                                "Montar"
                                            }),
                                    )
                                }),
                        ),
                );

            if dev.total_bytes > 0 {
                let used = dev.total_bytes.saturating_sub(dev.avail_bytes);
                card = card.child(usage_bar(frac, 5.0, true, p)).child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .text_size(px(11.5))
                        .text_color(p.text_muted)
                        .child(format!(
                            "Usado: {} ({:.0}%)",
                            format_size(used),
                            frac * 100.0
                        ))
                        .child(format!(
                            "Livre: {} / {}",
                            format_size(dev.avail_bytes),
                            format_size(dev.total_bytes)
                        )),
                );
            }
            grid = grid.child(card);
        }

        div().flex_1().min_h_0().flex().flex_col().child(grid)
    }
}
