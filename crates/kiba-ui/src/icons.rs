//! Kiba multi-style lightweight GPUI icon system (zero external dependencies).
//!
//! Styles controlled by `Palette::icon_style`:
//! - `0`: Harmonia (default) — layered flat-vector GPUI shapes with soft depth & semantic color accents
//! - `1`: Minimalista — architectural thin-line wireframe silhouettes
//! - `2`: Retrô pixel — crisp integer-snapped 12×12 pixel-art sprites (RLE-merged GPU quads)
//! - `3`: Clássico atual — classic Nerd Font / Unicode glyphs + `folder_mark`

use crate::widgets::folder_mark;
use gpui::{
    AnyElement, BorderStyle, Bounds, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point,
    Rgba, StrokeOptions, Window, canvas, div, fill, point, prelude::*, px, quad, size,
    transparent_black,
};
use kiba_core::FileEntry;
use kiba_theme::Palette;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconStyle {
    #[default]
    Harmonia,
    Minimal,
    RetroPixel,
    Classic,
}

impl IconStyle {
    #[inline]
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Minimal,
            2 => Self::RetroPixel,
            3 => Self::Classic,
            _ => Self::Harmonia,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Harmonia => "Harmonia",
            Self::Minimal => "Minimalista",
            Self::RetroPixel => "Retrô pixel",
            Self::Classic => "Clássico",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    // Folders
    Folder,
    FolderLink,
    NewFolder,

    // Files
    File,
    FileText,
    FileMarkdown,
    FileCode,
    FileRust,
    FilePython,
    FileWeb,
    FileConfig,
    FileScript,
    FilePdf,
    FileImage,
    FileVideo,
    FileAudio,
    FileArchive,
    FileDisc,
    FilePackage,
    FileWindows,
    FileFont,
    FileDatabase,
    FileLock,
    FileLink,
    FileExec,

    // Favorites & Places
    Home,
    Recent,
    Trash,
    TrashFull,
    Downloads,
    Documents,
    Pictures,
    Screenshots,
    Videos,
    Music,
    Projects,
    Desktop,
    Star,
    StarOutline,

    // Navigation & Chrome
    Back,
    Forward,
    Up,
    ChevronRight,
    ChevronDown,
    Split,
    Preview,
    Hidden,
    Theme,
    ViewDetails,
    ViewCompact,
    ViewGrid,
    ViewGallery,
    Search,
    Filter,
    Terminal,
    Plus,
    Close,
    Refresh,

    // Actions & Context Menu & Drag
    Open,
    Copy,
    Cut,
    Paste,
    Duplicate,
    CopyPath,
    Rename,
    BatchRename,
    Extract,
    Compress,
    NewFile,
    DeletePermanent,
    Info,
    Edit,
    Wine,
    Move,
    Drag,

    // Devices & Network
    Drive,
    DriveDisk,
    Usb,
    Network,
    Eject,
}

impl Icon {
    pub fn from_file(name: &str, is_dir: bool, is_symlink: bool, mode: u32) -> Self {
        if is_dir {
            return if is_symlink {
                Self::FolderLink
            } else {
                Self::Folder
            };
        }

        let ext_raw = name
            .rsplit_once('.')
            .and_then(|(stem, ext)| if stem.is_empty() { None } else { Some(ext) })
            .unwrap_or("");

        let mut buf = [0u8; 16];
        let ext: &str = if ext_raw.len() <= buf.len() && ext_raw.is_ascii() {
            for (i, b) in ext_raw.bytes().enumerate() {
                buf[i] = b.to_ascii_lowercase();
            }
            std::str::from_utf8(&buf[..ext_raw.len()]).unwrap_or("")
        } else {
            ""
        };

        match ext {
            "rs" => Self::FileRust,
            "py" => Self::FilePython,
            "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "c" | "h" | "cpp" | "cc" | "hpp"
            | "go" | "lua" | "java" | "kt" | "zig" | "rb" | "php" => Self::FileCode,
            "sh" | "bash" | "zsh" | "fish" => Self::FileScript,
            "json" | "jsonc" | "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" => Self::FileConfig,
            "md" | "markdown" => Self::FileMarkdown,
            "txt" | "log" | "csv" => Self::FileText,
            "html" | "htm" | "css" | "scss" | "xml" | "svg" => Self::FileWeb,
            "pdf" => Self::FilePdf,
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "avif" | "jxl" => {
                Self::FileImage
            }
            "mp4" | "mkv" | "webm" | "mov" | "avi" => Self::FileVideo,
            "mp3" | "flac" | "ogg" | "wav" | "opus" | "m4a" => Self::FileAudio,
            "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" => Self::FileArchive,
            "iso" | "img" => Self::FileDisc,
            "deb" | "rpm" | "pkg" | "appimage" => Self::FilePackage,
            "exe" | "msi" | "dll" | "bat" => Self::FileWindows,
            "ttf" | "otf" | "woff" | "woff2" => Self::FileFont,
            "sql" | "db" | "sqlite" => Self::FileDatabase,
            "lock" => Self::FileLock,
            _ => {
                if is_symlink {
                    Self::FileLink
                } else if mode & 0o111 != 0 {
                    Self::FileExec
                } else {
                    Self::File
                }
            }
        }
    }

    /// Ícone de pasta por tipo (Downloads, Imagens, Vídeos…) derivado do nome.
    /// Usado tanto na barra lateral quanto na área de arquivos, para que pastas
    /// especiais ganhem o ícone próprio em qualquer lugar do explorer.
    pub fn from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "downloads" => Self::Downloads,
            "documents" | "documentos" => Self::Documents,
            "pictures" | "imagens" => Self::Pictures,
            "screenshots" | "capturas" => Self::Screenshots,
            "videos" | "vídeos" => Self::Videos,
            "music" | "músicas" => Self::Music,
            "projects" | "projetos" | "code" => Self::Projects,
            "desktop" => Self::Desktop,
            _ => Self::Folder,
        }
    }

    /// Ícone de pasta por tipo derivado do caminho do diretório.
    pub fn from_dir(path: &Path) -> Self {
        Self::from_name(
            &path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
        )
    }

    pub fn from_favorite(saved_icon: &str, path: &Path) -> Self {
        match saved_icon {
            "󰋜" => return Self::Home,
            "󰇚" => return Self::Downloads,
            "󰈙" => return Self::Documents,
            "󰉏" => return Self::Pictures,
            "󰹑" => return Self::Screenshots,
            "󰕧" => return Self::Videos,
            "󰝚" => return Self::Music,
            "󰲋" => return Self::Projects,
            "󰟀" => return Self::Desktop,
            _ => {}
        }
        Self::from_dir(path)
    }

    pub fn from_device(is_network: bool, removable: bool, device_path: &str) -> Self {
        if is_network {
            Self::Network
        } else if removable {
            Self::Usb
        } else if device_path.contains("nvme") {
            Self::Drive
        } else {
            Self::DriveDisk
        }
    }

    pub fn classic_glyph(self) -> &'static str {
        match self {
            Self::Folder => "󰉋",
            Self::FolderLink => "󰉒",
            Self::NewFolder => "󰉗",
            Self::File | Self::NewFile => "󰈔",
            Self::FileText | Self::Documents => "󰈙",
            Self::FileMarkdown => "",
            Self::FileCode => "",
            Self::FileRust => "",
            Self::FilePython => "",
            Self::FileWeb => "󰗀",
            Self::FileConfig => "",
            Self::FileScript | Self::Terminal => "",
            Self::FilePdf => "󰈦",
            Self::FileImage => "󰋩",
            Self::FileVideo | Self::Videos => "󰕧",
            Self::FileAudio | Self::Music => "󰝚",
            Self::FileArchive | Self::Compress => "󰀼",
            Self::FileDisc => "󰗮",
            Self::FilePackage => "󰏗",
            Self::FileWindows => "󰖳",
            Self::FileFont => "󰛖",
            Self::FileDatabase | Self::DriveDisk => "󰆼",
            Self::FileLock => "󰌾",
            Self::FileLink => "󰌹",
            Self::FileExec => "󰆍",
            Self::Home => "󰋜",
            Self::Recent => "󰋚",
            Self::Trash | Self::TrashFull => "󰩹",
            Self::Downloads => "󰇚",
            Self::Pictures => "󰉏",
            Self::Screenshots => "󰹑",
            Self::Projects => "󰲋",
            Self::Desktop => "󰟀",
            Self::Star => "󰓎",
            Self::StarOutline => "☆",
            Self::Back => "󰁍",
            Self::Forward => "󰁔",
            Self::Up => "󰁝",
            Self::ChevronRight => "▸",
            Self::ChevronDown => "▾",
            Self::Split => "󰯌",
            Self::Preview => "󰈈",
            Self::Hidden => "󰘓",
            Self::Theme => "◐",
            Self::ViewDetails => "󰉻",
            Self::ViewCompact => "󰍜",
            Self::ViewGrid => "󰋁",
            Self::ViewGallery => "▧",
            Self::Search => "󰍉",
            Self::Filter => "󰈲",
            Self::Plus => "+",
            Self::Close => "✕",
            Self::Refresh => "↻",
            Self::Open => "󰏌",
            Self::Copy => "󰆏",
            Self::Cut => "󰆐",
            Self::Paste => "󰆒",
            Self::Duplicate => "󰆑",
            Self::CopyPath => "󰅍",
            Self::Rename => "󰑕",
            Self::BatchRename => "󰗧",
            Self::Extract => "󰿺",
            Self::DeletePermanent => "󰆴",
            Self::Info => "󰋼",
            Self::Edit => "✎",
            Self::Wine => "♢",
            Self::Move => "↪",
            Self::Drag => "↕",
            Self::Drive => "󰋊",
            Self::Usb => "󱊟",
            Self::Network => "󰣀",
            Self::Eject => "⏏",
        }
    }

    fn is_symbolic_ui(self) -> bool {
        matches!(
            self,
            Self::Back
                | Self::Forward
                | Self::Up
                | Self::ChevronRight
                | Self::ChevronDown
                | Self::Split
                | Self::Preview
                | Self::Hidden
                | Self::Theme
                | Self::ViewDetails
                | Self::ViewCompact
                | Self::ViewGrid
                | Self::ViewGallery
                | Self::Search
                | Self::Filter
                | Self::Terminal
                | Self::Plus
                | Self::Close
                | Self::Refresh
                | Self::Open
                | Self::Copy
                | Self::Cut
                | Self::Paste
                | Self::Duplicate
                | Self::CopyPath
                | Self::Rename
                | Self::BatchRename
                | Self::Extract
                | Self::Compress
                | Self::NewFile
                | Self::NewFolder
                | Self::DeletePermanent
                | Self::Info
                | Self::Edit
                | Self::Wine
                | Self::Move
                | Self::Drag
                | Self::Eject
                | Self::Star
                | Self::StarOutline
        )
    }
}

/// Renders an icon using its semantic colors from `Palette` and `p.icon_style`.
pub fn icon(kind: Icon, size_px: f32, p: Palette) -> AnyElement {
    let default_tint = default_tint_for(kind, p);
    render_icon_inner(kind, size_px, default_tint, false, None, p)
}

/// Renders an icon with an explicit foreground `tint` (for toolbar toggles, active pills,
/// disabled nav controls, context menu rows, and drag badges).
pub fn icon_tinted(kind: Icon, size_px: f32, tint: Rgba, p: Palette) -> AnyElement {
    render_icon_inner(kind, size_px, tint, true, None, p)
}

/// Renders a file or folder icon from a `FileEntry`, preserving its exact Nerd Font glyph in Classic mode.
pub fn file_icon(entry: &FileEntry, size_px: f32, p: Palette) -> AnyElement {
    let kind = if entry.is_dir {
        if entry.is_symlink {
            Icon::FolderLink
        } else {
            Icon::from_name(&entry.name)
        }
    } else {
        Icon::from_file(&entry.name, false, entry.is_symlink, entry.mode)
    };
    let tint = if entry.is_dir {
        p.accent
    } else if entry.mode & 0o111 != 0 {
        p.ok
    } else {
        default_tint_for(kind, p)
    };
    render_icon_inner(kind, size_px, tint, false, Some(entry.icon), p)
}

/// Renders a file or folder icon from raw metadata (Trash, Recent, Directory Preview samples).
pub fn file_icon_by_name(
    name: &str,
    is_dir: bool,
    is_symlink: bool,
    mode: u32,
    classic_glyph: &'static str,
    size_px: f32,
    p: Palette,
) -> AnyElement {
    let kind = if is_dir {
        if is_symlink {
            Icon::FolderLink
        } else {
            Icon::from_name(name)
        }
    } else {
        Icon::from_file(name, false, is_symlink, mode)
    };
    let tint = if is_dir {
        p.accent
    } else if mode & 0o111 != 0 {
        p.ok
    } else {
        default_tint_for(kind, p)
    };
    render_icon_inner(kind, size_px, tint, false, Some(classic_glyph), p)
}

