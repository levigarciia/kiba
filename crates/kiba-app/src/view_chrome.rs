//! ACID Top Chrome (tabs, navigation, breadcrumbs/address bar, toggles, close button)
//! and Resizable Sidebar (Places/Favorites drop targets, Recents, Trash badge, Devices, SSH).

use crate::state::{InputFocus, KibaApp, ModalState};
use gpui::{Context, Div, ExternalPaths, FontWeight, MouseButton, Window, div, prelude::*, px};
use kiba_core::{PaneLocation, format_size};
use kiba_system::{
    eject_block_device, mount_block_device, open_ssh_in_terminal, open_terminal_in,
    unmount_block_device,
};
use kiba_ui::{DraggedFiles, Icon, build_breadcrumbs, icon, icon_tinted, usage_bar};
use std::path::PathBuf;

pub(crate) const PANEL_FADE: f32 = 14.;

impl KibaApp {
    pub fn render_top_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let compact = window.viewport_size().width < px(810.);
        let ap = self.active_pane;
        let can_back = !self.pane(ap).history_back.is_empty();
        let can_fwd = !self.pane(ap).history_fwd.is_empty();

        // Row 1: Brand + Dolphin-style Tabs + Global ACID action pills + Close button
        let mut tab_strip = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.0))
            .flex_1()
            .min_w_0()
            .overflow_hidden();

        let tabs_meta: Vec<(String, bool)> = self.groups[ap]
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| (t.tab_title(&self.home_dir), i == self.groups[ap].active_tab))
            .collect();
        let multi_tab = tabs_meta.len() > 1;

        for (idx, (title, active)) in tabs_meta.into_iter().enumerate() {
            let mut tab_el = div()
                .id(("tab", idx))
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(10.))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .bg(if active { p.selected } else { p.surface })
                .text_size(px(12.0))
                .font_weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { p.accent } else { p.text_muted })
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .hover(|s| s.text_color(p.text))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.select_tab(ap, idx, cx);
                }))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(title),
                );

            if multi_tab {
                tab_el = tab_el.child(
                    div()
                        .id(("tab-close", idx))
                        .flex_shrink_0()
                        .px(px(3.0))
                        .rounded(px(4.))
                        .text_size(px(10.0))
                        .text_color(p.text_dim)
                        .hover(|s| s.text_color(p.danger))
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            cx.stop_propagation();
                            this.close_tab(ap, idx, cx);
                        }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_tinted(Icon::Close, 10.0, p.text_dim, p)),
                );
            }
            tab_strip = tab_strip.child(tab_el);
        }

        tab_strip = tab_strip.child(
            div()
                .id("btn-new-tab")
                .flex_shrink_0()
                .h(px(26.0))
                .w(px(26.0))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(p.text_dim)
                .cursor_pointer()
                .hover(|s| s.bg(p.hover).text_color(p.accent))
                .on_click(cx.listener(|this, _, _w, cx| this.new_tab(cx)))
                .child(icon_tinted(Icon::Plus, 13.0, p.text_dim, p)),
        );

        let top_row = div()
            .h(px(44.0))
            .w_full()
            .bg(p.surface)
            .px(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(7.))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(icon(Icon::Folder, 22., p))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("Kiba"),
                    ),
            )
            .child(tab_strip)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(self.toolbar_icon_btn(
                        "btn-split",
                        Icon::Split,
                        if compact { "" } else { "Dividir" },
                        self.config.split_view,
                        cx.listener(|this, _, _w, cx| this.toggle_split(cx)),
                    ))
                    .when(self.active().current_dir().is_some(), |top| {
                        top.child(self.toolbar_icon_btn(
                            "btn-preview",
                            Icon::Preview,
                            if compact { "" } else { "Prévia" },
                            self.config.show_preview,
                            cx.listener(|this, _, _w, cx| this.toggle_preview(cx)),
                        ))
                        .child(self.toolbar_icon_btn(
                            "btn-hidden",
                            Icon::Hidden,
                            if compact { "" } else { "Ocultos" },
                            self.config.show_hidden,
                            cx.listener(|this, _, _w, cx| this.toggle_hidden(cx)),
                        ))
                    })
                    .child(self.toolbar_toggle_btn(
                        "btn-theme",
                        if compact {
                            "◐"
                        } else {
                            if self.config.custom.is_some() {
                                "Meu tema"
                            } else {
                                self.config.theme.label()
                            }
                        },
                        false,
                        cx.listener(|this, _, _w, cx| {
                            this.input_focus = InputFocus::None;
                            this.context_menu = None;
                            this.modal = Some(ModalState::Themes);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .id("btn-win-close")
                            .h(px(24.0))
                            .w(px(26.0))
                            .ml(px(4.0))
                            .rounded(px(9.))
                            .border_color(p.border_subtle)
                            .bg(p.bg)
                            .text_color(p.text_muted)
                            .text_size(px(12.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| {
                                s.bg(p.danger_bg)
                                    .border_color(p.danger)
                                    .text_color(p.danger)
                            })
                            .on_click(cx.listener(|_this, _, window, cx| {
                                window.remove_window();
                                cx.notify();
                            }))
                            .child(icon_tinted(Icon::Close, 11.5, p.text_muted, p)),
                    ),
            );

        // Row 2: Navigation + Clickable Breadcrumbs / Editable Path Bar + Quick Actions
        let nav_bar = div()
            .h(px(46.0))
            .pb(px(6.))
            .w_full()
            .bg(p.surface)
            .px(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .child(self.nav_icon_btn(
                "nav-back",
                Icon::Back,
                can_back,
                cx.listener(move |this, _, _w, cx| this.go_back(ap, cx)),
            ))
            .child(self.nav_icon_btn(
                "nav-fwd",
                Icon::Forward,
                can_fwd,
                cx.listener(move |this, _, _w, cx| this.go_forward(ap, cx)),
            ))
            .child(self.nav_icon_btn(
                "nav-up",
                Icon::Up,
                self.pane(ap).current_dir().is_some(),
                cx.listener(move |this, _, _w, cx| this.go_up(ap, cx)),
            ))
            .child(self.render_address_or_breadcrumbs(ap, cx))
            .when_some(self.active().current_dir(), |el, d| {
                let pinned = self.config.favorites.iter().any(|f| f.path == *d);
                el.child(self.toolbar_icon_btn(
                    "star",
                    if pinned {
                        Icon::Star
                    } else {
                        Icon::StarOutline
                    },
                    "",
                    pinned,
                    cx.listener(|this, _, _, cx| this.toggle_favorite_current(cx)),
                ))
            })
            .when(self.active().current_dir().is_some(), |nav| {
                nav.child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .bg(p.bg)
                        .p(px(3.))
                        .rounded(px(12.))
                        .child(self.toolbar_icon_btn(
                            "details",
                            Icon::ViewDetails,
                            "",
                            self.active().view == kiba_core::ViewMode::Details,
                            cx.listener(|this, _, _, cx| {
                                this.set_view(kiba_core::ViewMode::Details, cx)
                            }),
                        ))
                        .child(self.toolbar_icon_btn(
                            "compact",
                            Icon::ViewCompact,
                            "",
                            self.active().view == kiba_core::ViewMode::Compact,
                            cx.listener(|this, _, _, cx| {
                                this.set_view(kiba_core::ViewMode::Compact, cx)
                            }),
                        ))
                        .child(self.toolbar_icon_btn(
                            "grid",
                            Icon::ViewGrid,
                            "",
                            self.active().view == kiba_core::ViewMode::Grid,
                            cx.listener(|this, _, _, cx| {
                                this.set_view(kiba_core::ViewMode::Grid, cx)
                            }),
                        ))
                        .child(self.toolbar_icon_btn(
                            "gallery",
                            Icon::ViewGallery,
                            "",
                            self.active().view == kiba_core::ViewMode::Gallery,
                            cx.listener(|this, _, _, cx| {
                                this.set_view(kiba_core::ViewMode::Gallery, cx)
                            }),
                        )),
                )
                .child(self.toolbar_icon_btn(
                    "btn-filter",
                    Icon::Search,
                    "/",
                    self.pane(ap).filter_visible,
                    cx.listener(move |this, _, _w, cx| {
                        let pane = this.pane_mut(ap);
                        pane.filter_visible = !pane.filter_visible;
                        if pane.filter_visible {
                            this.edit_cursor = usize::MAX;
                            this.input_focus = InputFocus::FilterBar(ap);
                        } else {
                            pane.filter.clear();
                            pane.filter_recursive = false;
                            this.input_focus = InputFocus::None;
                            this.refresh_pane(ap, cx);
                        }
                        cx.notify();
                    }),
                ))
                .child(self.toolbar_icon_btn(
                    "btn-mkdir",
                    Icon::NewFolder,
                    if compact { "" } else { "Nova pasta" },
                    false,
                    cx.listener(|this, _, _w, cx| this.open_new_folder_prompt(cx)),
                ))
                .child(self.toolbar_icon_btn(
                    "btn-term",
                    Icon::Terminal,
                    "",
                    false,
                    cx.listener(move |this, _, _w, cx| {
                        if let Some(dir) = this.pane(ap).current_dir().cloned() {
                            if let Err(e) = open_terminal_in(&dir) {
                                this.set_toast(e, true, cx);
                            }
                        }
                    }),
                ))
            });

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(top_row)
            .child(nav_bar)
    }

    fn render_address_or_breadcrumbs(
        &self,
        pane_idx: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let editing = self.input_focus == InputFocus::AddressBar;

        let mut bar = div()
            .id("address-bar")
            .flex_1()
            .min_w_0()
            .h(px(34.0))
            .px(px(10.0))
            .bg(p.bg)
            .border_1()
            .rounded(px(12.))
            .border_color(if editing {
                p.border_active
            } else {
                p.border_subtle
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .overflow_hidden();

        if editing {
            return bar.child(
                div()
                    .flex_1()
                    .text_size(px(12.5))
                    .text_color(p.text)
                    .child(self.with_cursor(&self.address_input)),
            );
        }

        match &self.pane(pane_idx).location {
            PaneLocation::Dir(dir) => {
                let segs = build_breadcrumbs(dir, &self.home_dir, &self.config.ssh_bookmarks);
                let total = segs.len();
                for (i, (label, path)) in segs.into_iter().enumerate() {
                    let is_last = i + 1 == total;
                    if i > 0 {
                        bar = bar.child(icon_tinted(Icon::ChevronRight, 10.0, p.text_dim, p));
                    }
                    let drop_path = path.clone();
                    let nav_path = path.clone();
                    bar = bar.child(
                        div()
                            .id(("crumb", i))
                            .px(px(5.0))
                            .py(px(1.0))
                            .text_size(px(12.5))
                            .font_weight(if is_last {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if is_last { p.accent } else { p.text_muted })
                            .cursor_pointer()
                            .hover(|s| s.bg(p.hover).text_color(p.text))
                            .drag_over::<DraggedFiles>(move |s, _, _, _| {
                                s.bg(p.selected).rounded(px(9.)).border_color(p.accent)
                            })
                            .on_drop(cx.listener(move |this, drag: &DraggedFiles, window, cx| {
                                let m = window.modifiers();
                                this.perform_drop(drag, drop_path.clone(), m.shift, m.control, cx);
                            }))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                cx.stop_propagation();
                                this.navigate_to(pane_idx, PaneLocation::Dir(nav_path.clone()), cx);
                            }))
                            .child(label),
                    );
                }
                // Clicking empty tail opens editable path bar (Thunar/Dolphin ergonomics)
                bar = bar.child(
                    div()
                        .id("crumb-tail-edit")
                        .flex_1()
                        .h_full()
                        .cursor_text()
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            if let Some(d) = this.pane(pane_idx).current_dir() {
                                this.address_input = d.to_string_lossy().into_owned();
                            }
                            this.edit_cursor = usize::MAX;
                            this.input_focus = InputFocus::AddressBar;
                            cx.notify();
                        })),
                );
            }
            PaneLocation::Devices => {
                bar = bar.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(icon(Icon::Drive, 15.0, p))
                        .child("Dispositivos & Armazenamento"),
                );
            }
            PaneLocation::Trash => {
                bar = bar.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(icon_tinted(
                            if self.trash_count > 0 {
                                Icon::TrashFull
                            } else {
                                Icon::Trash
                            },
                            15.0,
                            p.accent,
                            p,
                        ))
                        .child(format!("Lixeira ({} itens)", self.trash_count)),
                );
            }
            PaneLocation::Recent => {
                bar = bar.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(icon_tinted(Icon::Recent, 15.0, p.accent, p))
                        .child("Arquivos Recentes"),
                );
            }
        }
        bar
    }

    fn nav_icon_btn(
        &self,
        id: &'static str,
        kind: Icon,
        enabled: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        let fg = if enabled { p.text } else { p.text_dim };
        let mut el = div()
            .id(id)
            .w(px(30.0))
            .h(px(30.0))
            .rounded(px(9.))
            .border_color(p.border_subtle)
            .bg(p.surface)
            .flex()
            .items_center()
            .justify_center()
            .text_color(fg)
            .child(icon_tinted(kind, 15.0, fg, p));
        if enabled {
            el = el
                .cursor_pointer()
                .hover(|s| s.bg(p.hover).text_color(p.accent))
                .on_click(on_click);
        }
        el
    }

    fn toolbar_icon_btn(
        &self,
        id: &'static str,
        kind: Icon,
        label: &'static str,
        active: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        let mode = matches!(id, "details" | "compact" | "grid" | "gallery");
        let fg = if active && mode {
            p.accent_fg
        } else if active {
            p.accent
        } else {
            p.text_muted
        };
        let mut btn = div()
            .id(id)
            .h(px(if mode { 28. } else { 30. }))
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(8.0))
            .rounded(px(9.))
            .border_color(if active {
                p.border_active
            } else {
                p.border_subtle
            })
            .bg(if active && mode {
                p.accent
            } else if active {
                p.selected
            } else {
                gpui::rgba(0)
            })
            .text_color(fg)
            .text_size(px(11.5))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.0))
            .cursor_pointer()
            .hover(move |s| {
                if active {
                    s
                } else {
                    s.bg(p.hover).text_color(p.text)
                }
            })
            .on_click(on_click)
            .child(icon_tinted(kind, if mode { 16.0 } else { 14.0 }, fg, p));
        if !label.is_empty() {
            btn = btn.child(label);
        }
        btn
    }

    fn toolbar_toggle_btn(
        &self,
        id: &'static str,
        label: &'static str,
        active: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        let mode = matches!(id, "details" | "compact" | "grid" | "gallery");
        div()
            .id(id)
            .h(px(if mode { 28. } else { 30. }))
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(8.0))
            .rounded(px(9.))
            .border_color(if active {
                p.border_active
            } else {
                p.border_subtle
            })
            .bg(if active && mode {
                p.accent
            } else if active {
                p.selected
            } else {
                gpui::rgba(0)
            })
            .text_color(if active && mode {
                p.accent_fg
            } else if active {
                p.accent
            } else {
                p.text_muted
            })
            .when(id == "btn-theme", |el| {
                el.gap(px(7.))
                    .child(div().size(px(11.)).rounded_full().bg(p.accent))
            })
            .text_size(px(
                if matches!(id, "details" | "compact" | "grid" | "gallery") {
                    16.
                } else {
                    11.5
                },
            ))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(move |s| {
                if active {
                    s
                } else {
                    s.bg(p.hover).text_color(p.text)
                }
            })
            .on_click(on_click)
            .child(label)
    }

    pub fn render_workspace_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let width = f32::from(window.viewport_size().width);
        let split = self.config.split_view;
        let sidebar_w = self.config.sidebar_width.round();
        let preview_w = self.config.preview_width.round();
        let sidebar = !self.config.zen && width > sidebar_w + if split { 480. } else { 240. };
        let edge = if self.config.fade { 16. } else { 3. };
        let split_w = if self.config.fade { 14. } else { 6. };
        let fade = |a, b| {
            gpui::linear_gradient(
                90.,
                gpui::linear_color_stop(a, 0.),
                gpui::linear_color_stop(b, 1.),
            )
        };
        let available = width - if sidebar { sidebar_w + edge } else { 0. };
        let preview = !self.config.zen
            && self.active().current_dir().is_some()
            && self.config.show_preview
            && available - preview_w > if split { 640. } else { 300. };
        let span = (available
            - if preview { preview_w + edge } else { 0. }
            - if split { split_w } else { 0. }
            - 2.)
            .max(1.);
        let origin = width - available + 1.;
        let min_fraction = (200. / span).min(0.5);
        let pane_width = if split {
            (span * self.split_ratio.clamp(min_fraction, 1. - min_fraction)).round()
        } else {
            span
        };
        let mut body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .overflow_hidden();
        let vpad = if self.config.fade && !self.config.zen {
            PANEL_FADE
        } else {
            8.
        };
        let handle_hover = gpui::Rgba {
            a: 0.55,
            ..p.border_active
        };
        if sidebar {
            let resizing = self.resizing_sidebar;
            let grab_w = if self.config.fade { 6. } else { edge };
            body = body.child(self.render_sidebar(cx)).child(
                div()
                    .w(px(edge))
                    .flex_shrink_0()
                    .h_full()
                    .bg(p.surface)
                    .when(self.config.fade, |s| s.bg(fade(p.surface, p.bg)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("sidebar-resizer")
                            .group("sidebar-resizer")
                            .w(px(grab_w))
                            .h_full()
                            .py(px(vpad))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_col_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui::MouseDownEvent, _w, cx| {
                                    if ev.click_count >= 2 {
                                        this.config.sidebar_width = 204.0;
                                        this.save_config();
                                    } else {
                                        this.resizing_sidebar = true;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .w(px(2.))
                                    .h_full()
                                    .rounded_full()
                                    .when(resizing, |s| s.bg(p.border_active))
                                    .group_hover("sidebar-resizer", move |s| {
                                        s.bg(if resizing {
                                            p.border_active
                                        } else {
                                            handle_hover
                                        })
                                    }),
                            ),
                    ),
            );
        }
        body = body.child(self.render_pane(0, pane_width, cx));

        if self.config.split_view {
            let resizing = self.resizing_split.is_some();
            let grab_w = 6.0_f32.min(split_w);
            body = body
                .child(
                    div()
                        .relative()
                        .w(px(split_w))
                        .flex_shrink_0()
                        .h_full()
                        .bg(p.surface)
                        .when(self.config.fade, |e| {
                            e.flex()
                                .child(div().flex_1().h_full().bg(fade(p.bg, p.surface)))
                                .child(div().flex_1().h_full().bg(fade(p.surface, p.bg)))
                        })
                        .child(
                            div()
                                .id("split-resizer")
                                .group("split-resizer")
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(((split_w - grab_w) * 0.5).max(0.)))
                                .w(px(grab_w))
                                .py(px(vpad))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_col_resize()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                        if ev.click_count >= 2 {
                                            this.split_ratio = 0.5;
                                            this.resizing_split = None;
                                        } else {
                                            this.resizing_split = Some((origin, span));
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .w(px(2.))
                                        .h_full()
                                        .rounded_full()
                                        .when(resizing, |s| s.bg(p.border_active))
                                        .group_hover("split-resizer", move |s| {
                                            s.bg(if resizing {
                                                p.border_active
                                            } else {
                                                handle_hover
                                            })
                                        }),
                                ),
                        ),
                )
                .child(self.render_pane(1, span - pane_width, cx));
        }

        if preview {
            body = body
                .child(
                    div()
                        .w(px(edge))
                        .flex_shrink_0()
                        .h_full()
                        .bg(p.surface)
                        .when(self.config.fade, |s| s.bg(fade(p.bg, p.surface))),
                )
                .child(self.render_preview_pane(cx));
        }

        // Fade the panel and its separators together. Keep the overlay inside
        // the empty vertical padding so it never tints filenames or icons.
        if self.config.fade && !self.config.zen {
            let clear = gpui::Rgba { a: 0., ..p.surface };
            let cap = |top: bool| {
                div()
                    .absolute()
                    .left(px(if sidebar { sidebar_w } else { 0. }))
                    .right(px(if preview { preview_w } else { 0. }))
                    .h(px(PANEL_FADE))
                    .when(top, |d| d.top_0())
                    .when(!top, |d| d.bottom_0())
                    .bg(gpui::linear_gradient(
                        if top { 180. } else { 0. },
                        gpui::linear_color_stop(p.surface, 0.),
                        gpui::linear_color_stop(clear, 1.),
                    ))
            };
            body = body.child(cap(true)).child(cap(false));
        }
        body
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let ap = self.active_pane;
        let active_loc = self.pane(ap).location.clone();
        let home_pb = PathBuf::from(&self.home_dir);

        let mut list = div()
            .id("sidebar-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .flex()
            .flex_col()
            .pb(px(12.0));

        let tree = self.config.tree;
        list = list.child(
            div().mx(px(8.)).flex().items_center().gap(px(5.)).children(
                ["Arquivos", "Árvore", "+"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, label)| {
                        div()
                            .id(("side-mode", i))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .px(px(7.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(if i == tree as usize {
                                p.selected
                            } else {
                                p.surface
                            })
                            .child(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if i == 2 {
                                    this.ask(
                                        crate::state::PromptKind::Group(None),
                                        "Nova subdivisão",
                                        "Nome do grupo",
                                        String::new(),
                                        cx,
                                    );
                                    return;
                                }
                                this.config.tree = i == 1;
                                if i == 1 && this.branches.is_empty() {
                                    this.expand_branch("/".into(), cx);
                                }
                                this.save_config();
                                cx.notify();
                            }))
                    }),
            ),
        );
        if tree {
            list = self.tree_rows(list, cx);
        } else {
            for (index, id) in self.config.sections.iter().enumerate() {
                list = list.child(self.section_title(index, id, cx));
                if self.config.collapsed.contains(id) {
                    continue;
                }
                match id.as_str() {
                    "Locais" => {
                        list = list.child(self.sidebar_dir_item(
                            "sb-home",
                            "󰋜",
                            "Início".into(),
                            home_pb.clone(),
                            &active_loc,
                            cx,
                        ));
                    }
                    "Histórico" => {
                        list = list.child(self.sidebar_special_item(
                            "sb-recent",
                            Icon::Recent,
                            "Recentes".into(),
                            None,
                            PaneLocation::Recent,
                            active_loc == PaneLocation::Recent,
                            cx,
                        ));
                        list = list.child(self.sidebar_special_item(
                            "sb-trash",
                            if self.trash_count > 0 {
                                Icon::TrashFull
                            } else {
                                Icon::Trash
                            },
                            "Lixeira".into(),
                            if self.trash_count > 0 {
                                Some(self.trash_count.to_string())
                            } else {
                                None
                            },
                            PaneLocation::Trash,
                            active_loc == PaneLocation::Trash,
                            cx,
                        ));
                    }
                    _ if id == "Favoritos" || id.starts_with("user:") => {
                        for (idx, fav) in
                            self.config.favorites.iter().enumerate().filter(|(_, f)| {
                                if id == "Favoritos" {
                                    f.group.is_empty()
                                } else {
                                    f.group == *id
                                }
                            })
                        {
                            let path = fav.path.clone();
                            let old = fav.name.clone();
                            let payload =
                                crate::harmonia::FavoriteDrag(path.clone(), old.clone(), p);
                            list = list.child(
                                div()
                                    .id(("fav-wrap", idx))
                                    .flex_shrink_0()
                                    .on_drag(payload, move |drag, _, _, cx| {
                                        cx.new(|_| drag.clone())
                                    })
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(
                                            move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                                cx.stop_propagation();
                                                this.favorite_ctx_menu =
                                                    Some(crate::state::FavoriteCtxMenu {
                                                        path: path.clone(),
                                                        position: ev.position,
                                                    });
                                                cx.notify();
                                            }
                                        ),
                                    )
                                    .child(self.sidebar_dir_item(
                                        ("sb-fav", idx),
                                        &fav.icon,
                                        fav.name.clone(),
                                        fav.path.clone(),
                                        &active_loc,
                                        cx,
                                    )),
                            );
                        }
                    }
                    "Dispositivos" => {
                        // 2. DISPOSITIVOS
                        list = list.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .pr(px(8.0))
                                .child(div())
                                .child(
                                    div()
                                        .id("sb-devices-all")
                                        .text_size(px(10.0))
                                        .text_color(if active_loc == PaneLocation::Devices {
                                            p.accent
                                        } else {
                                            p.text_dim
                                        })
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(p.accent))
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.navigate_to(ap, PaneLocation::Devices, cx);
                                        }))
                                        .child("Ver todos"),
                                ),
                        );

                        let devices = self.storage.devices.clone();
                        for (idx, dev) in devices.into_iter().enumerate() {
                            let is_active = dev
                                .mount_point
                                .as_ref()
                                .is_some_and(|mp| active_loc == PaneLocation::Dir(mp.clone()));
                            let frac = dev.used_fraction();
                            let mp_clone = dev.mount_point.clone();
                            let dev_path_mount = dev.device_path.clone();
                            let dev_path_eject = dev.device_path.clone();
                            let removable = dev.removable;
                            let is_mounted = mp_clone.is_some();

                            let mut row = div()
                                .id(("sb-dev", idx))
                                .mx(px(6.0))
                                .my(px(2.0))
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(9.))
                                .border_color(if is_active {
                                    p.border_active
                                } else {
                                    p.border_subtle
                                })
                                .bg(if is_active { p.selected } else { p.surface })
                                .cursor_pointer()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .hover(|s| s.bg(p.hover))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    if let Some(ref mp) = mp_clone {
                                        this.navigate_to(ap, PaneLocation::Dir(mp.clone()), cx);
                                    } else {
                                        let dp = dev_path_mount.clone();
                                        this.set_toast(format!("Montando {dp}…"), false, cx);
                                        cx.spawn(async move |this, cx| {
                                            let res = cx
                                                .background_executor()
                                                .spawn(async move { mount_block_device(&dp) })
                                                .await;
                                            let _ = this.update(cx, |app, cx| match res {
                                                Ok(mp) => {
                                                    app.refresh_storage(cx);
                                                    app.navigate_to(ap, PaneLocation::Dir(mp), cx);
                                                }
                                                Err(e) => app.set_toast(e, true, cx),
                                            });
                                        })
                                        .detach();
                                    }
                                }));

                            if let Some(ref drop_mp) = dev.mount_point {
                                let dmp = drop_mp.clone();
                                row = row
                                    .drag_over::<DraggedFiles>(move |s, _, _, _| {
                                        s.bg(p.selected).border_color(p.accent)
                                    })
                                    .on_drop(cx.listener(
                                        move |this, drag: &DraggedFiles, window, cx| {
                                            let m = window.modifiers();
                                            this.perform_drop(
                                                drag,
                                                dmp.clone(),
                                                m.shift,
                                                m.control,
                                                cx,
                                            );
                                        },
                                    ));
                            }

                            let mut header = div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .min_w_0()
                                        .flex_1()
                                        .child(icon(
                                            Icon::from_device(
                                                dev.is_network,
                                                dev.removable,
                                                &dev.device_path,
                                            ),
                                            15.0,
                                            p,
                                        ))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text)
                                                .child(dev.name.clone()),
                                        ),
                                );

                            if dev.can_detach {
                                header = header.child(
                                    div()
                                        .id(("sb-eject", idx))
                                        .px(px(4.0))
                                        .text_size(px(12.0))
                                        .text_color(p.text_dim)
                                        .hover(|s| s.text_color(p.warn))
                                        .on_click(cx.listener(move |_this, _, _w, cx| {
                                            cx.stop_propagation();
                                            let dp = dev_path_eject.clone();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        if removable {
                                                            eject_block_device(&dp)
                                                        } else {
                                                            unmount_block_device(&dp)
                                                        }
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |app, cx| {
                                                    match res {
                                                        Ok(()) => app.set_toast(
                                                            "Dispositivo desmontado",
                                                            false,
                                                            cx,
                                                        ),
                                                        Err(e) => app.set_toast(e, true, cx),
                                                    }
                                                    app.refresh_storage(cx);
                                                });
                                            })
                                            .detach();
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon_tinted(Icon::Eject, 13.0, p.text_dim, p)),
                                );
                            }

                            row = row.child(header);
                            if is_mounted && dev.total_bytes > 0 {
                                row = row.child(usage_bar(frac, 3.0, true, p)).child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .text_size(px(10.5))
                                        .text_color(p.text_dim)
                                        .child(format!("{} livres", format_size(dev.avail_bytes)))
                                        .child(format_size(dev.total_bytes)),
                                );
                            } else {
                                let sz = if dev.total_bytes > 0 {
                                    format!(" · {}", format_size(dev.total_bytes))
                                } else {
                                    String::new()
                                };
                                row = row.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(p.text_dim)
                                        .child(format!("{} · desmontado{sz}", dev.fs_type)),
                                );
                            }
                            list = list.child(row);
                        }
                    }
                    "Rede" => {
                        list =
                            list.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .pr(px(8.0))
                                    .child(div())
                                    .child(
                                        div()
                                            .id("sb-add-ssh")
                                            .px(px(4.0))
                                            .text_size(px(12.0))
                                            .text_color(p.text_dim)
                                            .cursor_pointer()
                                            .hover(|s| s.text_color(p.accent))
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.ssh_prompt(None, cx)
                                            }))
                                            .child("+ SSH"),
                                    ),
                            );

                        let bookmarks = self.config.ssh_bookmarks.clone();
                        for (idx, bm) in bookmarks.into_iter().enumerate() {
                            let bm_mount = bm.clone();
                            let bm_term = bm.clone();
                            list = list.child(
                                div()
                                    .id(("sb-ssh", idx))
                                    .mx(px(6.0))
                                    .my(px(1.5))
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(9.))
                                    .border_color(p.border_subtle)
                                    .bg(p.surface)
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .hover(|s| s.bg(p.hover).border_color(p.accent))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.open_ssh_bookmark(bm_mount.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .min_w_0()
                                            .flex_1()
                                            .child(icon(Icon::Network, 15.0, p))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text)
                                                    .child(bm.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(("edit-ssh", idx))
                                            .px(px(3.))
                                            .hover(|s| s.text_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.ssh_prompt(Some(idx), cx)
                                            }))
                                            .child(icon_tinted(Icon::Edit, 12.0, p.text_muted, p)),
                                    )
                                    .child(
                                        div()
                                            .id(("remove-ssh", idx))
                                            .px(px(3.))
                                            .hover(|s| s.text_color(p.danger))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                match this.change_ssh(Some(idx), None) {
                                                    Ok(msg) => this.set_toast(msg, false, cx),
                                                    Err(e) => this.set_toast(e, true, cx),
                                                }
                                            }))
                                            .child(icon_tinted(Icon::Close, 11.0, p.text_dim, p)),
                                    )
                                    .child(
                                        div()
                                            .id(("sb-ssh-term", idx))
                                            .px(px(4.0))
                                            .text_size(px(12.0))
                                            .text_color(p.text_dim)
                                            .hover(|s| s.text_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                cx.stop_propagation();
                                                if let Err(e) = open_ssh_in_terminal(
                                                    &bm_term.user,
                                                    &bm_term.host,
                                                    bm_term.port,
                                                ) {
                                                    this.set_toast(e, true, cx);
                                                }
                                            }))
                                            .child(icon_tinted(
                                                Icon::Terminal,
                                                13.0,
                                                p.text_dim,
                                                p,
                                            )),
                                    ),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        div()
            .w(px(self.config.sidebar_width.round()))
            .flex_shrink_0()
            .h_full()
            .bg(p.surface)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(list)
    }

    fn sidebar_dir_item(
        &self,
        id: impl Into<gpui::ElementId>,
        icon: &str,
        label: String,
        path: PathBuf,
        active_loc: &PaneLocation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let ap = self.active_pane;
        let is_active = *active_loc == PaneLocation::Dir(path.clone());
        let nav_path = path.clone();
        let drop_path = path.clone();
        let ext_drop_path = path.clone();
        let kind = Icon::from_favorite(icon, &path);

        div()
            .id(id)
            .h(px(35.0))
            .flex_shrink_0()
            .mx(px(8.))
            .px(px(10.0))
            .rounded(px(9.))
            .border_color(if is_active {
                p.border_active
            } else {
                gpui::rgba(0)
            })
            .bg(if is_active { p.selected } else { gpui::rgba(0) })
            .text_color(if is_active { p.accent } else { p.text_muted })
            .font_weight(if is_active {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            })
            .text_size(px(12.5))
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .hover(|s| s.bg(p.hover).text_color(p.text))
            .drag_over::<DraggedFiles>(move |s, _, _, _| s.bg(p.selected).border_color(p.accent))
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(p.selected).border_color(p.accent))
            .on_drop(cx.listener(move |this, drag: &DraggedFiles, window, cx| {
                let m = window.modifiers();
                this.perform_drop(drag, drop_path.clone(), m.shift, m.control, cx);
            }))
            .on_drop(cx.listener(move |this, ext: &ExternalPaths, window, cx| {
                let m = window.modifiers();
                let drag = DraggedFiles {
                    paths: ext.paths().to_vec(),
                    label: "Externo".into(),
                };
                this.perform_drop(&drag, ext_drop_path.clone(), m.shift, m.control, cx);
            }))
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.navigate_to(ap, PaneLocation::Dir(nav_path.clone()), cx);
            }))
            .child(
                div()
                    .w(px(16.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(kiba_ui::icon(kind, 16.0, p)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn sidebar_special_item(
        &self,
        id: &'static str,
        kind: Icon,
        label: String,
        badge: Option<String>,
        loc: PaneLocation,
        is_active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let ap = self.active_pane;
        let mut el = div()
            .id(id)
            .h(px(35.0))
            .flex_shrink_0()
            .mx(px(8.))
            .px(px(10.0))
            .rounded(px(9.))
            .border_color(if is_active {
                p.border_active
            } else {
                gpui::rgba(0)
            })
            .bg(if is_active { p.selected } else { gpui::rgba(0) })
            .text_color(if is_active { p.accent } else { p.text_muted })
            .font_weight(if is_active {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            })
            .text_size(px(12.5))
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .hover(|s| s.bg(p.hover).text_color(p.text))
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.navigate_to(ap, loc.clone(), cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(16.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_tinted(
                                kind,
                                15.0,
                                if is_active { p.accent } else { p.text_dim },
                                p,
                            )),
                    )
                    .child(label),
            );
        if let Some(b) = badge {
            el = el.child(
                div()
                    .px(px(5.0))
                    .rounded(px(9.))
                    .border_color(p.border_subtle)
                    .bg(p.bg)
                    .text_size(px(10.5))
                    .text_color(p.accent)
                    .child(b),
            );
        }
        el
    }

    /// Menu de clique direito de um favorito da barra lateral: editar nome,
    /// escolher ícone ou remover.
    pub fn render_favorite_ctx_menu(
        &mut self,
        menu: crate::state::FavoriteCtxMenu,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let path = menu.path.clone();
        let old = self
            .config
            .favorites
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.name.clone())
            .unwrap_or_default();

        let left_px: f32 = menu.position.x.into();
        let top_px: f32 = menu.position.y.into();
        let clamped_x = left_px.min(f32::from(window.viewport_size().width) - 210.).max(8.0);
        let clamped_y = top_px.min(f32::from(window.viewport_size().height) - 200.).max(36.0);

        let path_close = path.clone();
        let path_remove = path.clone();
        let path_icon = path.clone();
        let path_name = path.clone();

        let mut box_el = div()
            .id("favorite-ctx-menu")
            .absolute()
            .left(px(clamped_x))
            .top(px(clamped_y))
            .w(px(200.0))
            .bg(p.surface_alt)
            .border_1()
            .border_color(p.border_subtle)
            .shadow_lg()
            .rounded(px(10.))
            .py(px(3.0))
            .text_size(px(11.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        box_el = box_el.child(self.fav_ctx_item(
            "fav-ctx-edit",
            Icon::Edit,
            "Editar nome",
            cx.listener(move |this, _, _, cx| {
                this.favorite_ctx_menu = None;
                this.ask(
                    crate::state::PromptKind::Favorite(path_name.clone()),
                    "Editar favorito",
                    "Esvazie o nome para desfavoritar",
                    old.clone(),
                    cx,
                );
            }),
        ));

        box_el = box_el.child(self.fav_ctx_item(
            "fav-ctx-icon",
            Icon::FileImage,
            "Ícone do favorito",
            cx.listener(move |this, _, _, cx| {
                this.favorite_ctx_menu = None;
                this.modal =
                    Some(crate::state::ModalState::FavoriteIconPicker { path: path_icon.clone() });
                cx.notify();
            }),
        ));

        let pinned = self.config.favorites.iter().any(|f| f.path == path_remove);
        box_el = box_el.child(self.fav_ctx_item(
            "fav-ctx-remove",
            Icon::StarOutline,
            if pinned { "Remover dos favoritos" } else { "Remover" },
            cx.listener(move |this, _, _, cx| {
                this.favorite_ctx_menu = None;
                this.config.favorites.retain(|f| f.path != path_close);
                this.save_config();
                cx.notify();
            }),
        ));

        div()
            .id("favorite-ctx-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.favorite_ctx_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.favorite_ctx_menu = None;
                    cx.notify();
                }),
            )
            .child(box_el)
    }

    fn fav_ctx_item(
        &self,
        id: &'static str,
        kind: Icon,
        label: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let p = self.palette;
        div()
            .id(id)
            .h(px(28.0))
            .flex_shrink_0()
            .px(px(10.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .text_color(p.text)
            .hover(|s| s.bg(p.selected).text_color(p.accent))
            .on_click(on_click)
            .child(
                div()
                    .w(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_tinted(kind, 13.0, p.accent_soft, p)),
            )
            .child(label)
    }
}
