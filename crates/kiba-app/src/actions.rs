//! Command dispatch & unified keyboard ergonomics:
//! standard GUI shortcuts (Dolphin/Thunar/Tana) + Yazi/Vim navigation (`j/k/h/l/g/G/y/x/p/d/a/r/~/Space/.`).

use crate::state::{
    BatchField, BatchRenameModal, ClipOp, ConfirmDeleteModal, FileClipboard, InputFocus, KibaApp,
    ModalState, PaneState, PromptKind, PromptModal,
};
use gpui::{Context, KeyDownEvent, Window};
use kiba_core::{
    BatchRenameForm, PaneLocation, SortColumn, UndoOp, build_preview, create_empty_file,
    create_folder_immediate, delete_from_trash, delete_permanently, duplicate_paths, empty_trash,
    execute_batch_rename, execute_undo_op, inspect_file_properties, is_executable_file,
    move_to_trash_tracked, now_unix_secs, preview_batch_rename, record_recent_xbel, rename_item,
    restore_from_trash, same_filesystem, set_executable_bit, trash_count,
};
use kiba_system::{
    SidebarFavorite, SshBookmark, copy_text_to_clipboard, copy_uris_to_clipboard,
    icon_for_favorite_path, mount_ssh_bookmark, open_terminal_in, open_with_default_app,
    read_uris_from_clipboard,
};
use kiba_theme::Palette;
use kiba_ui::DraggedFiles;
use std::path::PathBuf;

impl KibaApp {
    pub fn navigate_to(&mut self, pane_idx: usize, loc: PaneLocation, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let view = if let PaneLocation::Dir(d) = &loc {
            self.config.directory_views.get(d).copied()
        } else {
            None
        };
        let pane = self.pane_mut(pane_idx);
        if pane.location != loc {
            if let Some(v) = view {
                pane.view = v;
            }
            let prev = pane.location.clone();
            pane.history_back.push(prev);
            if pane.history_back.len() > 64 {
                pane.history_back.remove(0);
            }
            pane.history_fwd.clear();
            pane.location = loc.clone();
            pane.rows = Default::default();
            pane.expanded_dirs.clear();
            pane.clear_selection();
            pane.cursor_idx = 0;
            pane.filter.clear();
            pane.filter_visible = false;
            pane.filter_recursive = false;
        }
        if pane_idx == self.active_pane {
            if let PaneLocation::Dir(ref p) = loc {
                self.address_input = p.to_string_lossy().into_owned();
            }
        }
        self.refresh_pane(pane_idx, cx);
    }

    pub fn go_back(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let pane = self.pane_mut(pane_idx);
        if let Some(prev) = pane.history_back.pop() {
            let cur = pane.location.clone();
            pane.history_fwd.push(cur);
            pane.location = prev;
            pane.rows = Default::default();
            pane.expanded_dirs.clear();
            pane.clear_selection();
            pane.cursor_idx = 0;
            pane.filter.clear();
            pane.filter_visible = false;
            pane.filter_recursive = false;
            if let Some(view) = self
                .pane(pane_idx)
                .current_dir()
                .and_then(|d| self.config.directory_views.get(d))
                .copied()
            {
                self.pane_mut(pane_idx).view = view;
            }
            if pane_idx == self.active_pane
                && let Some(d) = self.pane(pane_idx).current_dir()
            {
                self.address_input = d.to_string_lossy().into_owned();
            }
            self.refresh_pane(pane_idx, cx);
        }
    }

    pub fn go_forward(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let pane = self.pane_mut(pane_idx);
        if let Some(next) = pane.history_fwd.pop() {
            let cur = pane.location.clone();
            pane.history_back.push(cur);
            pane.location = next;
            pane.rows = Default::default();
            pane.expanded_dirs.clear();
            pane.clear_selection();
            pane.cursor_idx = 0;
            pane.filter.clear();
            pane.filter_visible = false;
            pane.filter_recursive = false;
            if let Some(view) = self
                .pane(pane_idx)
                .current_dir()
                .and_then(|d| self.config.directory_views.get(d))
                .copied()
            {
                self.pane_mut(pane_idx).view = view;
            }
            if pane_idx == self.active_pane
                && let Some(d) = self.pane(pane_idx).current_dir()
            {
                self.address_input = d.to_string_lossy().into_owned();
            }
            self.refresh_pane(pane_idx, cx);
        }
    }

    pub fn go_up(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        if let Some(cur) = self.pane(pane_idx).current_dir().cloned() {
            if let Some(parent) = cur.parent() {
                self.navigate_to(pane_idx, PaneLocation::Dir(parent.to_path_buf()), cx);
            }
        }
    }

    pub fn set_view(&mut self, view: kiba_core::ViewMode, cx: &mut Context<Self>) {
        self.config.views[self.active_pane] = view;
        if let Some(d) = self
            .active()
            .current_dir()
            .cloned()
            .filter(|d| d.to_str().is_some())
        {
            self.config.directory_views.insert(d, view);
        }
        self.save_config();
        self.active_mut().view = view;
        self.active_mut().scroll = gpui::UniformListScrollHandle::new();
        self.scroll_cursor_into_view(self.active_pane);
        cx.notify();
    }
    pub fn toggle_split(&mut self, cx: &mut Context<Self>) {
        self.config.split_view = !self.config.split_view;
        if self.config.split_view {
            let cur = self.active().location.clone();
            if self.pane_gen[1] == 0 {
                self.pane_mut(1).location = cur;
            }
            self.refresh_pane(1, cx);
        } else {
            self.watches[1] = None;
            self.search_cancel[1].store(true, std::sync::atomic::Ordering::Release);
            self.pane_gen[1] = self.pane_gen[1].wrapping_add(1);
            self.active_pane = 0;
            self.address_input = self
                .active()
                .current_dir()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            self.schedule_preview_for_cursor(cx);
        }
        self.save_config();
        cx.notify();
    }