fn default_tint_for(kind: Icon, p: Palette) -> Rgba {
    match kind {
        Icon::Folder
        | Icon::FolderLink
        | Icon::Home
        | Icon::Downloads
        | Icon::Documents
        | Icon::Pictures
        | Icon::Screenshots
        | Icon::Videos
        | Icon::Music
        | Icon::Projects
        | Icon::Desktop
        | Icon::Drive
        | Icon::DriveDisk
        | Icon::Usb
        | Icon::Network => p.accent,
        Icon::FilePdf | Icon::DeletePermanent => p.danger,
        Icon::FileExec | Icon::FileScript | Icon::FilePython => p.ok,
        Icon::FileArchive
        | Icon::Compress
        | Icon::Extract
        | Icon::FileRust
        | Icon::FilePackage
        | Icon::Star => p.warn,
        Icon::FileImage | Icon::FileVideo | Icon::FileAudio | Icon::FileCode | Icon::FileWeb => {
            p.accent_soft
        }
        _ => p.text_muted,
    }
}

fn render_icon_inner(
    kind: Icon,
    size_px: f32,
    tint: Rgba,
    explicit_tint: bool,
    classic_override: Option<&'static str>,
    p: Palette,
) -> AnyElement {
    match IconStyle::from_u8(p.icon_style) {
        IconStyle::Classic => render_classic(kind, size_px, tint, classic_override, p),
        style => canvas(
            |_, _, _| (),
            move |bounds, _, window, _| match style {
                IconStyle::Harmonia => paint_harmonia(kind, bounds, tint, explicit_tint, p, window),
                IconStyle::Minimal => paint_minimal(kind, bounds, tint, explicit_tint, p, window),
                IconStyle::RetroPixel => {
                    paint_retro_pixel(kind, bounds, tint, explicit_tint, p, window)
                }
                IconStyle::Classic => {}
            },
        )
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .into_any_element(),
    }
}

fn render_classic(
    kind: Icon,
    size_px: f32,
    tint: Rgba,
    classic_override: Option<&'static str>,
    p: Palette,
) -> AnyElement {
    if kind == Icon::Folder && classic_override.is_none_or(|g| g == "󰉋") && size_px >= 15.0 {
        return div()
            .w(px(size_px))
            .h(px(size_px))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(folder_mark(p, size_px))
            .into_any_element();
    }
    let glyph = classic_override.unwrap_or_else(|| kind.classic_glyph());
    let font_px = (size_px * 0.88).max(10.0);
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font_px))
        .line_height(px(size_px))
        .text_color(tint)
        .child(glyph)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Color utilities & 16x16 vector drawing helper
// ---------------------------------------------------------------------------

#[inline]
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

#[inline]
fn with_alpha(mut c: Rgba, a: f32) -> Rgba {
    c.a = a;
    c
}

struct Painter<'a> {
    ox: f32,
    oy: f32,
    s: f32,
    window: &'a mut Window,
}

impl<'a> Painter<'a> {
    fn new(bounds: Bounds<Pixels>, window: &'a mut Window) -> Self {
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        let side = w.min(h);
        let ox = f32::from(bounds.origin.x) + (w - side) * 0.5;
        let oy = f32::from(bounds.origin.y) + (h - side) * 0.5;
        Self {
            ox,
            oy,
            s: side / 16.0,
            window,
        }
    }

    #[inline]
    fn pt(&self, x: f32, y: f32) -> Point<Pixels> {
        point(px(self.ox + x * self.s), px(self.oy + y * self.s))
    }

    #[inline]
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: self.pt(x, y),
            size: size(px(w * self.s), px(h * self.s)),
        }
    }

    fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, bg: Rgba) {
        self.window.paint_quad(quad(
            self.rect(x, y, w, h),
            px(r * self.s),
            bg,
            px(0.0),
            transparent_black(),
            BorderStyle::Solid,
        ));
    }

    fn rrect_box(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        bg: Rgba,
        bw: f32,
        border: Rgba,
    ) {
        self.window.paint_quad(quad(
            self.rect(x, y, w, h),
            px(r * self.s),
            bg,
            px((bw * self.s).max(1.0)),
            border,
            BorderStyle::Solid,
        ));
    }

    fn rrect_stroke(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, bw: f32, border: Rgba) {
        self.window.paint_quad(quad(
            self.rect(x, y, w, h),
            px(r * self.s),
            transparent_black(),
            px((bw * self.s).max(1.0)),
            border,
            BorderStyle::Solid,
        ));
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, bg: Rgba) {
        self.rrect(cx - r, cy - r, r * 2.0, r * 2.0, r, bg);
    }

    fn circle_stroke(&mut self, cx: f32, cy: f32, r: f32, bw: f32, border: Rgba) {
        self.rrect_stroke(cx - r, cy - r, r * 2.0, r * 2.0, r, bw, border);
    }

    fn circle_box(&mut self, cx: f32, cy: f32, r: f32, bg: Rgba, bw: f32, border: Rgba) {
        self.rrect_box(cx - r, cy - r, r * 2.0, r * 2.0, r, bg, bw, border);
    }

    fn stroke_opts(&self, w: f32) -> PathStyle {
        PathStyle::Stroke(StrokeOptions {
            line_width: (w * self.s).max(1.0),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            miter_limit: 4.0,
        })
    }

    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, color: Rgba) {
        let mut pb = PathBuilder::fill().with_style(self.stroke_opts(w));
        pb.move_to(self.pt(x1, y1));
        pb.line_to(self.pt(x2, y2));
        if let Ok(path) = pb.build() {
            self.window.paint_path(path, color);
        }
    }

    fn polyline(&mut self, pts: &[(f32, f32)], closed: bool, w: f32, color: Rgba) {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::fill().with_style(self.stroke_opts(w));
        pb.move_to(self.pt(pts[0].0, pts[0].1));
        for &(x, y) in &pts[1..] {
            pb.line_to(self.pt(x, y));
        }
        if closed {
            pb.close();
        }
        if let Ok(path) = pb.build() {
            self.window.paint_path(path, color);
        }
    }

    fn polygon(&mut self, pts: &[(f32, f32)], color: Rgba) {
        if pts.len() < 3 {
            return;
        }
        let mut pb = PathBuilder::fill();
        pb.move_to(self.pt(pts[0].0, pts[0].1));
        for &(x, y) in &pts[1..] {
            pb.line_to(self.pt(x, y));
        }
        pb.close();
        if let Ok(path) = pb.build() {
            self.window.paint_path(path, color);
        }
    }
}

// ===========================================================================
// STYLE 0: HARMONIA (Default) — Layered tactile vector icons
// ===========================================================================

