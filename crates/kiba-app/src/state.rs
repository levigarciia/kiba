use ahash::{AHashMap, AHashSet};
use gpui::{
    Context, FocusHandle, Pixels, Point, Render, ScrollHandle, UniformListScrollHandle, Window,
    div, prelude::*,
};
use kiba_core::{
    BatchPreviewRow, BatchRenameForm, FileProperties, PaneLocation, PreviewData, RecentEntry,
    SortColumn, TransferProgress, TrashEntry, UndoOp, VisibleRow, WatchHandle,
};
use kiba_system::{AppConfig, StorageSnapshot};
use kiba_theme::Palette;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipOp {
    Copy,
    Cut,
}

#[derive(Clone, Debug)]
pub struct FileClipboard {
    pub op: ClipOp,
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputFocus {
    None,
    AddressBar,
    FilterBar(usize),
    Prompt,
    BatchField(BatchField),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchField {
    Find,
    Replace,
    Prefix,
    Suffix,
}

#[derive(Clone, Debug)]
pub enum PromptKind {
    Group(Option<String>),
    Favorite(PathBuf),
    ThemeField(usize),
    NewFile { dir: PathBuf },
    NewFolder { dir: PathBuf },
    Rename { src: PathBuf },
    Ssh(Option<usize>),
}

/// Menu de clique direito aberto sobre um favorito da barra lateral.
#[derive(Clone)]
pub struct FavoriteCtxMenu {
    pub path: PathBuf,
    pub position: Point<Pixels>,
}

/// Seleção por arraste de área (marquee) na lista de arquivos.
pub struct RubberBand {
    pub pane_idx: usize,
    pub start: Point<Pixels>,
    pub end: Point<Pixels>,
}

#[derive(Clone, Debug)]
pub struct PromptModal {
    pub kind: PromptKind,
    pub title: String,
    pub subtitle: String,
    pub value: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ContextMenu {
    pub pane_idx: usize,
    pub position: Point<Pixels>,
    pub target: Option<PathBuf>,
    pub target_is_dir: bool,
}

#[derive(Clone, Debug)]
pub struct BatchRenameModal {
    pub form: BatchRenameForm,
    pub preview: Vec<BatchPreviewRow>,
    pub error: Option<String>,
    pub scroll: ScrollHandle,
}

#[derive(Clone, Debug)]
pub struct ConfirmDeleteModal {
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub enum ModalState {
    Themes,
    Editor,
    Commands,
    Prompt(PromptModal),
    BatchRename(BatchRenameModal),
    QuickLook(PreviewData),
    Properties(FileProperties),
    ConfirmDelete(ConfirmDeleteModal),
    FavoriteIconPicker { path: PathBuf },
}

#[derive(Clone, Debug)]
pub struct StatusToast {
    pub message: String,
    pub is_error: bool,
}

pub struct PaneState {
    pub view: kiba_core::ViewMode,
    pub columns: usize,
    pub location: PaneLocation,
    pub history_back: Vec<PaneLocation>,
    pub history_fwd: Vec<PaneLocation>,
    /// Shared immutable snapshot — `uniform_list` clones the `Arc` in O(1) (0 allocations!).
    pub rows: Arc<Vec<VisibleRow>>,
    pub trash_rows: Arc<Vec<TrashEntry>>,
    pub recent_rows: Arc<Vec<RecentEntry>>,
    pub expanded_dirs: AHashSet<PathBuf>,
    pub selected: AHashSet<PathBuf>,
    pub selected_trash: AHashSet<String>,
    pub cursor_idx: usize,
    pub anchor_idx: Option<usize>,
    pub sort_col: SortColumn,
    pub sort_desc: bool,
    pub filter: String,
    pub filter_visible: bool,
    pub filter_recursive: bool,
    pub filter_regex: bool,
    pub searching: bool,
    pub skipped: usize,
    pub error_msg: Option<String>,
    pub free_space: Option<(u64, u64)>,
    pub scroll: UniformListScrollHandle,
    pub devices_scroll: ScrollHandle,
}

impl PaneState {
    pub fn new(start_dir: PathBuf) -> Self {
        Self {
            view: Default::default(),
            columns: 1,
            location: PaneLocation::Dir(start_dir),
            history_back: Vec::new(),
            history_fwd: Vec::new(),
            rows: Arc::new(Vec::new()),
            trash_rows: Arc::new(Vec::new()),
            recent_rows: Arc::new(Vec::new()),
            expanded_dirs: AHashSet::new(),
            selected: AHashSet::new(),
            selected_trash: AHashSet::new(),
            cursor_idx: 0,
            anchor_idx: None,
            sort_col: SortColumn::Name,
            sort_desc: false,
            filter: String::new(),
            filter_visible: false,
            filter_recursive: false,
            filter_regex: false,
            searching: false,
            skipped: 0,
            error_msg: None,
            free_space: None,
            scroll: UniformListScrollHandle::new(),
            devices_scroll: ScrollHandle::new(),
        }
    }

    pub fn current_dir(&self) -> Option<&PathBuf> {
        match &self.location {
            PaneLocation::Dir(p) => Some(p),
            _ => None,
        }
    }

    pub fn tab_title(&self, home: &str) -> String {
        match &self.location {
            PaneLocation::Dir(p) => {
                if p.to_string_lossy() == home {
                    "~".into()
                } else {
                    p.file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "/".into())
                }
            }
            PaneLocation::Devices => "Dispositivos".into(),
            PaneLocation::Trash => "Lixeira".into(),
            PaneLocation::Recent => "Recentes".into(),
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.selected_trash.clear();
        self.anchor_idx = None;
    }

    pub fn focused_row(&self) -> Option<&VisibleRow> {
        self.current_dir()?;
        self.rows.get(self.cursor_idx)
    }

    pub fn selected_paths_ordered(&self) -> Vec<PathBuf> {
        if self.current_dir().is_none() {
            return vec![];
        }
        if self.selected.is_empty() {
            return self
                .focused_row()
                .map(|r| vec![r.entry.path.clone()])
                .unwrap_or_default();
        }
        self.rows
            .iter()
            .filter(|r| self.selected.contains(&r.entry.path))
            .map(|r| r.entry.path.clone())
            .collect()
    }

    pub fn selected_total_bytes(&self) -> (usize, u64) {
        if self.selected.is_empty() {
            return (0, 0);
        }
        let mut count = 0usize;
        let mut bytes = 0u64;
        for r in self.rows.iter() {
            if self.selected.contains(&r.entry.path) {
                count += 1;
                bytes = bytes.saturating_add(r.entry.size);
            }
        }
        (count, bytes)
    }
}

pub struct PaneGroup {
    pub tabs: Vec<PaneState>,
    pub active_tab: usize,
}

impl PaneGroup {
    pub fn new(start: PathBuf) -> Self {
        Self {
            tabs: vec![PaneState::new(start)],
            active_tab: 0,
        }
    }

    pub fn current(&self) -> &PaneState {
        &self.tabs[self.active_tab.min(self.tabs.len() - 1)]
    }

    pub fn current_mut(&mut self) -> &mut PaneState {
        let idx = self.active_tab.min(self.tabs.len() - 1);
        &mut self.tabs[idx]
    }
}

pub struct KibaApp {
    pub startup_selection: ahash::AHashSet<PathBuf>,
    pub customs: Vec<kiba_system::config::CustomTheme>,
    pub draft: Option<kiba_system::config::CustomTheme>,
    pub branches: std::collections::BTreeMap<PathBuf, Vec<PathBuf>>,
    pub zoom_gen: u64,

    pub focus_handle: FocusHandle,
    pub palette: Palette,
    pub config: AppConfig,
    pub home_dir: String,

    pub groups: [PaneGroup; 2],
    pub active_pane: usize,

    pub edit_cursor: usize,
    pub input_focus: InputFocus,
    pub address_input: String,
    pub pending_g: bool,

    pub storage: StorageSnapshot,
    pub trash_count: usize,
    pub extra_recent: Vec<(PathBuf, i64)>,

    pub dir_sizes: AHashMap<PathBuf, (u64, u64)>,
    pub dir_size_cancel: Arc<AtomicBool>,

    pub pane_gen: [u64; 2],
    pub search_cancel: [Arc<AtomicBool>; 2],
    pub watches: [Option<WatchHandle>; 2],

    pub preview: Option<PreviewData>,
    pub preview_gen: u64,
    pub preview_scroll: ScrollHandle,
    pub quick_look_scroll: ScrollHandle,
    pub sidebar_scroll: ScrollHandle,

    pub clipboard: Option<FileClipboard>,
    pub undo_stack: Vec<UndoOp>,
    pub active_transfer: Option<Arc<TransferProgress>>,

    pub context_menu: Option<ContextMenu>,
    pub favorite_ctx_menu: Option<FavoriteCtxMenu>,
    pub rubber_band: Option<RubberBand>,
    /// Deslocamento de cada área de arquivos na janela, capturado durante a
    /// pintura para converter a posição do mouse em coordenadas de conteúdo
    /// durante o arraste de área (marquee). Um índice por painel (exibição
    /// dividida).
    pub list_wrap_offset: [Point<Pixels>; 2],
    pub modal: Option<ModalState>,
    pub toast: Option<StatusToast>,

    pub thumbnails: crate::thumbnails::Thumbnails,
    pub split_ratio: f32,
    pub resizing_split: Option<(f32, f32)>,
    pub resizing_sidebar: bool,
}

impl KibaApp {
    pub fn new(
        start_dir: PathBuf,
        selection: Vec<PathBuf>,
        start_devices: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let home_dir = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let config = AppConfig::load();
        let customs = kiba_system::config::CustomTheme::load_all();
        let mut palette = customs
            .iter()
            .find(|t| Some(&t.name) == config.custom.as_ref())
            .and_then(|t| t.palette().ok())
            .unwrap_or_else(|| Palette::for_variant(config.theme));
        palette.icon_style = config.icon_style;
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        cx.observe_window_activation(window, |app, w, cx| {
            if w.is_window_active() {
                for i in 0..if app.config.split_view { 2 } else { 1 } {
                    if app
                        .pane(i)
                        .current_dir()
                        .is_some_and(|d| kiba_core::watch::is_remote(d))
                    {
                        app.refresh_pane(i, cx);
                    }
                }
            }
        })
        .detach();

        let second_start = start_dir.clone();
        let mut g0 = PaneGroup::new(start_dir.clone());
        if start_devices {
            g0.current_mut().location = PaneLocation::Devices;
        }
        let mut g1 = PaneGroup::new(second_start);
        g0.current_mut().view = config
            .directory_views
            .get(&start_dir)
            .copied()
            .unwrap_or(config.views[0]);
        g1.current_mut().view = config.views[1];

        let mut app = Self {
            startup_selection: selection.into_iter().collect(),
            customs,
            draft: None,
            branches: Default::default(),
            zoom_gen: 0,
            focus_handle,
            palette,
            config,
            home_dir,
            groups: [g0, g1],
            active_pane: 0,
            edit_cursor: usize::MAX,
            input_focus: InputFocus::None,
            address_input: start_dir.to_string_lossy().into_owned(),
            pending_g: false,
            storage: StorageSnapshot::default(),
            trash_count: 0,
            extra_recent: Vec::new(),
            dir_sizes: AHashMap::new(),
            dir_size_cancel: Arc::new(AtomicBool::new(false)),
            pane_gen: [0, 0],
            search_cancel: [
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
            ],
            watches: [None, None],
            preview: None,
            preview_gen: 0,
            preview_scroll: ScrollHandle::new(),
            quick_look_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            clipboard: None,
            undo_stack: Vec::new(),
            active_transfer: None,
            context_menu: None,
            favorite_ctx_menu: None,
            rubber_band: None,
            list_wrap_offset: [Point::default(), Point::default()],
            modal: None,
            toast: None,
            thumbnails: Default::default(),
            split_ratio: 0.5,
            resizing_split: None,
            resizing_sidebar: false,
        };

        if app.config.tree {
            app.expand_branch(PathBuf::from("/"), cx);
        }
        app.refresh_pane(0, cx);
        if app.config.split_view {
            app.refresh_pane(1, cx);
        }
        app.refresh_storage(cx);
        app
    }

    pub fn pane(&self, idx: usize) -> &PaneState {
        self.groups[idx].current()
    }

    pub fn pane_mut(&mut self, idx: usize) -> &mut PaneState {
        self.groups[idx].current_mut()
    }

    pub fn active(&self) -> &PaneState {
        self.pane(self.active_pane)
    }

    pub fn active_mut(&mut self) -> &mut PaneState {
        self.pane_mut(self.active_pane)
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, is_error: bool, cx: &mut Context<Self>) {
        self.toast = Some(StatusToast {
            message: msg.into(),
            is_error,
        });
        cx.notify();
    }

    pub fn restore_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
    }

    pub fn save_config(&self) {
        let _ = self.config.save();
    }
}

impl Render for KibaApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;

        let mut root = div()
            .id("kiba-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(p.surface)
            .text_color(p.text)
            .font_family(p.font_family)
            .border_1()
            .border_color(p.border_subtle)
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .on_key_down(cx.listener(|this, ev, window, cx| {
                this.handle_key_down(ev, window, cx);
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _window, cx| {
                if let Some((origin, span)) = this.resizing_split {
                    if ev.pressed_button.is_none() {
                        this.resizing_split = None;
                        return;
                    }
                    this.split_ratio = ((f32::from(ev.position.x) - origin) / span).clamp(0.2, 0.8);
                    cx.notify();
                }
                if this.resizing_sidebar {
                    if ev.pressed_button.is_none() {
                        this.resizing_sidebar = false;
                        this.save_config();
                        return;
                    }
                    let x: f32 = ev.position.x.into();
                    this.config.sidebar_width = x.round().clamp(176.0, 380.0);
                    cx.notify();
                }
                if let Some(band) = this.rubber_band.as_mut() {
                    band.end = ev.position;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(move |this, _, _window, cx| {
                    this.resizing_split = None;
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.save_config();
                    }
                    if this.rubber_band.is_some() {
                        this.apply_rubber_band(this.rubber_band.as_ref().unwrap().pane_idx, cx);
                    }
                }),
            )
            .when(!self.config.zen, |root| {
                root.child(self.render_top_bar(window, cx))
            })
            .child(self.render_workspace_body(window, cx))
            .when(!self.config.zen, |root| {
                root.child(self.render_status_bar(cx))
            });

        if let Some(menu) = self.context_menu.clone() {
            root = root.child(self.render_context_menu(menu, window, cx));
        }
        if let Some(menu) = self.favorite_ctx_menu.clone() {
            root = root.child(self.render_favorite_ctx_menu(menu, window, cx));
        }

        if let Some(modal) = self.modal.clone() {
            root = root.child(self.render_modal(modal, cx));
        }

        root
    }
}