    pub fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        self.config.show_preview = !self.config.show_preview;
        if self.config.show_preview {
            self.schedule_preview_for_cursor(cx);
        } else {
            self.preview = None;
        }
        self.save_config();
        cx.notify();
    }

    pub fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.config.show_hidden = !self.config.show_hidden;
        self.branches.clear();
        if self.config.tree {
            self.expand_branch(PathBuf::from("/"), cx);
        }
        self.save_config();
        self.refresh_pane(0, cx);
        if self.config.split_view {
            self.refresh_pane(1, cx);
        }
    }

    pub fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.config.theme = self.config.theme.next();
        self.config.custom = None;
        self.palette = Palette::for_variant(self.config.theme);
        self.palette.icon_style = self.config.icon_style;
        self.save_config();
        self.set_toast(format!("Tema: {}", self.config.theme.label()), false, cx);
    }

    pub fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let p = self.active_pane;
        let dir = self
            .pane(p)
            .current_dir()
            .cloned()
            .unwrap_or_else(|| PathBuf::from(&self.home_dir));
        let group = &mut self.groups[p];
        let mut tab = PaneState::new(dir.clone());
        tab.view = group.current().view;
        group.tabs.push(tab);
        group.active_tab = group.tabs.len() - 1;
        self.address_input = dir.to_string_lossy().into_owned();
        self.refresh_pane(p, cx);
    }

    pub fn close_tab(&mut self, pane_idx: usize, tab_idx: usize, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let group = &mut self.groups[pane_idx];
        if group.tabs.len() <= 1 || tab_idx >= group.tabs.len() {
            return;
        }
        group.tabs.remove(tab_idx);
        if tab_idx < group.active_tab {
            group.active_tab -= 1;
        } else if group.active_tab >= group.tabs.len() {
            group.active_tab = group.tabs.len() - 1;
        }
        if pane_idx == self.active_pane
            && let Some(d) = self.pane(pane_idx).current_dir()
        {
            self.address_input = d.to_string_lossy().into_owned();
        }
        self.refresh_pane(pane_idx, cx);
    }

    pub fn select_tab(&mut self, pane_idx: usize, tab_idx: usize, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.input_focus = InputFocus::None;
        let group = &mut self.groups[pane_idx];
        if tab_idx < group.tabs.len() {
            group.active_tab = tab_idx;
            self.active_pane = pane_idx;
            if let Some(d) = self.pane(pane_idx).current_dir() {
                self.address_input = d.to_string_lossy().into_owned();
            }
            self.refresh_pane(pane_idx, cx);
        }
    }

    pub fn toggle_expand_dir(&mut self, pane_idx: usize, path: PathBuf, cx: &mut Context<Self>) {
        let pane = self.pane_mut(pane_idx);
        if !pane.expanded_dirs.remove(&path) {
            pane.expanded_dirs.insert(path);
        }
        self.refresh_pane(pane_idx, cx);
    }

    pub fn set_sort(&mut self, pane_idx: usize, col: SortColumn, cx: &mut Context<Self>) {
        let pane = self.pane_mut(pane_idx);
        if pane.sort_col == col {
            pane.sort_desc = !pane.sort_desc;
        } else {
            pane.sort_col = col;
            pane.sort_desc = false;
        }
        self.refresh_pane(pane_idx, cx);
    }

    pub fn activate_path(
        &mut self,
        pane_idx: usize,
        path: PathBuf,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) {
        if is_dir {
            self.navigate_to(pane_idx, PaneLocation::Dir(path), cx);
        } else {
            self.extra_recent.push((path.clone(), now_unix_secs()));
            let p_bg = path.clone();
            cx.background_executor()
                .spawn(async move {
                    record_recent_xbel(&p_bg);
                })
                .detach();
            if let Err(e) = open_with_default_app(&path) {
                self.set_toast(e, true, cx);
            }
        }
    }

    pub fn copy_selected(&mut self, op: ClipOp, cx: &mut Context<Self>) {
        let paths = self.active().selected_paths_ordered();
        if paths.is_empty() {
            return;
        }
        let n = paths.len();
        copy_uris_to_clipboard(&paths);
        self.clipboard = Some(FileClipboard { op, paths });
        let verb = if op == ClipOp::Cut {
            "Recortado(s)"
        } else {
            "Copiado(s)"
        };
        self.set_toast(format!("{n} item(ns) {verb}"), false, cx);
    }

    pub fn paste_into_active(&mut self, cx: &mut Context<Self>) {
        let Some(dest_dir) = self.active().current_dir().cloned() else {
            return;
        };
        if let Some(clip) = self.clipboard.clone() {
            let is_move = clip.op == ClipOp::Cut;
            if is_move {
                self.clipboard = None;
            }
            self.start_copy_or_move(clip.paths, dest_dir, is_move, cx);
            return;
        }
        // Fallback: paste files copied from another file manager via Wayland/X11 clipboard!
        cx.spawn(async move |this, cx| {
            let uris = cx
                .background_executor()
                .spawn(async move { read_uris_from_clipboard() })
                .await;
            if !uris.is_empty() {
                let _ = this.update(cx, |app, cx| {
                    app.start_copy_or_move(uris, dest_dir, false, cx);
                });
            }
        })
        .detach();
    }

    pub fn perform_drop(
        &mut self,
        drag: &DraggedFiles,
        dest_dir: PathBuf,
        shift: bool,
        ctrl: bool,
        cx: &mut Context<Self>,
    ) {
        if drag.paths.is_empty() || !dest_dir.is_dir() {
            return;
        }
        let is_move = if shift {
            true
        } else if ctrl {
            false
        } else {
            // Dolphin/Thunar convention: same filesystem moves, cross-device copies
            drag.paths
                .first()
                .is_some_and(|p| same_filesystem(p, &dest_dir))
        };
        self.start_copy_or_move(drag.paths.clone(), dest_dir, is_move, cx);
    }

    pub fn trash_selected(&mut self, cx: &mut Context<Self>) {
        let paths = self.active().selected_paths_ordered();
        if paths.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { move_to_trash_tracked(&paths) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(names) => {
                        let n = names.len();
                        app.undo_stack.push(UndoOp::Trash(names));
                        app.trash_count = trash_count();
                        app.set_toast(
                            format!("{n} item(ns) enviado(s) à Lixeira (Ctrl+Z desfaz)"),
                            false,
                            cx,
                        );
                    }
                    Err(pe) => {
                        if !pe.completed.is_empty() {
                            app.undo_stack.push(UndoOp::Trash(pe.completed));
                        }
                        app.set_toast(pe.message, true, cx);
                    }
                }
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn request_permanent_delete(&mut self, cx: &mut Context<Self>) {
        let paths = self.active().selected_paths_ordered();
        if paths.is_empty() {
            return;
        }
        self.modal = Some(ModalState::ConfirmDelete(ConfirmDeleteModal { paths }));
        cx.notify();
    }

    pub fn confirm_permanent_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ModalState::ConfirmDelete(cfg)) = self.modal.take() else {
            return;
        };
        self.restore_focus(window, cx);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { delete_permanently(&cfg.paths) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(n) => app.set_toast(
                        format!("{n} item(ns) excluído(s) permanentemente"),
                        false,
                        cx,
                    ),
                    Err(e) => app.set_toast(e, true, cx),
                }
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn perform_undo(&mut self, cx: &mut Context<Self>) {
        let Some(op) = self.undo_stack.pop() else {
            self.set_toast("Nada para desfazer", false, cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            let out = cx
                .background_executor()
                .spawn(async move { execute_undo_op(op) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.trash_count = trash_count();
                if let Some(rem) = out.remaining {
                    app.undo_stack.push(rem);
                }
                app.set_toast(out.message, !out.ok, cx);
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn open_rename_or_bulk(&mut self, cx: &mut Context<Self>) {
        let paths = self.active().selected_paths_ordered();
        if paths.is_empty() {
            return;
        }
        if paths.len() > 1 {
            self.open_bulk_rename(paths, cx);
            return;
        }
        let src = paths[0].clone();
        let name = src
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.modal = Some(ModalState::Prompt(PromptModal {
            kind: PromptKind::Rename { src },
            title: "Renomear".into(),
            subtitle: "Enter para confirmar · Esc para cancelar".into(),
            value: name,
            error: None,
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::Prompt;
        cx.notify();
    }

    pub fn open_bulk_rename(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let form = BatchRenameForm::new(paths);
        let preview = preview_batch_rename(&form).unwrap_or_default();
        self.modal = Some(ModalState::BatchRename(BatchRenameModal {
            form,
            preview,
            error: None,
            scroll: gpui::ScrollHandle::new(),
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::BatchField(BatchField::Find);
        cx.notify();
    }

    pub fn recompute_bulk_preview(&mut self) {
        if let Some(ModalState::BatchRename(ref mut br)) = self.modal {
            match preview_batch_rename(&br.form) {
                Ok(rows) => {
                    br.preview = rows;
                    br.error = None;
                }
                Err(e) => {
                    br.error = Some(e);
                }
            }
        }
    }

    pub fn apply_bulk_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ModalState::BatchRename(br)) = self.modal.clone() else {
            return;
        };
        match execute_batch_rename(&br.preview) {
            Ok(pairs) => {
                let n = pairs.len();
                if n > 0 {
                    self.undo_stack.push(UndoOp::BatchRename(pairs));
                }
                self.modal = None;
                self.input_focus = InputFocus::None;
                self.restore_focus(window, cx);
                self.set_toast(
                    format!("{n} item(ns) renomeado(s) em lote (Ctrl+Z desfaz)"),
                    false,
                    cx,
                );
                self.refresh_pane(self.active_pane, cx);
            }
            Err(e) => {
                if let Some(ModalState::BatchRename(ref mut m)) = self.modal {
                    m.error = Some(e);
                }
                cx.notify();
            }
        }
    }

    pub fn open_new_folder_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.active().current_dir().cloned() else {
            return;
        };
        self.modal = Some(ModalState::Prompt(PromptModal {
            kind: PromptKind::NewFolder { dir },
            title: "Nova pasta".into(),
            subtitle: "Digite o nome da pasta (vazio cria 'Nova Pasta')".into(),
            value: String::new(),
            error: None,
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::Prompt;
        cx.notify();
    }

    pub fn open_new_file_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.active().current_dir().cloned() else {
            return;
        };
        self.modal = Some(ModalState::Prompt(PromptModal {
            kind: PromptKind::NewFile { dir },
            title: "Novo arquivo".into(),
            subtitle: "Digite o nome do arquivo (ex.: notas.md)".into(),
            value: String::new(),
            error: None,
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::Prompt;
        cx.notify();
    }

    pub fn ssh_prompt(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let old = index.and_then(|i| self.config.ssh_bookmarks.get(i));
        self.modal = Some(ModalState::Prompt(PromptModal {
            kind: PromptKind::Ssh(index),
            title: if old.is_some() {
                "Editar conexão SSH"
            } else {
                "Adicionar conexão SSH"
            }
            .into(),
            subtitle: "usuario@servidor[:porta]".into(),
            value: old
                .map(|b| format!("{}@{}:{}", b.user, b.host, b.port))
                .unwrap_or_default(),
            error: None,
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::Prompt;
        cx.notify();
    }

    pub fn change_ssh(
        &mut self,
        index: Option<usize>,
        bookmark: Option<SshBookmark>,
    ) -> Result<String, String> {
        let mut next = self.config.clone();
        let list = &mut next.ssh_bookmarks;
        if let Some(mut b) = bookmark {
            if list.iter().enumerate().any(|(i, x)| {
                Some(i) != index
                    && x.host.eq_ignore_ascii_case(&b.host)
                    && x.user == b.user
                    && x.port == b.port
            }) {
                return Err("Conexão já cadastrada".into());
            }
            if let Some(i) = index {
                let old = list.get_mut(i).ok_or("Conexão não encontrada")?;
                b.remote_path = old.remote_path.clone();
                if old.name != old.host {
                    b.name = old.name.clone();
                }
                *old = b;
            } else {
                list.push(b);
            }
        } else if let Some(i) = index.filter(|i| *i < list.len()) {
            list.remove(i);
        }
        next.save()?;
        self.config = next;
        Ok("Conexões SSH atualizadas".into())
    }

    pub fn submit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ModalState::Prompt(pm)) = self.modal.clone() else {
            return;
        };
        let val = pm.value.trim().to_string();
        let res: Result<String, String> = match pm.kind {
            PromptKind::Group(id) => self.edit_group(id, &val),
            PromptKind::Favorite(path) => self.edit_favorite(path, &val),
            PromptKind::ThemeField(i) => match self.update_draft(i, &val) {
                Ok(_) => {
                    self.modal = Some(ModalState::Editor);
                    self.input_focus = InputFocus::None;
                    cx.notify();
                    return;
                }
                Err(e) => Err(e),
            },
            PromptKind::NewFolder { dir } => {
                if val.is_empty() {
                    create_folder_immediate(&dir).map(|p| {
                        self.undo_stack.push(UndoOp::Mkdir(p.clone()));
                        format!(
                            "Pasta '{}' criada",
                            p.file_name().unwrap_or_default().to_string_lossy()
                        )
                    })
                } else {
                    if val.contains('/') || val == "." || val == ".." {
                        Err("Nome de pasta inválido".into())
                    } else {
                        let target = dir.join(&val);
                        std::fs::create_dir(&target)
                            .map_err(|e| format!("Falha ao criar pasta: {e}"))
                            .map(|_| {
                                self.undo_stack.push(UndoOp::Mkdir(target));
                                format!("Pasta '{val}' criada")
                            })
                    }
                }
            }
            PromptKind::NewFile { dir } => create_empty_file(&dir, &val).map(|p| {
                self.undo_stack.push(UndoOp::CreateFile(p));
                format!("Arquivo '{val}' criado")
            }),
            PromptKind::Rename { src } => rename_item(&src, &val).map(|dst| {
                self.undo_stack.push(UndoOp::Rename { from: src, to: dst });
                format!("Renomeado para '{val}'")
            }),
            PromptKind::Ssh(index) => {
                SshBookmark::parse(&val).and_then(|b| self.change_ssh(index, Some(b)))
            }
        };

        match res {
            Ok(msg) => {
                self.modal = None;
                self.input_focus = InputFocus::None;
                self.restore_focus(window, cx);
                self.set_toast(msg, false, cx);
                self.refresh_pane(self.active_pane, cx);
            }
            Err(err) => {
                if let Some(ModalState::Prompt(ref mut m)) = self.modal {
                    m.error = Some(err);
                }
                cx.notify();
            }
        }
    }

    pub fn open_quick_look(&mut self, cx: &mut Context<Self>) {
        if matches!(self.modal, Some(ModalState::QuickLook(_))) {
            self.modal = None;
            cx.notify();
            return;
        }
        let Some(path) = self.active().focused_row().map(|r| r.entry.path.clone()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let data = cx
                .background_executor()
                .spawn(async move { build_preview(&path) })
                .await;
            if let Some(d) = data {
                let _ = this.update(cx, |app, cx| {
                    app.modal = Some(ModalState::QuickLook(d));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_properties(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_file_properties(&path) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(props) => {
                    app.modal = Some(ModalState::Properties(props));
                    cx.notify();
                }
                Err(e) => app.set_toast(e, true, cx),
            });
        })
        .detach();
    }

    pub fn toggle_favorite_current(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.active().current_dir().cloned() else {
            return;
        };
        if let Some(pos) = self.config.favorites.iter().position(|f| f.path == dir) {
            let removed = self.config.favorites.remove(pos);
            self.save_config();
            self.set_toast(
                format!("Removido dos Favoritos: {}", removed.name),
                false,
                cx,
            );
        } else {
            let name = dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "/".into());
            let icon = icon_for_favorite_path(&dir).to_string();
            self.config.favorites.push(SidebarFavorite {
                group: String::new(),
                name: name.clone(),
                path: dir,
                icon,
            });
            self.save_config();
            self.set_toast(format!("Fixado nos Favoritos: {name}"), false, cx);
        }
    }

    pub fn toggle_executable_selected(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.active().focused_row() else {
            return;
        };
        if row.entry.is_dir {
            return;
        }
        let path = row.entry.path.clone();
        let next = !is_executable_file(&path);
        match set_executable_bit(&path, next) {
            Ok(_) => {
                self.set_toast(
                    if next {
                        "Permissão +x ativada"
                    } else {
                        "Permissão -x removida"
                    },
                    false,
                    cx,
                );
                self.refresh_pane(self.active_pane, cx);
            }
            Err(e) => self.set_toast(e, true, cx),
        }
    }

    pub fn duplicate_selected(&mut self, cx: &mut Context<Self>) {
        let paths = self.active().selected_paths_ordered();
        if paths.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { duplicate_paths(&paths) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(created) => {
                    let n = created.len();
                    app.undo_stack.push(UndoOp::Copy(created));
                    app.set_toast(format!("{n} item(ns) duplicado(s)"), false, cx);
                    app.refresh_pane(app.active_pane, cx);
                }
                Err(e) => app.set_toast(e, true, cx),
            });
        })
        .detach();
    }

    pub fn open_ssh_bookmark(&mut self, bm: SshBookmark, cx: &mut Context<Self>) {
        let pane_idx = self.active_pane;
        self.set_toast(format!("Montando SFTP {}…", bm.name), false, cx);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { mount_ssh_bookmark(&bm) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(path) => {
                    app.set_toast(format!("Conectado a {}", path.display()), false, cx);
                    app.navigate_to(pane_idx, PaneLocation::Dir(path), cx);
                }
                Err(e) => app.set_toast(e, true, cx),
            });
        })
        .detach();
    }

    pub fn restore_trash_items(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { restore_from_trash(&names) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(n) => app.set_toast(format!("{n} item(ns) restaurado(s)"), false, cx),
                    Err(e) => app.set_toast(e.message, true, cx),
                }
                app.trash_count = trash_count();
                app.refresh_pane(app.active_pane, cx);
            });
        })
        .detach();
    }

    pub fn delete_trash_items(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { delete_from_trash(&names) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(n) => {
                        app.set_toast(format!("{n} item(ns) removido(s) da Lixeira"), false, cx)
                    }
                    Err(e) => app.set_toast(e, true, cx),
                }
                app.trash_count = trash_count();
                app.refresh_pane(app.active_pane, cx);
            });
        })
        .detach();
    }

    pub fn empty_trash_now(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { empty_trash() })
                .await;
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(n) => app.set_toast(format!("Lixeira esvaziada ({n} itens)"), false, cx),
                    Err(e) => app.set_toast(e, true, cx),
                }
                app.trash_count = trash_count();
                app.refresh_pane(app.active_pane, cx);
            });
        })
        .detach();
    }

    pub fn move_cursor(&mut self, delta: isize, extend_sel: bool, cx: &mut Context<Self>) {
        let p = self.active_pane;
        let len = self.pane(p).rows.len();
        if len == 0 {
            return;
        }
        let cur = self.pane(p).cursor_idx;
        let next = (cur as isize + delta).clamp(0, (len - 1) as isize) as usize;
        let pane = self.pane_mut(p);
        pane.cursor_idx = next;
        if extend_sel {
            let anchor = pane.anchor_idx.unwrap_or(cur);
            pane.anchor_idx = Some(anchor);
            let lo = anchor.min(next);
            let hi = anchor.max(next);
            pane.selected.clear();
            for row in &pane.rows[lo..=hi] {
                pane.selected.insert(row.entry.path.clone());
            }
        } else if let Some(row) = pane.rows.get(next) {
            pane.selected.clear();
            pane.selected.insert(row.entry.path.clone());
            pane.anchor_idx = Some(next);
        }
        self.scroll_cursor_into_view(p);
        self.schedule_preview_for_cursor(cx);
        cx.notify();
    }

    pub fn handle_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let mods = ev.keystroke.modifiers;
        let ctrl = mods.control;
        let shift = mods.shift;
        let alt = mods.alt;

        // Global Escape closes menus, modals, inputs, or cancels active transfer
        if key == "escape" {
            self.pending_g = false;
            if self.context_menu.take().is_some() {
                cx.notify();
                return;
            }
            if matches!(
                &self.modal,
                Some(ModalState::Prompt(PromptModal {
                    kind: PromptKind::ThemeField(_),
                    ..
                }))
            ) {
                self.modal = Some(ModalState::Editor);
                self.input_focus = InputFocus::None;
                cx.notify();
                return;
            }
            if self.modal.take().is_some() {
                self.input_focus = InputFocus::None;
                self.restore_focus(window, cx);
                cx.notify();
                return;
            }
            if self.input_focus != InputFocus::None {
                if let InputFocus::FilterBar(p) = self.input_focus {
                    let pane = self.pane_mut(p);
                    pane.filter.clear();
                    pane.filter_visible = false;
                    pane.filter_recursive = false;
                    self.input_focus = InputFocus::None;
                    self.refresh_pane(p, cx);
                } else {
                    self.input_focus = InputFocus::None;
                    cx.notify();
                }
                return;
            }
            if let Some(ref tr) = self.active_transfer {
                tr.cancel();
                self.set_toast("Cancelando transferência…", false, cx);
                return;
            }
            if !self.active().selected.is_empty() {
                self.active_mut().clear_selection();
                cx.notify();
            }
            return;
        }

        if self.modal.is_none() && ctrl && !shift && self.active().current_dir().is_some() {
            let digit = key.trim_start_matches("kp_").trim_start_matches("KP_");
            let view = match digit {
                "1" => Some(kiba_core::ViewMode::Details),
                "2" => Some(kiba_core::ViewMode::Compact),
                "3" => Some(kiba_core::ViewMode::Grid),
                "4" => Some(kiba_core::ViewMode::Gallery),
                _ => None,
            };
            if let Some(v) = view {
                self.input_focus = InputFocus::None;
                self.context_menu = None;
                self.set_view(v, cx);
                cx.stop_propagation();
                return;
            }
        }
        // Route typing when a text input is focused
        if self.input_focus != InputFocus::None {
            self.handle_text_input_key(ev, window, cx);
            return;
        }

        // Modal shortcuts when no text field is active
        if let Some(ref modal) = self.modal {
            match modal {
                ModalState::QuickLook(_) => {
                    if key == "space" || key == "q" {
                        self.modal = None;
                        self.restore_focus(window, cx);
                        cx.notify();
                    }
                    return;
                }
                ModalState::Properties(_) => {
                    if key == "enter" || key == "q" {
                        self.modal = None;
                        self.restore_focus(window, cx);
                        cx.notify();
                    }
                    return;
                }
                ModalState::ConfirmDelete(_) => {
                    if key == "enter" {
                        self.confirm_permanent_delete(window, cx);
                    }
                    return;
                }
                ModalState::BatchRename(_) => {
                    if key == "enter" {
                        self.apply_bulk_rename(window, cx);
                    }
                    return;
                }
                ModalState::FavoriteIconPicker { .. } => {
                    if key == "escape" {
                        self.modal = None;
                        self.restore_focus(window, cx);
                        cx.notify();
                    }
                    return;
                }
                ModalState::Editor
                | ModalState::Commands
                | ModalState::Themes
                | ModalState::Prompt(_) => return,
            }
        }

        // Ctrl shortcuts (Dolphin / Thunar / Tana)
        if ctrl {
            match key {
                "p" if shift => {
                    self.modal = Some(ModalState::Commands);
                    cx.notify();
                }
                "0" | "kp_0" => self.zoom_by(self.active_pane, 0, cx),
                "+" | "=" | "plus" | "equal" | "kp_add" => self.zoom_by(self.active_pane, 16, cx),
                "-" | "minus" | "kp_subtract" => self.zoom_by(self.active_pane, -16, cx),

                "q" => {
                    window.remove_window();
                    cx.notify();
                }
                "t" => self.new_tab(cx),
                "w" => {
                    let p = self.active_pane;
                    let t = self.groups[p].active_tab;
                    self.close_tab(p, t, cx);
                }
                "tab" => {
                    let p = self.active_pane;
                    let len = self.groups[p].tabs.len();
                    if len > 1 {
                        let cur = self.groups[p].active_tab;
                        let next = if shift {
                            (cur + len - 1) % len
                        } else {
                            (cur + 1) % len
                        };
                        self.select_tab(p, next, cx);
                    }
                }
                "l" => {
                    if let Some(dir) = self.active().current_dir() {
                        self.address_input = dir.to_string_lossy().into_owned();
                    }
                    self.edit_cursor = usize::MAX;
                    self.input_focus = InputFocus::AddressBar;
                    cx.notify();
                }
                "f" if shift => {
                    let p = self.active_pane;
                    let pane = self.pane_mut(p);
                    pane.filter_visible = true;
                    pane.filter_recursive = true;
                    self.edit_cursor = usize::MAX;
                    self.input_focus = InputFocus::FilterBar(p);
                    cx.notify();
                }
                "f" | "i" => {
                    let p = self.active_pane;
                    let pane = self.pane_mut(p);
                    pane.filter_visible = true;
                    pane.filter_recursive = false;
                    self.edit_cursor = usize::MAX;
                    self.input_focus = InputFocus::FilterBar(p);
                    cx.notify();
                }
                "h" => self.toggle_hidden(cx),
                "c" => self.copy_selected(ClipOp::Copy, cx),
                "x" => self.copy_selected(ClipOp::Cut, cx),
                "v" => self.paste_into_active(cx),
                "z" => self.perform_undo(cx),
                "d" => self.toggle_favorite_current(cx),
                "a" => {
                    let pane = self.active_mut();
                    pane.selected = pane.rows.iter().map(|r| r.entry.path.clone()).collect();
                    cx.notify();
                }
                "n" if shift => self.open_new_folder_prompt(cx),
                "n" => self.open_new_file_prompt(cx),
                "r" => {
                    let paths = self.active().selected_paths_ordered();
                    if paths.len() > 1 {
                        self.open_bulk_rename(paths, cx);
                    } else {
                        self.refresh_pane(self.active_pane, cx);
                    }
                }
                _ => {}
            }
            return;
        }

        // Alt shortcuts
        if alt {
            match key {
                "left" => self.go_back(self.active_pane, cx),
                "right" => self.go_forward(self.active_pane, cx),
                "up" => self.go_up(self.active_pane, cx),
                "." => self.toggle_hidden(cx),
                "p" => self.toggle_preview(cx),
                "t" => self.cycle_theme(cx),
                "enter" => {
                    if let Some(row) = self.active().focused_row() {
                        self.open_properties(row.entry.path.clone(), cx);
                    }
                }
                _ => {}
            }
            return;
        }

        // Two-key sequence `gg` (Yazi/Vim jump to top)
        if self.pending_g {
            self.pending_g = false;
            if key == "g" {
                let cur = self.active().cursor_idx as isize;
                self.move_cursor(-cur, false, cx);
                return;
            }
        }

        // Standard + Yazi/Vim single-key bindings
        match key {
            "f11" => {
                self.config.zen = !self.config.zen;
                self.save_config();
                cx.notify();
            }
            "f3" => self.toggle_split(cx),
            "f4" => {
                if let Some(dir) = self.active().current_dir().cloned() {
                    if let Err(e) = open_terminal_in(&dir) {
                        self.set_toast(e, true, cx);
                    }
                }
            }
            "f5" => self.refresh_pane(self.active_pane, cx),
            "f2" | "r" => self.open_rename_or_bulk(cx),
            "tab" => {
                if self.config.split_view {
                    self.active_pane = 1 - self.active_pane;
                    self.context_menu = None;
                    if let Some(d) = self.active().current_dir() {
                        self.address_input = d.to_string_lossy().into_owned();
                    }
                    self.schedule_preview_for_cursor(cx);
                    cx.notify();
                }
            }
            "right" if self.active().columns > 1 => self.move_cursor(1, shift, cx),
            "left" if self.active().columns > 1 => self.move_cursor(-1, shift, cx),
            "down" | "j" => self.move_cursor(self.active().columns as isize, shift, cx),
            "up" | "k" => self.move_cursor(-(self.active().columns as isize), shift, cx),
            "pagedown" => self.move_cursor(18, shift, cx),
            "pageup" => self.move_cursor(-18, shift, cx),
            "home" => {
                let cur = self.active().cursor_idx as isize;
                self.move_cursor(-cur, shift, cx);
            }
            "end" => {
                let len = self.active().rows.len();
                if len > 0 {
                    let delta = (len - 1) as isize - self.active().cursor_idx as isize;
                    self.move_cursor(delta, shift, cx);
                }
            }
            "g" if shift => {
                let len = self.active().rows.len();
                if len > 0 {
                    let delta = (len - 1) as isize - self.active().cursor_idx as isize;
                    self.move_cursor(delta, false, cx);
                }
            }
            "g" => {
                self.pending_g = true;
            }
            "enter" | "l" => {
                if let Some(row) = self.active().focused_row() {
                    let p = row.entry.path.clone();
                    let is_dir = row.entry.is_dir;
                    self.activate_path(self.active_pane, p, is_dir, cx);
                }
            }
            "right" => {
                if let Some(row) = self.active().focused_row() {
                    if row.entry.is_dir {
                        let p = row.entry.path.clone();
                        if !row.is_expanded {
                            self.toggle_expand_dir(self.active_pane, p, cx);
                        } else {
                            self.move_cursor(1, false, cx);
                        }
                    }
                }
            }
            "left" => {
                if let Some(row) = self.active().focused_row() {
                    if row.entry.is_dir && row.is_expanded {
                        let p = row.entry.path.clone();
                        self.toggle_expand_dir(self.active_pane, p, cx);
                    } else {
                        self.go_up(self.active_pane, cx);
                    }
                } else {
                    self.go_up(self.active_pane, cx);
                }
            }
            "backspace" | "h" => self.go_up(self.active_pane, cx),
            "space" => self.open_quick_look(cx),
            "/" => {
                let p = self.active_pane;
                let pane = self.pane_mut(p);
                pane.filter_visible = true;
                pane.filter_recursive = false;
                self.edit_cursor = usize::MAX;
                self.input_focus = InputFocus::FilterBar(p);
                cx.notify();
            }
            "." => self.toggle_hidden(cx),
            "~" => {
                let home = PathBuf::from(&self.home_dir);
                self.navigate_to(self.active_pane, PaneLocation::Dir(home), cx);
            }
            "y" => self.copy_selected(ClipOp::Copy, cx),
            "x" => self.copy_selected(ClipOp::Cut, cx),
            "p" => self.paste_into_active(cx),
            "d" | "delete" if shift => self.request_permanent_delete(cx),
            "d" | "delete" => self.trash_selected(cx),
            "a" => self.open_new_file_prompt(cx),
            "i" => self.toggle_preview(cx),
            "c" if shift => {
                if let Some(row) = self.active().focused_row() {
                    let s = row.entry.path.to_string_lossy().into_owned();
                    copy_text_to_clipboard(&s);
                    self.set_toast("Caminho copiado", false, cx);
                }
            }
            _ => {}
        }
    }

    fn handle_text_input_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control;

        let paste = if ctrl && key == "v" {
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .map(|s| s.lines().next().unwrap_or("").to_owned())
        } else {
            None
        };
        let ctrl = ctrl && paste.is_none();
        let chars = paste.as_deref().or(ev.keystroke.key_char.as_deref());
        match self.input_focus {
            InputFocus::AddressBar => {
                if key == "enter" {
                    let raw = self.address_input.trim().to_string();
                    let expanded = if raw == "~" {
                        PathBuf::from(&self.home_dir)
                    } else if let Some(rest) = raw.strip_prefix("~/") {
                        PathBuf::from(&self.home_dir).join(rest)
                    } else {
                        PathBuf::from(&raw)
                    };
                    self.input_focus = InputFocus::None;
                    if expanded.is_dir() {
                        self.navigate_to(self.active_pane, PaneLocation::Dir(expanded), cx);
                    } else {
                        self.set_toast(format!("Pasta não encontrada: {raw}"), true, cx);
                    }
                    return;
                }
                edit(
                    &mut self.address_input,
                    &mut self.edit_cursor,
                    key,
                    ctrl,
                    chars,
                );
                cx.notify();
            }
            InputFocus::FilterBar(p) => {
                if key == "enter" {
                    self.input_focus = InputFocus::None;
                    cx.notify();
                    return;
                }
                if {
                    let mut cursor = self.edit_cursor;
                    let changed = edit(&mut self.pane_mut(p).filter, &mut cursor, key, ctrl, chars);
                    self.edit_cursor = cursor;
                    cx.notify();
                    changed
                } {
                    self.refresh_pane(p, cx);
                }
            }
            InputFocus::Prompt => {
                if key == "enter" {
                    self.submit_prompt(window, cx);
                    return;
                }
                if let Some(ModalState::Prompt(ref mut pm)) = self.modal {
                    cx.notify();
                    if edit(&mut pm.value, &mut self.edit_cursor, key, ctrl, chars) {
                        pm.error = None;
                        cx.notify();
                    }
                }
            }
            InputFocus::BatchField(field) => {
                if key == "enter" {
                    self.apply_bulk_rename(window, cx);
                    return;
                }
                if key == "tab" {
                    let next = match field {
                        BatchField::Find => BatchField::Replace,
                        BatchField::Replace => BatchField::Find,
                        BatchField::Prefix => BatchField::Suffix,
                        BatchField::Suffix => BatchField::Prefix,
                    };
                    self.edit_cursor = usize::MAX;
                    self.input_focus = InputFocus::BatchField(next);
                    cx.notify();
                    return;
                }
                cx.notify();
                let mut changed = false;
                if let Some(ModalState::BatchRename(ref mut br)) = self.modal {
                    let buf = match field {
                        BatchField::Find => &mut br.form.find,
                        BatchField::Replace => &mut br.form.replace,
                        BatchField::Prefix => &mut br.form.prefix,
                        BatchField::Suffix => &mut br.form.suffix,
                    };
                    changed = edit(buf, &mut self.edit_cursor, key, ctrl, chars);
                }
                if changed {
                    self.recompute_bulk_preview();
                    cx.notify();
                }
            }
            InputFocus::None => {}
        }
    }
}