fn paint_harmonia(
    kind: Icon,
    bounds: Bounds<Pixels>,
    tint: Rgba,
    explicit_tint: bool,
    p: Palette,
    window: &mut Window,
) {
    let mut g = Painter::new(bounds, window);
    let ui_ink = if explicit_tint { tint } else { p.text_muted };
    let soft_fill = with_alpha(ui_ink, 0.16);
    let accent_ink = if explicit_tint { tint } else { p.accent };
    let paper_bg = mix(p.surface_alt, p.text, 0.06);
    let paper_border = mix(p.border, p.text_muted, 0.25);

    match kind {
        // ---- Folders ----
        Icon::Folder => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.polygon(
                &[
                    (8., 7.7),
                    (8.8, 9.5),
                    (10.7, 10.3),
                    (8.8, 11.1),
                    (8., 12.9),
                    (7.2, 11.1),
                    (5.3, 10.3),
                    (7.2, 9.5),
                ],
                with_alpha(p.accent_fg, 0.83),
            );
        }
        Icon::FolderLink => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            // Contrasting shortcut arrow badge
            g.polyline(&[(8.8, 11.2), (11.8, 8.2)], false, 1.35, p.accent_fg);
            g.polyline(
                &[(9.6, 8.2), (11.8, 8.2), (11.8, 10.4)],
                false,
                1.35,
                p.accent_fg,
            );
        }
        Icon::NewFolder => {
            let main = if explicit_tint { tint } else { p.accent };
            let back = with_alpha(main, 0.55);
            let fg = if explicit_tint && tint == p.accent_fg {
                p.accent
            } else {
                p.accent_fg
            };
            harmonia_folder_base(&mut g, main, back, fg);
            g.line(8.0, 7.6, 8.0, 12.2, 1.5, fg);
            g.line(5.7, 9.9, 10.3, 9.9, 1.5, fg);
        }

        // ---- Favorites / Places ----
        Icon::Home => {
            // Cozy layered roof + house body + contrasting door
            g.polygon(&[(8.0, 2.0), (14.4, 7.5), (1.6, 7.5)], p.accent_soft);
            g.rrect(3.4, 7.0, 9.2, 6.8, 1.4, p.accent);
            g.rrect(6.5, 9.6, 3.0, 4.2, 0.8, p.accent_fg);
        }
        Icon::Recent => {
            g.circle_box(8.0, 8.0, 6.0, with_alpha(accent_ink, 0.16), 1.4, accent_ink);
            g.polyline(
                &[(8.0, 4.8), (8.0, 8.2), (10.6, 9.7)],
                false,
                1.45,
                accent_ink,
            );
            g.circle(8.0, 8.2, 0.85, accent_ink);
        }
        Icon::Trash | Icon::TrashFull => {
            let body_c = if explicit_tint { tint } else { p.text_muted };
            let lid_c = if kind == Icon::TrashFull {
                p.accent
            } else {
                body_c
            };
            if kind == Icon::TrashFull {
                // Crumpled paper peek
                g.polygon(&[(5.5, 4.6), (8.5, 2.2), (11.2, 4.6)], p.warn);
            }
            g.rrect(6.0, 2.2, 4.0, 1.3, 0.6, lid_c);
            g.rrect(2.6, 3.6, 10.8, 1.5, 0.75, lid_c);
            g.rrect_box(
                3.8,
                5.4,
                8.4,
                8.6,
                1.5,
                with_alpha(body_c, 0.18),
                1.3,
                body_c,
            );
            g.line(6.4, 7.4, 6.4, 12.0, 1.15, body_c);
            g.line(8.0, 7.4, 8.0, 12.0, 1.15, body_c);
            g.line(9.6, 7.4, 9.6, 12.0, 1.15, body_c);
        }
        Icon::Downloads => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.line(8.0, 7.0, 8.0, 11.4, 1.45, p.accent_fg);
            g.polyline(
                &[(5.8, 9.6), (8.0, 11.8), (10.2, 9.6)],
                false,
                1.45,
                p.accent_fg,
            );
        }
        Icon::Documents => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.line(5.2, 8.4, 10.8, 8.4, 1.25, p.accent_fg);
            g.line(5.2, 10.7, 9.2, 10.7, 1.25, p.accent_fg);
        }
        Icon::Pictures => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.polygon(&[(4.6, 12.2), (7.2, 8.8), (9.4, 12.2)], p.accent_fg);
            g.polygon(
                &[(7.8, 12.2), (9.9, 9.8), (11.8, 12.2)],
                with_alpha(p.accent_fg, 0.72),
            );
            g.circle(10.6, 8.0, 1.0, p.accent_fg);
        }
        Icon::Screenshots => {
            g.rrect_box(
                2.0,
                3.2,
                12.0,
                9.6,
                2.2,
                with_alpha(p.accent, 0.2),
                1.35,
                p.accent,
            );
            g.circle_box(8.0, 8.2, 2.5, p.accent, 1.0, p.accent_fg);
            g.rrect(5.4, 2.0, 5.2, 1.5, 0.7, p.accent_soft);
        }
        Icon::Videos => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.polygon(&[(6.5, 7.6), (10.8, 9.9), (6.5, 12.2)], p.accent_fg);
        }
        Icon::Music => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.polyline(
                &[(6.8, 11.4), (6.8, 7.8), (10.6, 7.2), (10.6, 10.8)],
                false,
                1.25,
                p.accent_fg,
            );
            g.circle(6.0, 11.5, 1.15, p.accent_fg);
            g.circle(9.8, 11.0, 1.15, p.accent_fg);
        }
        Icon::Projects => {
            harmonia_folder_base(&mut g, p.accent, p.accent_soft, p.accent_fg);
            g.polyline(
                &[(6.6, 8.0), (4.6, 9.9), (6.6, 11.8)],
                false,
                1.35,
                p.accent_fg,
            );
            g.polyline(
                &[(9.4, 8.0), (11.4, 9.9), (9.4, 11.8)],
                false,
                1.35,
                p.accent_fg,
            );
        }
        Icon::Desktop => {
            g.rrect_box(2.0, 2.4, 12.0, 8.6, 1.8, p.accent, 1.0, p.accent_soft);
            g.rrect(3.5, 3.8, 9.0, 5.6, 0.9, p.accent_fg);
            g.rrect(6.2, 11.0, 3.6, 1.6, 0.4, p.accent_soft);
            g.rrect(4.5, 12.5, 7.0, 1.3, 0.65, p.accent);
        }
        Icon::Star => {
            let star_c = if explicit_tint { tint } else { p.warn };
            g.polygon(
                &[
                    (8.0, 1.8),
                    (9.9, 5.7),
                    (14.2, 6.3),
                    (11.1, 9.3),
                    (11.8, 13.6),
                    (8.0, 11.6),
                    (4.2, 13.6),
                    (4.9, 9.3),
                    (1.8, 6.3),
                    (6.1, 5.7),
                ],
                star_c,
            );
        }
        Icon::StarOutline => {
            g.polyline(
                &[
                    (8.0, 2.0),
                    (9.8, 5.7),
                    (14.0, 6.3),
                    (11.0, 9.2),
                    (11.7, 13.4),
                    (8.0, 11.4),
                    (4.3, 13.4),
                    (5.0, 9.2),
                    (2.0, 6.3),
                    (6.2, 5.7),
                ],
                true,
                1.35,
                ui_ink,
            );
        }

        // ---- Files ----
        Icon::File | Icon::NewFile => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.accent_soft);
            if kind == Icon::NewFile {
                g.line(8.0, 7.6, 8.0, 11.8, 1.4, accent_ink);
                g.line(5.9, 9.7, 10.1, 9.7, 1.4, accent_ink);
            } else {
                g.line(5.0, 8.2, 10.8, 8.2, 1.15, with_alpha(p.text_muted, 0.7));
                g.line(5.0, 10.6, 9.2, 10.6, 1.15, with_alpha(p.text_dim, 0.7));
            }
        }
        Icon::FileText => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.text_muted);
            g.line(5.0, 7.0, 10.8, 7.0, 1.15, p.text_muted);
            g.line(5.0, 9.4, 11.0, 9.4, 1.15, p.text_muted);
            g.line(5.0, 11.8, 8.6, 11.8, 1.15, p.accent);
        }
        Icon::FileMarkdown => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.accent);
            g.polyline(
                &[(4.8, 11.6), (4.8, 7.4), (7.2, 9.8), (9.6, 7.4), (9.6, 11.6)],
                false,
                1.3,
                p.accent,
            );
            g.line(11.3, 7.5, 11.3, 11.4, 1.2, p.accent_soft);
        }
        Icon::FileCode => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.accent_soft);
            g.polyline(
                &[(6.5, 7.4), (4.6, 9.6), (6.5, 11.8)],
                false,
                1.35,
                p.accent,
            );
            g.polyline(
                &[(9.5, 7.4), (11.4, 9.6), (9.5, 11.8)],
                false,
                1.35,
                p.accent,
            );
        }
        Icon::FileRust => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.warn);
            g.circle_stroke(8.0, 9.6, 2.3, 1.4, p.warn);
            for (dx, dy) in [
                (0.0, -3.2),
                (0.0, 3.2),
                (-3.2, 0.0),
                (3.2, 0.0),
                (-2.3, -2.3),
                (2.3, 2.3),
                (2.3, -2.3),
                (-2.3, 2.3),
            ] {
                g.circle(8.0 + dx, 9.6 + dy, 0.6, p.warn);
            }
        }
        Icon::FilePython => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.ok);
            g.rrect(5.2, 7.0, 4.0, 2.8, 1.2, p.accent);
            g.rrect(6.8, 9.4, 4.0, 2.8, 1.2, p.warn);
            g.circle(6.4, 8.0, 0.45, p.accent_fg);
            g.circle(9.6, 11.1, 0.45, p.accent_fg);
        }
        Icon::FileWeb => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.accent);
            g.circle_stroke(8.0, 9.6, 2.9, 1.2, p.accent);
            g.line(5.2, 9.6, 10.8, 9.6, 1.0, p.accent_soft);
            g.line(8.0, 6.8, 8.0, 12.4, 1.0, p.accent_soft);
        }
        Icon::FileConfig => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.text_muted);
            g.line(4.8, 8.0, 11.2, 8.0, 1.15, p.text_muted);
            g.circle(6.8, 8.0, 1.05, p.accent);
            g.line(4.8, 11.2, 11.2, 11.2, 1.15, p.text_muted);
            g.circle(9.6, 11.2, 1.05, p.accent_soft);
        }
        Icon::FileScript | Icon::FileExec => {
            let badge = if kind == Icon::FileExec {
                p.ok
            } else {
                p.accent
            };
            harmonia_doc_base(&mut g, paper_bg, paper_border, badge);
            g.polyline(&[(5.0, 7.6), (7.3, 9.5), (5.0, 11.4)], false, 1.4, badge);
            g.line(8.2, 11.3, 11.0, 11.3, 1.4, badge);
        }
        Icon::FilePdf => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.danger);
            g.rrect(3.6, 7.4, 8.8, 4.2, 1.0, p.danger);
            g.line(5.0, 9.5, 11.0, 9.5, 1.2, p.bg);
        }
        Icon::FileImage => {
            g.rrect_box(2.0, 2.6, 12.0, 10.8, 2.0, paper_bg, 1.2, paper_border);
            g.polygon(&[(3.2, 12.2), (6.5, 7.5), (9.6, 12.2)], p.accent);
            g.polygon(&[(7.6, 12.2), (10.4, 8.8), (12.8, 12.2)], p.accent_soft);
            g.circle(10.8, 5.4, 1.3, p.warn);
        }
        Icon::FileVideo => {
            g.rrect_box(1.8, 2.8, 12.4, 10.4, 2.0, paper_bg, 1.2, paper_border);
            g.rrect(1.8, 2.8, 12.4, 2.4, 1.2, with_alpha(p.accent, 0.25));
            g.polygon(&[(6.4, 6.4), (11.2, 9.0), (6.4, 11.6)], p.accent);
        }
        Icon::FileAudio => {
            g.rrect_box(2.2, 2.2, 11.6, 11.6, 2.4, paper_bg, 1.2, paper_border);
            g.polyline(
                &[(6.4, 10.8), (6.4, 5.2), (11.2, 4.4), (11.2, 9.8)],
                false,
                1.4,
                p.accent,
            );
            g.circle(5.5, 11.0, 1.4, p.accent);
            g.circle(10.3, 10.1, 1.4, p.accent_soft);
        }
        Icon::FileArchive | Icon::Compress => {
            let main = if explicit_tint { tint } else { p.warn };
            g.rrect_box(2.6, 2.0, 10.8, 12.0, 2.0, with_alpha(main, 0.16), 1.3, main);
            for (i, y) in [4.0, 6.0, 8.0, 10.0].into_iter().enumerate() {
                let x = if i % 2 == 0 { 6.6 } else { 8.0 };
                g.rrect(x, y, 1.5, 1.2, 0.3, main);
            }
            g.rrect(6.4, 11.6, 3.2, 1.6, 0.5, main);
        }
        Icon::FileDisc => {
            g.circle_box(
                8.0,
                8.0,
                6.0,
                with_alpha(p.accent_soft, 0.22),
                1.35,
                p.accent,
            );
            g.circle_box(8.0, 8.0, 2.1, p.bg, 1.15, p.accent_soft);
            g.circle(8.0, 8.0, 0.7, p.accent);
        }
        Icon::FilePackage => {
            g.rrect_box(
                2.4,
                3.2,
                11.2,
                10.2,
                1.8,
                with_alpha(p.warn, 0.2),
                1.3,
                p.warn,
            );
            g.line(2.8, 6.4, 13.2, 6.4, 1.25, p.warn);
            g.rrect(6.6, 3.4, 2.8, 4.6, 0.5, p.warn);
        }
        Icon::FileWindows => {
            let c = p.accent;
            let s = p.accent_soft;
            g.rrect(2.4, 2.4, 5.0, 5.0, 1.0, c);
            g.rrect(8.6, 2.4, 5.0, 5.0, 1.0, s);
            g.rrect(2.4, 8.6, 5.0, 5.0, 1.0, s);
            g.rrect(8.6, 8.6, 5.0, 5.0, 1.0, c);
        }
        Icon::FileFont => {
            harmonia_doc_base(&mut g, paper_bg, paper_border, p.accent_soft);
            g.polyline(
                &[(5.2, 12.0), (8.0, 6.4), (10.8, 12.0)],
                false,
                1.4,
                p.accent,
            );
            g.line(6.2, 10.2, 9.8, 10.2, 1.25, p.accent);
        }
        Icon::FileDatabase => {
            let c = p.accent;
            g.rrect_box(2.8, 2.4, 10.4, 3.2, 1.6, with_alpha(c, 0.25), 1.25, c);
            g.rrect_box(2.8, 6.4, 10.4, 3.2, 1.4, with_alpha(c, 0.16), 1.25, c);
            g.rrect_box(2.8, 10.4, 10.4, 3.2, 1.4, with_alpha(c, 0.16), 1.25, c);
        }
        Icon::FileLock => {
            g.rrect_stroke(5.0, 2.2, 6.0, 6.4, 3.0, 1.5, p.text_muted);
            g.rrect(3.2, 7.0, 9.6, 6.8, 1.8, p.warn);
            g.circle(8.0, 10.0, 1.05, p.accent_fg);
            g.line(8.0, 10.4, 8.0, 12.2, 1.2, p.accent_fg);
        }
        Icon::FileLink => {
            g.rrect_stroke(2.0, 5.6, 6.8, 4.8, 2.4, 1.45, p.accent);
            g.rrect_stroke(7.2, 5.6, 6.8, 4.8, 2.4, 1.45, p.accent_soft);
            g.line(6.2, 8.0, 9.8, 8.0, 1.4, p.accent);
        }

        // ---- Navigation & Chrome ----
        Icon::Back => {
            g.line(4.0, 8.0, 13.0, 8.0, 1.65, ui_ink);
            g.polyline(&[(8.0, 3.6), (3.4, 8.0), (8.0, 12.4)], false, 1.65, ui_ink);
        }
        Icon::Forward => {
            g.line(3.0, 8.0, 12.0, 8.0, 1.65, ui_ink);
            g.polyline(&[(8.0, 3.6), (12.6, 8.0), (8.0, 12.4)], false, 1.65, ui_ink);
        }
        Icon::Up => {
            g.line(8.0, 4.0, 8.0, 13.0, 1.65, ui_ink);
            g.polyline(&[(3.6, 8.0), (8.0, 3.4), (12.4, 8.0)], false, 1.65, ui_ink);
        }
        Icon::ChevronRight => {
            g.polyline(&[(6.0, 4.0), (10.5, 8.0), (6.0, 12.0)], false, 1.75, ui_ink);
        }
        Icon::ChevronDown => {
            g.polyline(&[(4.0, 6.0), (8.0, 10.5), (12.0, 6.0)], false, 1.75, ui_ink);
        }
        Icon::Split => {
            g.rrect_box(1.8, 2.8, 12.4, 10.4, 2.0, soft_fill, 1.35, ui_ink);
            g.rrect(2.4, 3.4, 5.2, 9.2, 1.3, with_alpha(ui_ink, 0.35));
            g.line(8.0, 3.0, 8.0, 13.0, 1.35, ui_ink);
        }
        Icon::Preview => {
            g.polyline(
                &[
                    (1.8, 8.0),
                    (5.0, 4.2),
                    (11.0, 4.2),
                    (14.2, 8.0),
                    (11.0, 11.8),
                    (5.0, 11.8),
                ],
                true,
                1.4,
                ui_ink,
            );
            g.circle(8.0, 8.0, 2.2, ui_ink);
            g.circle(8.6, 7.4, 0.65, p.bg);
        }
        Icon::Hidden => {
            g.polyline(
                &[
                    (2.0, 8.0),
                    (5.2, 4.5),
                    (10.8, 4.5),
                    (14.0, 8.0),
                    (10.8, 11.5),
                    (5.2, 11.5),
                ],
                true,
                1.3,
                with_alpha(ui_ink, 0.65),
            );
            g.circle(8.0, 8.0, 1.7, with_alpha(ui_ink, 0.55));
            g.line(2.6, 13.2, 13.4, 2.8, 1.65, ui_ink);
        }
        Icon::Theme => {
            g.circle_stroke(8.0, 8.0, 5.6, 1.4, ui_ink);
            g.polygon(
                &[
                    (8.0, 2.5),
                    (12.0, 4.2),
                    (13.5, 8.0),
                    (12.0, 11.8),
                    (8.0, 13.5),
                ],
                ui_ink,
            );
        }
        Icon::ViewDetails => {
            for y in [3.4, 7.2, 11.0] {
                g.rrect(2.2, y, 2.4, 2.0, 0.7, ui_ink);
                g.rrect(5.8, y + 0.3, 8.0, 1.4, 0.7, ui_ink);
            }
        }
        Icon::ViewCompact => {
            for y in [3.2, 6.2, 9.2, 12.2] {
                g.rrect(2.2, y, 11.6, 1.35, 0.65, ui_ink);
            }
        }
        Icon::ViewGrid => {
            for (x, y) in [(2.4, 2.4), (8.8, 2.4), (2.4, 8.8), (8.8, 8.8)] {
                g.rrect_box(x, y, 4.8, 4.8, 1.3, with_alpha(ui_ink, 0.25), 1.3, ui_ink);
            }
        }
        Icon::ViewGallery => {
            g.rrect_box(
                2.0,
                2.2,
                12.0,
                7.6,
                1.6,
                with_alpha(ui_ink, 0.22),
                1.3,
                ui_ink,
            );
            g.polygon(&[(3.6, 8.6), (6.4, 5.4), (9.0, 8.6)], ui_ink);
            g.rrect(2.2, 11.4, 3.2, 2.4, 0.8, with_alpha(ui_ink, 0.85));
            g.rrect(6.4, 11.4, 3.2, 2.4, 0.8, with_alpha(ui_ink, 0.55));
            g.rrect(10.6, 11.4, 3.2, 2.4, 0.8, with_alpha(ui_ink, 0.55));
        }
        Icon::Search => {
            g.circle_box(6.8, 6.8, 4.1, soft_fill, 1.5, ui_ink);
            g.line(10.0, 10.0, 13.6, 13.6, 1.85, ui_ink);
        }
        Icon::Filter => {
            g.polygon(
                &[
                    (2.2, 3.0),
                    (13.8, 3.0),
                    (9.4, 8.2),
                    (9.4, 13.0),
                    (6.6, 11.5),
                    (6.6, 8.2),
                ],
                ui_ink,
            );
        }
        Icon::Terminal => {
            g.rrect_box(1.8, 2.6, 12.4, 10.8, 2.2, soft_fill, 1.35, ui_ink);
            g.polyline(&[(4.5, 6.0), (7.1, 8.2), (4.5, 10.4)], false, 1.45, ui_ink);
            g.line(8.2, 10.4, 11.5, 10.4, 1.45, ui_ink);
        }
        Icon::Plus => {
            g.line(8.0, 3.2, 8.0, 12.8, 1.7, ui_ink);
            g.line(3.2, 8.0, 12.8, 8.0, 1.7, ui_ink);
        }
        Icon::Close => {
            g.line(4.0, 4.0, 12.0, 12.0, 1.75, ui_ink);
            g.line(12.0, 4.0, 4.0, 12.0, 1.75, ui_ink);
        }
        Icon::Refresh => {
            g.circle_stroke(8.0, 8.0, 4.6, 1.5, ui_ink);
            g.rrect(8.6, 2.2, 4.5, 4.5, 0.5, p.surface_alt);
            g.polygon(&[(11.2, 2.4), (13.4, 6.2), (9.0, 5.8)], ui_ink);
        }

        // ---- Actions & Drag ----
        Icon::Open => {
            g.rrect_box(2.2, 3.2, 10.2, 10.4, 2.0, soft_fill, 1.3, ui_ink);
            g.line(7.4, 8.6, 13.4, 2.6, 1.55, accent_ink);
            g.polyline(
                &[(9.4, 2.6), (13.4, 2.6), (13.4, 6.6)],
                false,
                1.55,
                accent_ink,
            );
        }
        Icon::Copy => {
            g.rrect_stroke(2.4, 2.4, 7.6, 9.2, 1.5, 1.3, with_alpha(ui_ink, 0.65));
            g.rrect_box(5.8, 4.6, 7.8, 9.2, 1.5, soft_fill, 1.4, ui_ink);
        }
        Icon::Cut => {
            g.circle_stroke(4.6, 11.8, 2.0, 1.35, ui_ink);
            g.circle_stroke(11.4, 11.8, 2.0, 1.35, ui_ink);
            g.line(5.8, 10.2, 11.6, 2.8, 1.45, ui_ink);
            g.line(10.2, 10.2, 4.4, 2.8, 1.45, ui_ink);
        }
        Icon::Paste => {
            g.rrect_box(3.0, 3.4, 10.0, 10.8, 1.8, soft_fill, 1.35, ui_ink);
            g.rrect(5.4, 1.8, 5.2, 2.6, 1.0, accent_ink);
            g.line(5.4, 8.0, 10.6, 8.0, 1.25, ui_ink);
            g.line(5.4, 10.6, 9.2, 10.6, 1.25, ui_ink);
        }
        Icon::Duplicate => {
            g.rrect_stroke(2.2, 2.4, 7.6, 9.0, 1.5, 1.25, with_alpha(ui_ink, 0.6));
            g.rrect_box(5.8, 4.6, 8.0, 9.2, 1.5, soft_fill, 1.35, ui_ink);
            g.line(9.8, 7.2, 9.8, 11.2, 1.3, accent_ink);
            g.line(7.8, 9.2, 11.8, 9.2, 1.3, accent_ink);
        }
        Icon::CopyPath => {
            g.rrect_box(2.0, 3.4, 12.0, 9.2, 2.0, soft_fill, 1.3, ui_ink);
            g.line(5.6, 10.6, 7.8, 5.4, 1.45, accent_ink);
            g.line(9.0, 10.6, 11.2, 5.4, 1.45, ui_ink);
        }
        Icon::Rename | Icon::Edit => {
            g.polyline(
                &[
                    (3.0, 13.0),
                    (4.2, 9.6),
                    (10.6, 3.2),
                    (12.8, 5.4),
                    (6.4, 11.8),
                ],
                true,
                1.35,
                ui_ink,
            );
            g.polygon(
                &[(9.8, 4.0), (11.2, 2.6), (13.4, 4.8), (12.0, 6.2)],
                accent_ink,
            );
        }
        Icon::BatchRename => {
            g.rrect_box(2.0, 2.8, 12.0, 4.2, 1.3, soft_fill, 1.25, ui_ink);
            g.rrect_box(2.0, 9.0, 12.0, 4.2, 1.3, soft_fill, 1.25, accent_ink);
            g.line(4.4, 4.9, 9.6, 4.9, 1.2, ui_ink);
            g.line(4.4, 11.1, 11.2, 11.1, 1.2, accent_ink);
        }
        Icon::Extract => {
            g.rrect_box(2.4, 7.6, 11.2, 6.2, 1.8, soft_fill, 1.35, ui_ink);
            g.line(8.0, 2.6, 8.0, 9.8, 1.5, accent_ink);
            g.polyline(
                &[(5.2, 5.4), (8.0, 2.4), (10.8, 5.4)],
                false,
                1.5,
                accent_ink,
            );
        }
        Icon::DeletePermanent => {
            let c = if explicit_tint { tint } else { p.danger };
            g.rrect_box(2.4, 2.4, 11.2, 11.2, 2.8, with_alpha(c, 0.18), 1.35, c);
            g.line(5.4, 5.4, 10.6, 10.6, 1.65, c);
            g.line(10.6, 5.4, 5.4, 10.6, 1.65, c);
        }
        Icon::Info => {
            g.circle_box(8.0, 8.0, 5.8, soft_fill, 1.4, ui_ink);
            g.circle(8.0, 5.2, 0.9, accent_ink);
            g.line(8.0, 7.6, 8.0, 11.4, 1.55, ui_ink);
        }
        Icon::Wine => {
            g.polygon(
                &[(8.0, 2.0), (13.4, 8.0), (8.0, 14.0), (2.6, 8.0)],
                soft_fill,
            );
            g.polyline(
                &[(8.0, 2.0), (13.4, 8.0), (8.0, 14.0), (2.6, 8.0)],
                true,
                1.4,
                ui_ink,
            );
            g.circle(8.0, 8.0, 1.5, accent_ink);
        }
        Icon::Move => {
            g.polyline(&[(3.0, 12.2), (3.0, 6.8), (12.4, 6.8)], false, 1.6, ui_ink);
            g.polyline(&[(9.4, 3.8), (12.6, 6.8), (9.4, 9.8)], false, 1.6, ui_ink);
        }
        Icon::Drag => {
            g.line(8.0, 2.8, 8.0, 13.2, 1.55, ui_ink);
            g.polyline(&[(5.0, 5.6), (8.0, 2.6), (11.0, 5.6)], false, 1.55, ui_ink);
            g.polyline(
                &[(5.0, 10.4), (8.0, 13.4), (11.0, 10.4)],
                false,
                1.55,
                ui_ink,
            );
        }

        // ---- Devices & Network ----
        Icon::Drive => {
            // NVMe / SSD sleek drive
            g.rrect_box(
                1.8,
                4.0,
                12.4,
                8.0,
                2.0,
                with_alpha(p.accent, 0.2),
                1.35,
                p.accent,
            );
            g.rrect(3.8, 6.4, 5.2, 3.2, 0.7, p.accent_soft);
            g.circle(11.6, 8.0, 1.15, p.ok);
        }
        Icon::DriveDisk => {
            g.rrect_box(
                2.2,
                2.2,
                11.6,
                11.6,
                2.2,
                with_alpha(p.accent_soft, 0.18),
                1.35,
                p.accent,
            );
            g.circle_stroke(8.0, 7.2, 3.0, 1.3, p.accent_soft);
            g.circle(8.0, 7.2, 1.0, p.accent);
            g.circle(11.4, 11.6, 0.9, p.ok);
            g.line(4.4, 11.6, 8.8, 11.6, 1.25, p.text_muted);
        }
        Icon::Usb => {
            g.rrect_box(5.0, 2.0, 6.0, 4.2, 0.9, paper_bg, 1.2, paper_border);
            g.rrect(6.4, 3.4, 1.0, 1.4, 0.3, p.text_dim);
            g.rrect(8.6, 3.4, 1.0, 1.4, 0.3, p.text_dim);
            g.rrect(3.8, 5.8, 8.4, 8.2, 2.0, p.accent);
            g.circle(8.0, 10.6, 1.15, p.accent_fg);
        }
        Icon::Network => {
            g.line(4.4, 11.0, 8.0, 4.4, 1.3, p.accent_soft);
            g.line(11.6, 11.0, 8.0, 4.4, 1.3, p.accent_soft);
            g.line(4.4, 11.0, 11.6, 11.0, 1.3, p.accent_soft);
            g.circle(8.0, 4.2, 2.1, p.accent);
            g.circle(4.2, 11.2, 1.9, p.accent_soft);
            g.circle(11.8, 11.2, 1.9, p.ok);
        }
        Icon::Eject => {
            g.polygon(&[(8.0, 3.0), (13.2, 9.2), (2.8, 9.2)], ui_ink);
            g.rrect(2.8, 11.0, 10.4, 2.0, 0.9, ui_ink);
        }
    }
}

fn harmonia_folder_base(g: &mut Painter<'_>, front: Rgba, back: Rgba, _fg: Rgba) {
    g.rrect(1.5, 2.6, 6.2, 4.2, 1.4, back);
    g.rrect(1.5, 4.4, 13.0, 9.4, 1.9, back);
    g.rrect(2.8, 5.0, 10.4, 5.2, 0.8, with_alpha(_fg, 0.55));
    g.rrect(2.8, 5.5, 10.4, 5.2, 0.8, gpui::rgba(0xfffcf0ed));
    g.rrect(0.9, 6.8, 14.2, 7.2, 1.65, front);
}

fn harmonia_doc_base(g: &mut Painter<'_>, bg: Rgba, border: Rgba, corner: Rgba) {
    g.rrect_box(2.8, 1.8, 10.4, 12.4, 1.7, bg, 1.2, border);
    // Dog-ear corner accent
    g.polygon(&[(9.2, 1.8), (13.2, 5.6), (9.2, 5.6)], corner);
}

// ===========================================================================
// STYLE 1: MINIMALISTA — Architectural thin-line wireframe
// ===========================================================================

fn paint_minimal(
    kind: Icon,
    bounds: Bounds<Pixels>,
    tint: Rgba,
    explicit_tint: bool,
    p: Palette,
    window: &mut Window,
) {
    let mut g = Painter::new(bounds, window);
    let sw = 1.25;
    let ink = if explicit_tint {
        tint
    } else if kind.is_symbolic_ui() {
        p.text_muted
    } else {
        match kind {
            Icon::Folder
            | Icon::FolderLink
            | Icon::Home
            | Icon::Downloads
            | Icon::Documents
            | Icon::Pictures
            | Icon::Screenshots
            | Icon::Videos
            | Icon::Music
            | Icon::Projects
            | Icon::Desktop
            | Icon::Drive
            | Icon::DriveDisk
            | Icon::Usb
            | Icon::Network => p.accent,
            Icon::FilePdf | Icon::DeletePermanent => p.danger,
            Icon::FileExec | Icon::FileScript => p.ok,
            Icon::FileArchive | Icon::FileRust | Icon::FilePackage | Icon::Star => p.warn,
            _ => p.text_muted,
        }
    };
    let sub = with_alpha(ink, 0.65);

    match kind {
        // ---- Folders (hollow wireframe silhouette) ----
        Icon::Folder => {
            minimal_folder_outline(&mut g, sw, ink);
        }
        Icon::FolderLink => {
            minimal_folder_outline(&mut g, sw, ink);
            g.line(7.2, 11.2, 10.8, 7.6, sw, ink);
            g.polyline(&[(8.4, 7.6), (10.8, 7.6), (10.8, 10.0)], false, sw, ink);
        }
        Icon::NewFolder => {
            minimal_folder_outline(&mut g, sw, ink);
            g.line(8.0, 7.6, 8.0, 11.6, sw, ink);
            g.line(6.0, 9.6, 10.0, 9.6, sw, ink);
        }
        Icon::Home => {
            g.polyline(&[(2.0, 7.6), (8.0, 2.4), (14.0, 7.6)], false, sw, ink);
            g.polyline(
                &[(3.8, 6.4), (3.8, 13.4), (12.2, 13.4), (12.2, 6.4)],
                false,
                sw,
                ink,
            );
            g.polyline(
                &[(6.6, 13.4), (6.6, 9.6), (9.4, 9.6), (9.4, 13.4)],
                false,
                sw,
                sub,
            );
        }
        Icon::Recent => {
            g.circle_stroke(8.0, 8.0, 5.8, sw, ink);
            g.polyline(&[(8.0, 4.6), (8.0, 8.2), (10.8, 9.8)], false, sw, ink);
        }
        Icon::Trash | Icon::TrashFull => {
            g.line(2.8, 4.2, 13.2, 4.2, sw, ink);
            g.polyline(
                &[(6.0, 4.2), (6.4, 2.4), (9.6, 2.4), (10.0, 4.2)],
                false,
                sw,
                ink,
            );
            g.polyline(
                &[(4.2, 4.4), (4.8, 13.4), (11.2, 13.4), (11.8, 4.4)],
                false,
                sw,
                ink,
            );
            g.line(6.8, 6.8, 6.8, 11.2, 1.0, sub);
            g.line(9.2, 6.8, 9.2, 11.2, 1.0, sub);
            if kind == Icon::TrashFull {
                g.circle(12.2, 3.0, 1.3, p.accent);
            }
        }
        Icon::Downloads => {
            g.line(8.0, 2.6, 8.0, 10.6, sw, ink);
            g.polyline(&[(5.0, 7.8), (8.0, 10.8), (11.0, 7.8)], false, sw, ink);
            g.polyline(
                &[(2.8, 11.2), (2.8, 13.4), (13.2, 13.4), (13.2, 11.2)],
                false,
                sw,
                ink,
            );
        }
        Icon::Documents => {
            minimal_doc_outline(&mut g, sw, ink);
            g.line(5.4, 7.6, 10.6, 7.6, 1.05, sub);
            g.line(5.4, 10.4, 9.4, 10.4, 1.05, sub);
        }
        Icon::Pictures | Icon::FileImage => {
            g.rrect_stroke(2.2, 2.8, 11.6, 10.4, 1.8, sw, ink);
            g.polyline(
                &[
                    (3.4, 11.6),
                    (6.6, 7.6),
                    (9.2, 10.4),
                    (10.8, 8.8),
                    (12.8, 11.6),
                ],
                false,
                1.1,
                sub,
            );
            g.circle_stroke(10.6, 5.6, 1.1, 1.0, ink);
        }
        Icon::Screenshots => {
            // Minimal viewfinder corners + center dot
            g.polyline(&[(2.6, 5.6), (2.6, 2.8), (5.4, 2.8)], false, sw, ink);
            g.polyline(&[(10.6, 2.8), (13.4, 2.8), (13.4, 5.6)], false, sw, ink);
            g.polyline(&[(2.6, 10.4), (2.6, 13.2), (5.4, 13.2)], false, sw, ink);
            g.polyline(&[(10.6, 13.2), (13.4, 13.2), (13.4, 10.4)], false, sw, ink);
            g.circle_stroke(8.0, 8.0, 2.0, sw, ink);
        }
        Icon::Videos | Icon::FileVideo => {
            g.rrect_stroke(2.0, 3.0, 12.0, 10.0, 1.8, sw, ink);
            g.polyline(&[(6.6, 5.8), (10.8, 8.0), (6.6, 10.2)], true, sw, ink);
        }
        Icon::Music | Icon::FileAudio => {
            g.polyline(
                &[(6.4, 11.2), (6.4, 4.2), (12.0, 3.2), (12.0, 10.0)],
                false,
                sw,
                ink,
            );
            g.circle_stroke(5.2, 11.4, 1.5, sw, ink);
            g.circle_stroke(10.8, 10.3, 1.5, sw, ink);
        }
        Icon::Projects | Icon::FileCode => {
            g.polyline(&[(5.8, 4.4), (2.2, 8.0), (5.8, 11.6)], false, sw, ink);
            g.polyline(&[(10.2, 4.4), (13.8, 8.0), (10.2, 11.6)], false, sw, ink);
            g.line(9.0, 3.6, 7.0, 12.4, 1.1, sub);
        }
        Icon::Desktop => {
            g.rrect_stroke(2.0, 2.6, 12.0, 8.2, 1.5, sw, ink);
            g.line(8.0, 10.8, 8.0, 13.2, sw, ink);
            g.line(5.0, 13.2, 11.0, 13.2, sw, ink);
        }
        Icon::Star | Icon::StarOutline => {
            g.polyline(
                &[
                    (8.0, 2.0),
                    (9.8, 5.8),
                    (14.0, 6.4),
                    (11.0, 9.2),
                    (11.7, 13.4),
                    (8.0, 11.4),
                    (4.3, 13.4),
                    (5.0, 9.2),
                    (2.0, 6.4),
                    (6.2, 5.8),
                ],
                true,
                sw,
                ink,
            );
            if kind == Icon::Star {
                g.circle(8.0, 8.2, 1.15, ink);
            }
        }

        // ---- Files (hollow architectural pages) ----
        Icon::File | Icon::NewFile => {
            minimal_doc_outline(&mut g, sw, ink);
            if kind == Icon::NewFile {
                g.line(8.0, 7.4, 8.0, 11.4, sw, ink);
                g.line(6.0, 9.4, 10.0, 9.4, sw, ink);
            }
        }
        Icon::FileText => {
            minimal_doc_outline(&mut g, sw, ink);
            g.line(5.4, 7.2, 10.6, 7.2, 1.0, sub);
            g.line(5.4, 9.4, 10.6, 9.4, 1.0, sub);
            g.line(5.4, 11.6, 8.6, 11.6, 1.0, sub);
        }
        Icon::FileMarkdown => {
            minimal_doc_outline(&mut g, sw, ink);
            g.polyline(
                &[
                    (5.2, 11.4),
                    (5.2, 7.8),
                    (7.6, 9.8),
                    (10.0, 7.8),
                    (10.0, 11.4),
                ],
                false,
                1.1,
                ink,
            );
        }
        Icon::FileRust => {
            g.circle_stroke(8.0, 8.0, 4.2, sw, ink);
            g.circle_stroke(8.0, 8.0, 1.6, 1.0, sub);
            for (x1, y1, x2, y2) in [
                (8.0, 2.0, 8.0, 3.6),
                (8.0, 12.4, 8.0, 14.0),
                (2.0, 8.0, 3.6, 8.0),
                (12.4, 8.0, 14.0, 8.0),
            ] {
                g.line(x1, y1, x2, y2, sw, ink);
            }
        }
        Icon::FilePython => {
            g.rrect_stroke(3.6, 2.6, 5.6, 5.0, 1.8, sw, ink);
            g.rrect_stroke(6.8, 8.4, 5.6, 5.0, 1.8, sw, sub);
        }
        Icon::FileWeb => {
            g.circle_stroke(8.0, 8.0, 5.6, sw, ink);
            g.line(2.6, 8.0, 13.4, 8.0, 1.0, sub);
            g.line(8.0, 2.6, 8.0, 13.4, 1.0, sub);
        }
        Icon::FileConfig => {
            g.line(2.4, 5.0, 13.6, 5.0, sw, sub);
            g.circle_stroke(6.0, 5.0, 1.6, sw, ink);
            g.line(2.4, 11.0, 13.6, 11.0, sw, sub);
            g.circle_stroke(10.0, 11.0, 1.6, sw, ink);
        }
        Icon::FileScript | Icon::FileExec | Icon::Terminal => {
            g.rrect_stroke(2.0, 2.8, 12.0, 10.4, 1.8, sw, ink);
            g.polyline(&[(4.6, 6.0), (7.2, 8.2), (4.6, 10.4)], false, sw, ink);
            g.line(8.4, 10.4, 11.4, 10.4, sw, ink);
        }
        Icon::FilePdf => {
            minimal_doc_outline(&mut g, sw, ink);
            g.rrect_stroke(4.8, 7.6, 6.4, 3.8, 0.8, 1.05, ink);
        }
        Icon::FileArchive | Icon::Compress => {
            g.rrect_stroke(2.8, 2.2, 10.4, 11.6, 1.6, sw, ink);
            g.line(8.0, 2.4, 8.0, 11.0, 1.0, sub);
            g.rrect_stroke(6.5, 10.2, 3.0, 2.4, 0.6, 1.0, ink);
        }
        Icon::FileDisc => {
            g.circle_stroke(8.0, 8.0, 5.8, sw, ink);
            g.circle_stroke(8.0, 8.0, 1.8, sw, ink);
        }
        Icon::FilePackage => {
            g.rrect_stroke(2.6, 3.4, 10.8, 9.8, 1.5, sw, ink);
            g.line(2.8, 6.4, 13.2, 6.4, 1.0, sub);
            g.line(8.0, 3.6, 8.0, 9.0, 1.0, sub);
        }
        Icon::FileWindows => {
            g.rrect_stroke(2.4, 2.4, 4.8, 4.8, 0.8, sw, ink);
            g.rrect_stroke(8.8, 2.4, 4.8, 4.8, 0.8, sw, ink);
            g.rrect_stroke(2.4, 8.8, 4.8, 4.8, 0.8, sw, ink);
            g.rrect_stroke(8.8, 8.8, 4.8, 4.8, 0.8, sw, ink);
        }
        Icon::FileFont => {
            g.polyline(&[(3.6, 13.2), (8.0, 2.8), (12.4, 13.2)], false, sw, ink);
            g.line(5.2, 9.8, 10.8, 9.8, sw, ink);
        }
        Icon::FileDatabase => {
            g.rrect_stroke(3.0, 2.4, 10.0, 3.2, 1.6, sw, ink);
            g.rrect_stroke(3.0, 6.4, 10.0, 3.2, 1.4, sw, sub);
            g.rrect_stroke(3.0, 10.4, 10.0, 3.2, 1.4, sw, ink);
        }
        Icon::FileLock => {
            g.rrect_stroke(5.2, 2.2, 5.6, 6.0, 2.8, sw, ink);
            g.rrect_stroke(3.4, 7.0, 9.2, 6.8, 1.6, sw, ink);
            g.line(8.0, 9.4, 8.0, 11.4, sw, ink);
        }
        Icon::FileLink => {
            g.rrect_stroke(2.0, 5.8, 6.6, 4.4, 2.2, sw, ink);
            g.rrect_stroke(7.4, 5.8, 6.6, 4.4, 2.2, sw, ink);
        }

        // ---- Navigation & Chrome ----
        Icon::Back => {
            g.line(3.6, 8.0, 13.2, 8.0, sw, ink);
            g.polyline(&[(7.6, 4.0), (3.6, 8.0), (7.6, 12.0)], false, sw, ink);
        }
        Icon::Forward => {
            g.line(2.8, 8.0, 12.4, 8.0, sw, ink);
            g.polyline(&[(8.4, 4.0), (12.4, 8.0), (8.4, 12.0)], false, sw, ink);
        }
        Icon::Up => {
            g.line(8.0, 3.6, 8.0, 13.2, sw, ink);
            g.polyline(&[(4.0, 7.6), (8.0, 3.6), (12.0, 7.6)], false, sw, ink);
        }
        Icon::ChevronRight => {
            g.polyline(&[(6.0, 4.2), (10.2, 8.0), (6.0, 11.8)], false, sw, ink);
        }
        Icon::ChevronDown => {
            g.polyline(&[(4.2, 6.0), (8.0, 10.2), (11.8, 6.0)], false, sw, ink);
        }
        Icon::Split => {
            g.rrect_stroke(2.0, 3.0, 12.0, 10.0, 1.6, sw, ink);
            g.line(8.0, 3.2, 8.0, 12.8, sw, ink);
        }
        Icon::Preview => {
            g.polyline(
                &[
                    (1.8, 8.0),
                    (5.0, 4.4),
                    (11.0, 4.4),
                    (14.2, 8.0),
                    (11.0, 11.6),
                    (5.0, 11.6),
                ],
                true,
                sw,
                ink,
            );
            g.circle_stroke(8.0, 8.0, 2.0, sw, ink);
        }
        Icon::Hidden => {
            g.polyline(
                &[(2.2, 8.0), (5.4, 4.8), (10.6, 4.8), (13.8, 8.0)],
                false,
                sw,
                sub,
            );
            g.line(2.8, 13.0, 13.2, 3.0, sw, ink);
        }
        Icon::Theme => {
            g.circle_stroke(8.0, 8.0, 5.4, sw, ink);
            g.line(8.0, 2.8, 8.0, 13.2, sw, ink);
        }
        Icon::ViewDetails => {
            for y in [4.2, 8.0, 11.8] {
                g.circle(3.2, y, 0.8, ink);
                g.line(5.8, y, 13.4, y, sw, ink);
            }
        }
        Icon::ViewCompact => {
            for y in [3.6, 6.5, 9.5, 12.4] {
                g.line(2.6, y, 13.4, y, sw, ink);
            }
        }
        Icon::ViewGrid => {
            for (x, y) in [(2.4, 2.4), (9.0, 2.4), (2.4, 9.0), (9.0, 9.0)] {
                g.rrect_stroke(x, y, 4.6, 4.6, 1.0, sw, ink);
            }
        }
        Icon::ViewGallery => {
            g.rrect_stroke(2.2, 2.4, 11.6, 7.2, 1.3, sw, ink);
            g.line(2.4, 12.2, 5.0, 12.2, sw, ink);
            g.line(6.6, 12.2, 9.4, 12.2, sw, sub);
            g.line(11.0, 12.2, 13.6, 12.2, sw, sub);
        }
        Icon::Search => {
            g.circle_stroke(6.8, 6.8, 4.0, sw, ink);
            g.line(9.8, 9.8, 13.4, 13.4, sw, ink);
        }
        Icon::Filter => {
            g.polyline(
                &[
                    (2.4, 3.2),
                    (13.6, 3.2),
                    (9.2, 8.2),
                    (9.2, 12.8),
                    (6.8, 11.4),
                    (6.8, 8.2),
                ],
                true,
                sw,
                ink,
            );
        }
        Icon::Plus => {
            g.line(8.0, 3.4, 8.0, 12.6, sw, ink);
            g.line(3.4, 8.0, 12.6, 8.0, sw, ink);
        }
        Icon::Close => {
            g.line(4.2, 4.2, 11.8, 11.8, sw, ink);
            g.line(11.8, 4.2, 4.2, 11.8, sw, ink);
        }
        Icon::Refresh => {
            g.polyline(
                &[
                    (12.2, 5.4),
                    (10.6, 3.4),
                    (6.8, 3.2),
                    (3.6, 5.8),
                    (3.6, 10.2),
                    (6.8, 12.8),
                    (11.2, 12.0),
                ],
                false,
                sw,
                ink,
            );
            g.polyline(&[(9.8, 5.4), (12.4, 5.6), (12.4, 3.0)], false, sw, ink);
        }

        // ---- Actions & Drag ----
        Icon::Open => {
            g.polyline(
                &[
                    (9.0, 3.0),
                    (3.0, 3.0),
                    (3.0, 13.0),
                    (13.0, 13.0),
                    (13.0, 7.0),
                ],
                false,
                sw,
                sub,
            );
            g.line(7.4, 8.6, 13.2, 2.8, sw, ink);
            g.polyline(&[(9.8, 2.8), (13.2, 2.8), (13.2, 6.2)], false, sw, ink);
        }
        Icon::Copy => {
            g.rrect_stroke(2.4, 2.4, 7.4, 9.0, 1.3, sw, sub);
            g.rrect_stroke(6.0, 4.6, 7.6, 9.0, 1.3, sw, ink);
        }
        Icon::Cut => {
            g.circle_stroke(4.6, 11.8, 1.8, sw, ink);
            g.circle_stroke(11.4, 11.8, 1.8, sw, ink);
            g.line(5.8, 10.2, 11.4, 3.0, sw, ink);
            g.line(10.2, 10.2, 4.6, 3.0, sw, ink);
        }
        Icon::Paste => {
            g.rrect_stroke(3.2, 3.4, 9.6, 10.6, 1.5, sw, ink);
            g.rrect_stroke(5.6, 2.0, 4.8, 2.4, 0.8, sw, ink);
        }
        Icon::Duplicate => {
            g.rrect_stroke(2.4, 2.4, 7.4, 8.8, 1.3, sw, sub);
            g.rrect_stroke(6.0, 4.8, 7.6, 8.8, 1.3, sw, ink);
            g.line(9.8, 7.6, 9.8, 10.8, 1.05, ink);
            g.line(8.2, 9.2, 11.4, 9.2, 1.05, ink);
        }
        Icon::CopyPath => {
            g.line(5.8, 12.2, 8.4, 3.8, sw, ink);
            g.line(9.0, 12.2, 11.6, 3.8, sw, sub);
            g.line(3.2, 10.8, 4.8, 10.8, sw, ink);
        }
        Icon::Rename | Icon::Edit => {
            g.polyline(
                &[
                    (3.0, 13.0),
                    (4.2, 9.6),
                    (10.8, 3.0),
                    (13.0, 5.2),
                    (6.4, 11.8),
                ],
                true,
                sw,
                ink,
            );
        }
        Icon::BatchRename => {
            g.rrect_stroke(2.2, 3.0, 11.6, 4.0, 1.1, sw, sub);
            g.rrect_stroke(2.2, 9.0, 11.6, 4.0, 1.1, sw, ink);
        }
        Icon::Extract => {
            g.polyline(
                &[(2.8, 9.4), (2.8, 13.2), (13.2, 13.2), (13.2, 9.4)],
                false,
                sw,
                ink,
            );
            g.line(8.0, 2.8, 8.0, 10.2, sw, ink);
            g.polyline(&[(5.2, 5.6), (8.0, 2.8), (10.8, 5.6)], false, sw, ink);
        }
        Icon::DeletePermanent => {
            g.circle_stroke(8.0, 8.0, 5.6, sw, ink);
            g.line(5.4, 5.4, 10.6, 10.6, sw, ink);
            g.line(10.6, 5.4, 5.4, 10.6, sw, ink);
        }
        Icon::Info => {
            g.circle_stroke(8.0, 8.0, 5.6, sw, ink);
            g.circle(8.0, 5.3, 0.75, ink);
            g.line(8.0, 7.6, 8.0, 11.2, sw, ink);
        }
        Icon::Wine => {
            g.polyline(
                &[(8.0, 2.2), (13.2, 8.0), (8.0, 13.8), (2.8, 8.0)],
                true,
                sw,
                ink,
            );
        }
        Icon::Move => {
            g.polyline(&[(3.2, 12.0), (3.2, 6.8), (12.4, 6.8)], false, sw, ink);
            g.polyline(&[(9.4, 4.0), (12.4, 6.8), (9.4, 9.6)], false, sw, ink);
        }
        Icon::Drag => {
            g.line(8.0, 2.8, 8.0, 13.2, sw, ink);
            g.polyline(&[(5.2, 5.6), (8.0, 2.8), (10.8, 5.6)], false, sw, ink);
            g.polyline(&[(5.2, 10.4), (8.0, 13.2), (10.8, 10.4)], false, sw, ink);
        }

        // ---- Devices ----
        Icon::Drive => {
            g.rrect_stroke(2.0, 4.2, 12.0, 7.6, 1.8, sw, ink);
            g.circle(11.4, 8.0, 0.9, ink);
            g.line(4.4, 8.0, 8.4, 8.0, sw, sub);
        }
        Icon::DriveDisk => {
            g.rrect_stroke(2.4, 2.4, 11.2, 11.2, 1.8, sw, ink);
            g.circle_stroke(8.0, 7.4, 2.6, 1.1, sub);
            g.circle(11.2, 11.4, 0.8, ink);
        }
        Icon::Usb => {
            g.rrect_stroke(5.2, 2.2, 5.6, 3.6, 0.6, sw, sub);
            g.rrect_stroke(4.0, 5.8, 8.0, 8.0, 1.6, sw, ink);
            g.circle(8.0, 10.2, 0.9, ink);
        }
        Icon::Network => {
            g.line(4.6, 10.8, 8.0, 4.8, 1.0, sub);
            g.line(11.4, 10.8, 8.0, 4.8, 1.0, sub);
            g.line(4.6, 10.8, 11.4, 10.8, 1.0, sub);
            g.circle_stroke(8.0, 4.2, 1.7, sw, ink);
            g.circle_stroke(4.2, 11.2, 1.7, sw, ink);
            g.circle_stroke(11.8, 11.2, 1.7, sw, ink);
        }
        Icon::Eject => {
            g.polyline(&[(8.0, 3.2), (12.8, 9.0), (3.2, 9.0)], true, sw, ink);
            g.line(3.2, 12.0, 12.8, 12.0, sw, ink);
        }
    }
}