impl KibaApp {
    pub fn with_cursor(&self, s: &str) -> String {
        let mut text = s.to_owned();
        let pos = self.edit_cursor.min(s.len());
        text.insert(
            if s.is_char_boundary(pos) {
                pos
            } else {
                s.len()
            },
            '▏',
        );
        text
    }
}
fn edit(text: &mut String, cursor: &mut usize, key: &str, ctrl: bool, chars: Option<&str>) -> bool {
    let mut b = kiba_core::text_input::TextBuffer::new(std::mem::take(text), *cursor);
    let mut changed = true;
    match (ctrl, key) {
        (true, "u") => b.clear(),
        (true, "backspace") => b.backspace_word(),
        (false, "backspace") => b.backspace(),
        (_, "delete") => b.delete(),
        (_, "left" | "right" | "home" | "end") => {
            changed = false;
            match key {
                "home" => b.move_home(),
                "end" => b.move_end(),
                "left" if ctrl => b.move_word_left(),
                "right" if ctrl => b.move_word_right(),
                "left" => b.move_left(),
                _ => b.move_right(),
            }
        }
        (false, _) => {
            let s = chars.unwrap_or(if key == "space" { " " } else { "" });
            if !s.is_empty() && !s.chars().any(char::is_control) {
                b.insert_str(s)
            } else {
                changed = false
            }
        }
        _ => changed = false,
    }
    *cursor = b.cursor();
    *text = b.into_string();
    changed
}