fn minimal_folder_outline(g: &mut Painter<'_>, sw: f32, ink: Rgba) {
    g.polyline(
        &[
            (2.0, 4.4),
            (2.0, 3.4),
            (6.4, 3.4),
            (7.8, 5.0),
            (14.0, 5.0),
            (14.0, 13.0),
            (2.0, 13.0),
        ],
        true,
        sw,
        ink,
    );
}

fn minimal_doc_outline(g: &mut Painter<'_>, sw: f32, ink: Rgba) {
    g.polyline(
        &[
            (3.2, 2.0),
            (9.4, 2.0),
            (12.8, 5.4),
            (12.8, 14.0),
            (3.2, 14.0),
        ],
        true,
        sw,
        ink,
    );
    g.polyline(&[(9.4, 2.0), (9.4, 5.4), (12.8, 5.4)], false, sw * 0.9, ink);
}

// ===========================================================================
// STYLE 2: RETRÔ PIXEL — Authentic 12×12 crisp pixel-art sprites
// ===========================================================================

fn paint_retro_pixel(
    kind: Icon,
    bounds: Bounds<Pixels>,
    tint: Rgba,
    explicit_tint: bool,
    p: Palette,
    window: &mut Window,
) {
    let sprite = pixel_sprite(kind);
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let side = w.min(h);
    let ox = f32::from(bounds.origin.x) + (w - side) * 0.5;
    let oy = f32::from(bounds.origin.y) + (h - side) * 0.5;
    let step = side / 12.0;

    let paper = mix(p.surface_alt, p.text, 0.12);
    let ink = if explicit_tint { tint } else { p.text };
    let sym = kind.is_symbolic_ui();
    let border = if explicit_tint && sym {
        tint
    } else {
        mix(p.border, p.text, 0.25)
    };
    let primary = if explicit_tint && sym { tint } else { p.accent };
    let secondary = if explicit_tint && sym {
        with_alpha(tint, 0.6)
    } else {
        p.accent_soft
    };
    let highlight = if explicit_tint && sym && tint == p.accent_fg {
        p.accent
    } else {
        p.accent_fg
    };

    for (row_idx, row) in sprite.iter().enumerate() {
        let bytes = row.as_bytes();
        let y0 = (oy + row_idx as f32 * step).round();
        let y1 = (oy + (row_idx + 1) as f32 * step).round().max(y0 + 1.0);

        let mut col = 0;
        while col < bytes.len() {
            let ch = bytes[col];
            if ch == b'.' {
                col += 1;
                continue;
            }
            let start = col;
            while col < bytes.len() && bytes[col] == ch {
                col += 1;
            }
            let color = match ch {
                b'#' => border,
                b'A' => primary,
                b'S' => secondary,
                b'F' => highlight,
                b'B' => paper,
                b'M' => {
                    if explicit_tint && sym {
                        with_alpha(tint, 0.72)
                    } else {
                        p.text_muted
                    }
                }
                b'D' => p.text_dim,
                b'O' => {
                    if explicit_tint && sym && tint == p.accent_fg {
                        tint
                    } else {
                        p.ok
                    }
                }
                b'W' => {
                    if explicit_tint && sym && tint == p.accent_fg {
                        tint
                    } else {
                        p.warn
                    }
                }
                b'R' => {
                    if explicit_tint && sym && tint == p.accent_fg {
                        tint
                    } else {
                        p.danger
                    }
                }
                b'T' => ink,
                _ => continue,
            };
            let x0 = (ox + start as f32 * step).round();
            let x1 = (ox + col as f32 * step).round().max(x0 + 1.0);
            window.paint_quad(fill(
                Bounds {
                    origin: point(px(x0), px(y0)),
                    size: size(px(x1 - x0), px(y1 - y0)),
                },
                color,
            ));
        }
    }
}

fn pixel_sprite(kind: Icon) -> &'static [&'static str; 12] {
    match kind {
        // ---- Folders ----
        Icon::Folder => &[
            "............",
            ".#####......",
            "#SSSSS#.....",
            "#SSSSSSSS##.",
            "#AAAAAAAAAA#",
            "#AFAAAAAAAA#",
            "#AAAAAAAAAA#",
            "#AAAAAAAAAA#",
            "#AAAAASSSSS#",
            "#SSSSSSSSSS#",
            ".##########.",
            "............",
        ],
        Icon::FolderLink => &[
            "............",
            ".#####......",
            "#SSSSS#.....",
            "#SSSSSSSS##.",
            "#AAAAAAAAAA#",
            "#AAAAAFFFFA#",
            "#AAAAAAFFFA#",
            "#AAAAAFAAFA#",
            "#AAAAFAAAAA#",
            "#SSSSSSSSSS#",
            ".##########.",
            "............",
        ],
        Icon::NewFolder => &[
            "............",
            ".#####......",
            "#SSSSS#.....",
            "#SSSSSSSS##.",
            "#AAAAAAAAAA#",
            "#AAAAFFAAAA#",
            "#AAFFFFFFAA#",
            "#AAAAFFAAAA#",
            "#AAAAAAAAAA#",
            "#SSSSSSSSSS#",
            ".##########.",
            "............",
        ],

        // ---- Files ----
        Icon::File => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBSS#.",
            ".#BBBBBBBB#.",
            ".#BMMMMMMB#.",
            ".#BBBBBBBB#.",
            ".#BMMMMB.B#.",
            ".#BBBBBBBB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::NewFile => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBAA#.",
            ".#BBBBBBBB#.",
            ".#BBBAAABB#.",
            ".#BBAAAAAB#.",
            ".#BBBAAABB#.",
            ".#BBBBBBBB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::FileText | Icon::Documents => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBAA#.",
            ".#BTTTTTTB#.",
            ".#BBBBBBBB#.",
            ".#BMMMMMMB#.",
            ".#BBBBBBBB#.",
            ".#BAAAABBB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::FileMarkdown => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBAA#.",
            ".#BBBBBBBB#.",
            ".#BABBBBAB#.",
            ".#BAABBAAB#.",
            ".#BABAABAB#.",
            ".#BABBBBAB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::FileCode | Icon::Projects => &[
            "............",
            "....#..#....",
            "...##..##...",
            "..##....##..",
            ".##.A..A.##.",
            "##.AA..AA.##",
            ".##.A..A.##.",
            "..##....##..",
            "...##..##...",
            "....#..#....",
            "............",
            "............",
        ],
        Icon::FileRust => &[
            "....####....",
            "..##WWWW##..",
            ".#WW#WW#WW#.",
            "#WW#BBBB#WW#",
            "#WW#BWWB#WW#",
            "#WW#BWWB#WW#",
            "#WW#BBBB#WW#",
            ".#WW#WW#WW#.",
            "..##WWWW##..",
            "....####....",
            "............",
            "............",
        ],
        Icon::FilePython => &[
            "...#####....",
            "..#AAAAA#...",
            "..#AFAAA#...",
            "..#AAAAA#...",
            ".##AAAAA##..",
            "#AAAAAWWWW#.",
            "#AAAAWWWWWW#",
            ".##WWWWWW##.",
            "...#WWWWW#..",
            "...#WWWFW#..",
            "...#####....",
            "............",
        ],
        Icon::FileWeb => &[
            "...######...",
            ".##AA##AA##.",
            "#AA#AAAA#AA#",
            "#A#AA##AA#A#",
            "#AAAAAAAAAA#",
            "############",
            "#AAAAAAAAAA#",
            "#A#AA##AA#A#",
            "#AA#AAAA#AA#",
            ".##AA##AA##.",
            "...######...",
            "............",
        ],
        Icon::FileConfig => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBBB#.",
            ".#B##AA##B#.",
            ".#B##AA##B#.",
            ".#BBBBBBBB#.",
            ".#B####SSB#.",
            ".#B####SSB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::FileScript | Icon::FileExec | Icon::Terminal => &[
            ".##########.",
            "#BBBBBBBBBB#",
            "#B########B#",
            "#B#O######B#",
            "#B##O#####B#",
            "#B###O####B#",
            "#B##O#####B#",
            "#B#O##OOO#B#",
            "#B########B#",
            "#BBBBBBBBBB#",
            ".##########.",
            "............",
        ],
        Icon::FilePdf => &[
            "..######....",
            ".#BBBBBB#...",
            ".#BBBBBB##..",
            ".#BBBBBBRR#.",
            ".#BBBBBBBB#.",
            ".#RRRRRRRR#.",
            ".#RFRFRFFR#.",
            ".#RRRRRRRR#.",
            ".#BMMMMMMB#.",
            ".#BBBBBBBB#.",
            "..########..",
            "............",
        ],
        Icon::FileImage | Icon::Pictures => &[
            ".##########.",
            "#BBBBBBBBBB#",
            "#BBBBBBBWWB#",
            "#BBBBBBBWWB#",
            "#BBBABBBBBB#",
            "#BBAAABBBBB#",
            "#BAAAAABSSB#",
            "#AAAAAASSSB#",
            "#AAAAASSSSB#",
            "#SSSSSSSSSS#",
            ".##########.",
            "............",
        ],
        Icon::FileVideo | Icon::Videos => &[
            ".##########.",
            "#B#B#B#B#B##",
            "#BBBBBBBBBB#",
            "#BBBAABBBBB#",
            "#BBBAAAABBB#",
            "#BBBAAAAABB#",
            "#BBBAAAABBB#",
            "#BBBAABBBBB#",
            "#BBBBBBBBBB#",
            "#B#B#B#B#B##",
            ".##########.",
            "............",
        ],
        Icon::FileAudio | Icon::Music => &[
            ".....######.",
            "....#AAAAAA#",
            "....#AA##AA#",
            "....#AA..AA#",
            "....#AA..AA#",
            "....#AA..AA#",
            "..###AA.###.",
            ".#AAAAA#SSS#",
            ".#AAAAA#SSS#",
            "..####..###.",
            "............",
            "............",
        ],
        Icon::FileArchive | Icon::Compress => &[
            "..########..",
            ".#WWWWWWWW#.",
            ".#WW#WW#WW#.",
            ".#WWW##WWW#.",
            ".#WW#WW#WW#.",
            ".#WWW##WWW#.",
            ".#WW#WW#WW#.",
            ".#WWW##WWW#.",
            ".#WW####WW#.",
            ".#WWWWWWWW#.",
            "..########..",
            "............",
        ],
        Icon::FileDisc => &[
            "...######...",
            ".##AAAAAA##.",
            "#AAASSSSAAA#",
            "#AASS##SSAA#",
            "#AAS#BB#SAA#",
            "#AAS#BB#SAA#",
            "#AASS##SSAA#",
            "#AAASSSSAAA#",
            ".##AAAAAA##.",
            "...######...",
            "............",
            "............",
        ],
        Icon::FilePackage => &[
            ".##########.",
            "#WWWWWWWWWW#",
            "#WWWW##WWWW#",
            "############",
            "#WWWW##WWWW#",
            "#WWWW##WWWW#",
            "#WWWWWWWWWW#",
            "#WWSSSSSSWW#",
            "#WWWWWWWWWW#",
            ".##########.",
            "............",
            "............",
        ],
        Icon::FileWindows => &[
            "............",
            ".####..####.",
            ".#AA#..#SS#.",
            ".#AA#..#SS#.",
            ".####..####.",
            "............",
            ".####..####.",
            ".#SS#..#AA#.",
            ".#SS#..#AA#.",
            ".####..####.",
            "............",
            "............",
        ],
        Icon::FileFont => &[
            "....####....",
            "...#AAAA#...",
            "..#AA##AA#..",
            "..#AA..AA#..",
            ".#AA....AA#.",
            ".#AAAAAAAA#.",
            ".#AA####AA#.",
            "#AA......AA#",
            "#AA......AA#",
            "###......###",
            "............",
            "............",
        ],
        Icon::FileDatabase => &[
            "..########..",
            ".#AAAAAAAA#.",
            ".#SSSSSSSS#.",
            "..########..",
            ".#AAAAAAAA#.",
            ".#SSSSSSSS#.",
            "..########..",
            ".#AAAAAAAA#.",
            ".#SSSSSSSS#.",
            "..########..",
            "............",
            "............",
        ],
        Icon::FileLock => &[
            "...######...",
            "..##....##..",
            "..##....##..",
            "..##....##..",
            ".##########.",
            ".#WWWWWWWW#.",
            ".#WWW##WWW#.",
            ".#WWW##WWW#.",
            ".#WWWWWWWW#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::FileLink => &[
            "............",
            "............",
            ".#####......",
            "#AAAAA#####.",
            "#A###ASSSSA#",
            "#A##AAAA#SA#",
            "#A###ASSSSA#",
            ".#####SSSS#.",
            "......####..",
            "............",
            "............",
            "............",
        ],

        // ---- Favorites & Places ----
        Icon::Home => &[
            ".....##.....",
            "....#SS#....",
            "...#SSSS#...",
            "..#SSSSSS#..",
            ".#SSSSSSSS#.",
            "#SSSSSSSSSS#",
            ".#AAAAAAAA#.",
            ".#AAFFFFAA#.",
            ".#AAFFFFAA#.",
            ".#AAFFFFAA#.",
            ".##########.",
            "............",
        ],
        Icon::Recent => &[
            "...######...",
            ".##BBBBBB##.",
            "#BBBBABBBBB#",
            "#BBBBABBBBB#",
            "#BBBBABBBBB#",
            "#BBBBAAAABB#",
            "#BBBBBBBBBB#",
            "#BBBBBBBBBB#",
            ".##BBBBBB##.",
            "...######...",
            "............",
            "............",
        ],
        Icon::Trash => &[
            "....####....",
            "..########..",
            ".##########.",
            "..#BBBBBB#..",
            "..#BM#BMB#..",
            "..#BM#BMB#..",
            "..#BM#BMB#..",
            "..#BM#BMB#..",
            "..#BBBBBB#..",
            "...######...",
            "............",
            "............",
        ],
        Icon::TrashFull => &[
            "...#WWWW#...",
            "..#WWWWWW#..",
            ".#AAAAAAAA#.",
            "..#BBBBBB#..",
            "..#BA#BAB#..",
            "..#BA#BAB#..",
            "..#BA#BAB#..",
            "..#BA#BAB#..",
            "..#BBBBBB#..",
            "...######...",
            "............",
            "............",
        ],
        Icon::Downloads => &[
            "....####....",
            "....#AA#....",
            "....#AA#....",
            "..##AAAA##..",
            "...#AAAA#...",
            "....#AA#....",
            ".....##.....",
            ".##......##.",
            ".#AAAAAAAA#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::Screenshots => &[
            ".###....###.",
            ".#A#....#A#.",
            ".#........#.",
            "....####....",
            "...#AAAA#...",
            "...#AFFA#...",
            "...#AAAA#...",
            "....####....",
            ".#........#.",
            ".#A#....#A#.",
            ".###....###.",
            "............",
        ],
        Icon::Desktop => &[
            ".##########.",
            "#AAAAAAAAAA#",
            "#AFFFFFFFFA#",
            "#AFFFFFFFFA#",
            "#AFFFFFFFFA#",
            "#AAAAAAAAAA#",
            ".##########.",
            "....####....",
            "....#SS#....",
            "..########..",
            "............",
            "............",
        ],
        Icon::Star => &[
            ".....##.....",
            "....#WW#....",
            "....#WW#....",
            ".###WWWW###.",
            "#WWWWWWWWWW#",
            ".#WWWWWWWW#.",
            "..#WWWWWW#..",
            "..#WW##WW#..",
            ".#WW#..#WW#.",
            ".###....###.",
            "............",
            "............",
        ],
        Icon::StarOutline => &[
            ".....##.....",
            "....#..#....",
            "....#..#....",
            ".###....###.",
            "#..........#",
            ".#........#.",
            "..#......#..",
            "..#..##..#..",
            ".#..#..#..#.",
            ".###....###.",
            "............",
            "............",
        ],

        // ---- Navigation & Chrome ----
        Icon::Back => &[
            "............",
            ".....##.....",
            "....#AA#....",
            "...#AA#.....",
            "..#AAAAAAAA#",
            ".#AAAAAAAAA#",
            "..#AAAAAAAA#",
            "...#AA#.....",
            "....#AA#....",
            ".....##.....",
            "............",
            "............",
        ],
        Icon::Forward => &[
            "............",
            ".....##.....",
            "....#AA#....",
            ".....#AA#...",
            "#AAAAAAAA#..",
            "#AAAAAAAAA#.",
            "#AAAAAAAA#..",
            ".....#AA#...",
            "....#AA#....",
            ".....##.....",
            "............",
            "............",
        ],
        Icon::Up => &[
            ".....##.....",
            "....#AA#....",
            "...#AAAA#...",
            "..#AA##AA#..",
            ".#AA#AA#AA#.",
            "....#AA#....",
            "....#AA#....",
            "....#AA#....",
            "....#AA#....",
            "....####....",
            "............",
            "............",
        ],
        Icon::ChevronRight => &[
            "............",
            "...##.......",
            "...#A#......",
            "....#A#.....",
            ".....#A#....",
            "......#A#...",
            ".....#A#....",
            "....#A#.....",
            "...#A#......",
            "...##.......",
            "............",
            "............",
        ],
        Icon::ChevronDown => &[
            "............",
            "............",
            ".##......##.",
            ".#A#....#A#.",
            "..#A#..#A#..",
            "...#A##A#...",
            "....#AA#....",
            ".....##.....",
            "............",
            "............",
            "............",
            "............",
        ],
        Icon::Split => &[
            ".##########.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            "#SSSS#BBBB#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::Preview => &[
            "............",
            "...######...",
            ".##BBBBBB##.",
            "#BB#AAAA#BB#",
            "#B#AAFFAA#B#",
            "#B#AAFFAA#B#",
            "#BB#AAAA#BB#",
            ".##BBBBBB##.",
            "...######...",
            "............",
            "............",
            "............",
        ],
        Icon::Hidden => &[
            ".........##.",
            "...#####AA#.",
            ".##BBBBAA##.",
            "#BB#BBAA#BB#",
            "#B#BBAA##B#.",
            "#B#BAA#B#B#.",
            "#BBAA#BB#BB#",
            ".#AA#BBBB##.",
            ".AA######...",
            "##..........",
            "............",
            "............",
        ],
        Icon::Theme => &[
            "...######...",
            ".##BBBAAA##.",
            "#BBBBAAAAAA#",
            "#BBBBAAAAAA#",
            "#BBBBAAAAAA#",
            "#BBBBAAAAAA#",
            "#BBBBAAAAAA#",
            "#BBBBAAAAAA#",
            ".##BBBAAA##.",
            "...######...",
            "............",
            "............",
        ],
        Icon::ViewDetails => &[
            "............",
            ".##..######.",
            ".##..######.",
            "............",
            ".##..######.",
            ".##..######.",
            "............",
            ".##..######.",
            ".##..######.",
            "............",
            "............",
            "............",
        ],
        Icon::ViewCompact => &[
            "............",
            ".##########.",
            "............",
            ".##########.",
            "............",
            ".##########.",
            "............",
            ".##########.",
            "............",
            "............",
            "............",
            "............",
        ],
        Icon::ViewGrid => &[
            "............",
            ".####..####.",
            ".#AA#..#AA#.",
            ".#AA#..#AA#.",
            ".####..####.",
            "............",
            ".####..####.",
            ".#AA#..#AA#.",
            ".#AA#..#AA#.",
            ".####..####.",
            "............",
            "............",
        ],
        Icon::ViewGallery => &[
            "............",
            ".##########.",
            ".#BBBBBBBB#.",
            ".#BBBAABBB#.",
            ".#BBAAAABB#.",
            ".#BAAAAAAB#.",
            ".##########.",
            "............",
            ".###.##.###.",
            ".#A#.##.#A#.",
            ".###.##.###.",
            "............",
        ],
        Icon::Search => &[
            "..#####.....",
            ".#BBBBB#....",
            "#B#####B#...",
            "#B#BBB#B#...",
            "#B#####B#...",
            ".#BBBBB##...",
            "..#####AA#..",
            ".......#AA#.",
            "........#AA#",
            ".........##.",
            "............",
            "............",
        ],
        Icon::Filter => &[
            "............",
            ".##########.",
            ".#AAAAAAAA#.",
            "..#AAAAAA#..",
            "...#AAAA#...",
            "....#AA#....",
            "....#AA#....",
            "....#AA#....",
            "....#A#.....",
            "....##......",
            "............",
            "............",
        ],
        Icon::Plus => &[
            "............",
            ".....##.....",
            ".....##.....",
            ".....##.....",
            "..########..",
            "..########..",
            ".....##.....",
            ".....##.....",
            ".....##.....",
            "............",
            "............",
            "............",
        ],
        Icon::Close => &[
            "............",
            "..##....##..",
            "..###..###..",
            "...######...",
            "....####....",
            "....####....",
            "...######...",
            "..###..###..",
            "..##....##..",
            "............",
            "............",
            "............",
        ],
        Icon::Refresh => &[
            "...######...",
            ".##AAAAAA##.",
            "#AA#....#AA#",
            "#AA#...#AAA#",
            "#AA#....####",
            "#AA#........",
            "#AA#....#AA#",
            ".##AAAAAA##.",
            "...######...",
            "............",
            "............",
            "............",
        ],

        // ---- Actions & Drag ----
        Icon::Open => &[
            "......#####.",
            ".......#AAA#",
            ".#####..#AA#",
            "#BBBB#.AA#A#",
            "#B###.AA#...",
            "#B#..AA#....",
            "#B#.AA#...#.",
            "#B#.......#.",
            "#BBBBBBBBB#.",
            ".#########..",
            "............",
            "............",
        ],
        Icon::Copy => &[
            ".######.....",
            "#BBBBBB#....",
            "#B#SSSS###..",
            "#B#BAAAAAA#.",
            "#B#BAFFFFA#.",
            "#B#BAFFFFA#.",
            "#B#BAFFFFA#.",
            ".##BAAAAAA#.",
            "...########.",
            "............",
            "............",
            "............",
        ],
        Icon::Cut => &[
            "..##....##..",
            "...##..##...",
            "....####....",
            ".....##.....",
            "....####....",
            "...##..##...",
            ".####..####.",
            "#A##A##A##A#",
            "#A##A..A##A#",
            ".####..####.",
            "............",
            "............",
        ],
        Icon::Paste => &[
            "...######...",
            "..#AAAAAA#..",
            ".##########.",
            ".#BBBBBBBB#.",
            ".#BMMMMMMB#.",
            ".#BBBBBBBB#.",
            ".#BMMMMMMB#.",
            ".#BBBBBBBB#.",
            ".#BMMMMBBB#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::Duplicate => &[
            ".#####......",
            "#BBBBB#.....",
            "#B#SSS####..",
            "#B#BAAAAAA#.",
            "#B#BAAFFAA#.",
            "#B#BAFFFFA#.",
            "#B#BAAFFAA#.",
            ".##BAAAAAA#.",
            "...########.",
            "............",
            "............",
            "............",
        ],
        Icon::CopyPath => &[
            "............",
            ".##########.",
            "#BBBBBBBBBB#",
            "#BB#AA##AA#.",
            "#BB#AA##AA#.",
            "#B#AA##AA#B#",
            "#B#AA##AA#B#",
            "#BBBBBBBBBB#",
            ".##########.",
            "............",
            "............",
            "............",
        ],
        Icon::Rename | Icon::Edit => &[
            "........###.",
            ".......#AAA#",
            "......#AA#A#",
            ".....#AA#A#.",
            "....#AA#A#..",
            "...#AA#A#...",
            "..#AA#A#....",
            ".#AA#A#.....",
            ".#AAA#......",
            ".####.......",
            "............",
            "............",
        ],
        Icon::BatchRename => &[
            ".##########.",
            "#BMMMMMMBBB#",
            "#BMMMMMMBBB#",
            ".##########.",
            "............",
            ".##########.",
            "#BAAAAAAABB#",
            "#BAAAAAAABB#",
            ".##########.",
            "............",
            "............",
            "............",
        ],
        Icon::Extract => &[
            ".....##.....",
            "....#AA#....",
            "...#AAAA#...",
            "....#AA#....",
            "....#AA#....",
            ".##.#AA#.##.",
            ".#BBBBBBBB#.",
            ".#BSSSSSSB#.",
            ".#BSSSSSSB#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::DeletePermanent => &[
            ".##########.",
            "#RRRRRRRRRR#",
            "#RR#RRRR#RR#",
            "#RRR#RR#RRR#",
            "#RRRR##RRRR#",
            "#RRRR##RRRR#",
            "#RRR#RR#RRR#",
            "#RR#RRRR#RR#",
            "#RRRRRRRRRR#",
            ".##########.",
            "............",
            "............",
        ],
        Icon::Info => &[
            "...######...",
            ".##BBBBBB##.",
            "#BBBBAAABBB#",
            "#BBBBAAABBB#",
            "#BBBBBBBBBB#",
            "#BBBBAAABBB#",
            "#BBBBAAABBB#",
            "#BBBBAAABBB#",
            ".##BBBBBB##.",
            "...######...",
            "............",
            "............",
        ],
        Icon::Wine => &[
            ".....##.....",
            "....#AA#....",
            "...#AAAA#...",
            "..#AAFFAA#..",
            ".#AAFFFFAA#.",
            "..#AAFFAA#..",
            "...#AAAA#...",
            "....#AA#....",
            ".....##.....",
            "............",
            "............",
            "............",
        ],
        Icon::Move => &[
            "............",
            ".......##...",
            "........##..",
            "..#########.",
            ".#AAAAAAAAA#",
            ".#AA#...##..",
            ".#AA#..##...",
            ".#AA#.......",
            ".#AA#.......",
            "..##........",
            "............",
            "............",
        ],
        Icon::Drag => &[
            ".....##.....",
            "....#AA#....",
            "...#AAAA#...",
            "....#AA#....",
            "....#AA#....",
            "....#AA#....",
            "....#AA#....",
            "...#AAAA#...",
            "....#AA#....",
            ".....##.....",
            "............",
            "............",
        ],

        // ---- Devices & Network ----
        Icon::Drive => &[
            "............",
            "............",
            ".##########.",
            "#AAAAAAAAAA#",
            "#ASSSSBBBO##",
            "#ASSSSBBBO##",
            "#AAAAAAAAAA#",
            ".##########.",
            "............",
            "............",
            "............",
            "............",
        ],
        Icon::DriveDisk => &[
            ".##########.",
            "#BBBBBBBBBB#",
            "#BB######BB#",
            "#B#AAAAAA#B#",
            "#B#AA##AA#B#",
            "#B#AAAAAA#B#",
            "#BB######BB#",
            "#BBBBBBBBBB#",
            "#BMMMMBBBO#.",
            ".##########.",
            "............",
            "............",
        ],
        Icon::Usb => &[
            "...######...",
            "...#BBBB#...",
            "...#B##B#...",
            "...#BBBB#...",
            "..########..",
            "..#AAAAAA#..",
            "..#AAAAAA#..",
            "..#AAFFAA#..",
            "..#AAAAAA#..",
            "...######...",
            "............",
            "............",
        ],
        Icon::Network => &[
            "....####....",
            "...#AAAA#...",
            "...#AAAA#...",
            "....####....",
            ".....##.....",
            "..########..",
            "..##....##..",
            ".####..####.",
            "#SSSS##OOOO#",
            ".####..####.",
            "............",
            "............",
        ],
        Icon::Eject => &[
            ".....##.....",
            "....#AA#....",
            "...#AAAA#...",
            "..#AAAAAA#..",
            ".#AAAAAAAA#.",
            ".##########.",
            "............",
            ".##########.",
            ".#AAAAAAAA#.",
            ".##########.",
            "............",
            "............",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_style_mapping_defaults_to_harmonia() {
        assert_eq!(IconStyle::from_u8(0), IconStyle::Harmonia);
        assert_eq!(IconStyle::from_u8(1), IconStyle::Minimal);
        assert_eq!(IconStyle::from_u8(2), IconStyle::RetroPixel);
        assert_eq!(IconStyle::from_u8(3), IconStyle::Classic);
        assert_eq!(IconStyle::from_u8(99), IconStyle::Harmonia);
    }

    #[test]
    fn file_classification_covers_major_types() {
        assert_eq!(Icon::from_file("src", true, false, 0o755), Icon::Folder);
        assert_eq!(
            Icon::from_file("linkdir", true, true, 0o755),
            Icon::FolderLink
        );
        assert_eq!(
            Icon::from_file("main.rs", false, false, 0o644),
            Icon::FileRust
        );
        assert_eq!(
            Icon::from_file("app.py", false, false, 0o644),
            Icon::FilePython
        );
        assert_eq!(
            Icon::from_file("doc.pdf", false, false, 0o644),
            Icon::FilePdf
        );
        assert_eq!(
            Icon::from_file("photo.webp", false, false, 0o644),
            Icon::FileImage
        );
        assert_eq!(
            Icon::from_file("clip.mp4", false, false, 0o644),
            Icon::FileVideo
        );
        assert_eq!(
            Icon::from_file("song.flac", false, false, 0o644),
            Icon::FileAudio
        );
        assert_eq!(
            Icon::from_file("pkg.tar.zst", false, false, 0o644),
            Icon::FileArchive
        );
        assert_eq!(Icon::from_file("run", false, false, 0o755), Icon::FileExec);
        assert_eq!(Icon::from_file("alias", false, true, 0o644), Icon::FileLink);
    }

    #[test]
    fn all_pixel_sprites_are_exact_12x12() {
        let all = [
            Icon::Folder,
            Icon::FolderLink,
            Icon::NewFolder,
            Icon::File,
            Icon::FileText,
            Icon::FileMarkdown,
            Icon::FileCode,
            Icon::FileRust,
            Icon::FilePython,
            Icon::FileWeb,
            Icon::FileConfig,
            Icon::FileScript,
            Icon::FilePdf,
            Icon::FileImage,
            Icon::FileVideo,
            Icon::FileAudio,
            Icon::FileArchive,
            Icon::FileDisc,
            Icon::FilePackage,
            Icon::FileWindows,
            Icon::FileFont,
            Icon::FileDatabase,
            Icon::FileLock,
            Icon::FileLink,
            Icon::FileExec,
            Icon::Home,
            Icon::Recent,
            Icon::Trash,
            Icon::TrashFull,
            Icon::Downloads,
            Icon::Documents,
            Icon::Pictures,
            Icon::Screenshots,
            Icon::Videos,
            Icon::Music,
            Icon::Projects,
            Icon::Desktop,
            Icon::Star,
            Icon::StarOutline,
            Icon::Back,
            Icon::Forward,
            Icon::Up,
            Icon::ChevronRight,
            Icon::ChevronDown,
            Icon::Split,
            Icon::Preview,
            Icon::Hidden,
            Icon::Theme,
            Icon::ViewDetails,
            Icon::ViewCompact,
            Icon::ViewGrid,
            Icon::ViewGallery,
            Icon::Search,
            Icon::Filter,
            Icon::Terminal,
            Icon::Plus,
            Icon::Close,
            Icon::Refresh,
            Icon::Open,
            Icon::Copy,
            Icon::Cut,
            Icon::Paste,
            Icon::Duplicate,
            Icon::CopyPath,
            Icon::Rename,
            Icon::BatchRename,
            Icon::Extract,
            Icon::Compress,
            Icon::NewFile,
            Icon::DeletePermanent,
            Icon::Info,
            Icon::Edit,
            Icon::Wine,
            Icon::Move,
            Icon::Drag,
            Icon::Drive,
            Icon::DriveDisk,
            Icon::Usb,
            Icon::Network,
            Icon::Eject,
        ];
        for ic in all {
            let spr = pixel_sprite(ic);
            assert_eq!(spr.len(), 12, "{ic:?} must have 12 rows");
            for (r, line) in spr.iter().enumerate() {
                assert_eq!(
                    line.len(),
                    12,
                    "{ic:?} row {r} has len {}, expected 12: {line:?}",
                    line.len()
                );
            }
        }
    }
}
