use kiba_theme::ThemeVariant;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_tmp_path(target: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    target.with_extension(format!("tmp-{}-{seq}", std::process::id()))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarFavorite {
    #[serde(default)]
    pub group: String,
    pub name: String,
    pub path: PathBuf,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshBookmark {
    pub name: String,
    pub user: String,
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    #[serde(default = "default_remote_path")]
    pub remote_path: String,
}

fn default_ssh_port() -> u16 {
    22
}
fn default_remote_path() -> String {
    "/".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub spacious: bool,
    pub folder_colors: std::collections::BTreeMap<PathBuf, u32>,
    pub icon_style: u8,
    pub custom: Option<String>,
    pub zoom: [i32; 2],
    pub tree: bool,
    pub collapsed: Vec<String>,
    pub sections: Vec<String>,
    pub names: std::collections::BTreeMap<String, String>,
    pub directory_views: std::collections::BTreeMap<PathBuf, kiba_core::ViewMode>,
    pub zen: bool,
    pub fade: bool,

    pub theme: ThemeVariant,
    pub sidebar_width: f32,
    pub preview_width: f32,
    pub show_hidden: bool,
    pub folders_first: bool,
    pub views: [kiba_core::ViewMode; 2],
    pub split_view: bool,
    pub show_preview: bool,
    pub favorites: Vec<SidebarFavorite>,
    pub ssh_bookmarks: Vec<SshBookmark>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        Self {
            spacious: false,
            folder_colors: Default::default(),
            icon_style: 0,
            custom: None,
            zoom: [128; 2],
            tree: false,
            collapsed: vec![],
            sections: ["Locais", "Favoritos", "Histórico", "Dispositivos", "Rede"]
                .map(String::from)
                .to_vec(),
            names: Default::default(),
            directory_views: Default::default(),
            zen: false,
            fade: true,
            theme: ThemeVariant::Bosque,
            sidebar_width: 204.0,
            preview_width: 248.0,
            show_hidden: false,
            folders_first: true,
            views: Default::default(),
            split_view: false,
            show_preview: true,
            favorites: default_sidebar_favorites(&home),
            ssh_bookmarks: Vec::new(),
        }
    }
}

pub fn icon_for_favorite_path(path: &Path) -> &'static str {
    let lower = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match lower.as_str() {
        "downloads" => "󰇚",
        "documents" | "documentos" => "󰈙",
        "pictures" | "imagens" => "󰉏",
        "screenshots" | "capturas" => "󰹑",
        "videos" | "vídeos" => "󰕧",
        "music" | "músicas" => "󰝚",
        "projects" | "projetos" | "code" => "󰲋",
        "desktop" => "󰟀",
        _ => "󰉋",
    }
}

/// Para cada pasta especial, as variantes de nome que podem existir no
/// diretório home, em ordem de preferência (a primeira existente vence).
const LOCALIZED_DIRS: &[(&[&str], &[&str])] = &[
    (&["documentos"], &["Documentos", "Documents"]),
    (&["downloads"], &["Downloads"]),
    (&["imagens", "pictures"], &["Imagens", "Pictures"]),
    (&["screenshots", "capturas de tela"], &["Capturas de tela", "Screenshots"]),
    (&["vídeos", "videos"], &["Vídeos", "Videos"]),
    (&["músicas", "music"], &["Músicas", "Music"]),
    (&["projetos", "projects", "code"], &["Projetos", "Projects", "code"]),
    (&["desktop", "área de trabalho"], &["Área de trabalho", "Desktop"]),
];

/// Resolve o caminho real de um favorito de pasta especial. Se o caminho salvo
/// não existe, tenta a variante localizada (ou em inglês) no home do usuário,
/// para que atalhos antigos apontem para a pasta que realmente existe.
fn resolve_favorite_path(home: &PathBuf, name: &str, saved: &Path) -> PathBuf {
    if saved.exists() {
        return saved.to_path_buf();
    }
    let key = name.to_ascii_lowercase();
    for (aliases, variants) in LOCALIZED_DIRS {
        if aliases.iter().any(|a| key == a.to_ascii_lowercase()) {
            for variant in *variants {
                let p = home.join(variant);
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    saved.to_path_buf()
}

pub fn default_sidebar_favorites(home: &str) -> Vec<SidebarFavorite> {
    let base = PathBuf::from(home);
    let candidates = [
        ("Documentos", "Documents", "󰈙"),
        ("Downloads", "Downloads", "󰇚"),
        ("Imagens", "Pictures", "󰉏"),
        ("Vídeos", "Videos", "󰕧"),
        ("Músicas", "Music", "󰝚"),
        ("Projetos", "Projects", "󰲋"),
    ];
    let mut out = Vec::new();
    for (label, folder, icon) in candidates {
        // Prioriza a pasta com o nome localizado (ex. "Imagens") antes do nome em
        // inglês (ex. "Pictures"), para que o atalho aponte para a pasta que o
        // usuário realmente tem no diretório raiz.
        let p = base.join(label);
        let p = if p.is_dir() { p } else { base.join(folder) };
        if p.is_dir() {
            out.push(SidebarFavorite {
                group: String::new(),
                name: label.into(),
                path: p,
                icon: icon.into(),
            });
        }
    }
    out
}

fn config_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
        });
    base.join("kiba/config.json")
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                let mut cfg = cfg;
                cfg.icon_style = cfg.icon_style.min(3);
                cfg.sidebar_width = cfg.sidebar_width.clamp(176., 380.);
                cfg.preview_width = cfg.preview_width.clamp(180., 480.);
                // Corrige atalhos antigos que apontam para o nome em inglês de uma
                // pasta especial quando a versão localizada existe no home (ex.
                // "Imagens" apontando para /home/levi/Pictures que não existe).
                let mut dirty = false;
                let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()));
                for fav in &mut cfg.favorites {
                    if fav.path.parent().is_some_and(|p| p == home) {
                        let fixed = resolve_favorite_path(&home, &fav.name, &fav.path);
                        if fixed != fav.path {
                            fav.path = fixed;
                            dirty = true;
                        }
                    }
                }
                // Move a entrada de visualização por diretório do nome em inglês
                // para o localizado, quando o caminho salvo não existe mais.
                if let Some((old_path, view_mode)) = cfg
                    .directory_views
                    .iter()
                    .find(|(p, _)| p.parent().is_some_and(|x| x == &home) && !p.exists())
                    .map(|(p, v)| (p.clone(), *v))
                {
                    let name = old_path
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let fixed = resolve_favorite_path(&home, &name, &old_path);
                    if fixed != old_path {
                        cfg.directory_views.remove(&old_path);
                        cfg.directory_views.insert(fixed, view_mode);
                        dirty = true;
                    }
                }
                if dirty {
                    let _ = cfg.save();
                }
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Criar config dir falhou: {e}"))?;
        }
        let tmp = next_tmp_path(&path);
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Serializar config falhou: {e}"))?;
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        if let Err(e) = file.write_all(body.as_bytes()) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Gravar config falhou: {e}"));
        }
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Salvar config falhou: {e}"));
        }
        Ok(())
    }
}

impl SshBookmark {
    pub fn parse(value: &str) -> Result<Self, String> {
        let (user, addr) = value
            .trim()
            .split_once('@')
            .ok_or("Use usuario@host[:porta]")?;
        let (host, port) = match addr.split_once(':') {
            Some((h, p)) => (
                h,
                p.parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("Porta deve estar entre 1 e 65535")?,
            ),
            None => (addr, 22),
        };
        for part in [user, host] {
            if part.is_empty()
                || part.starts_with('-')
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            {
                return Err("Usuário ou servidor inválido".into());
            }
        }
        Ok(Self {
            name: host.into(),
            host: host.into(),
            user: user.into(),
            port,
            remote_path: "/".into(),
        })
    }
}
#[test]
fn ssh_validation() {
    assert!(AppConfig::default().ssh_bookmarks.is_empty());
    assert_eq!(SshBookmark::parse("me@host:2222").unwrap().port, 2222);
    for invalid in ["-o@host", "a@b:0", "a@b:bad", "a@b:65536", "a@", "a@b/path"] {
        assert!(SshBookmark::parse(invalid).is_err());
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomTheme {
    pub name: String,
    pub colors: [String; 5],
    pub radius: u8,
}
impl CustomTheme {
    pub fn palette(&self) -> Result<kiba_theme::Palette, String> {
        let mut v = [0; 5];
        for (i, hex) in self.colors.iter().enumerate() {
            let h = hex.trim_start_matches('#');
            if h.len() != 6 {
                return Err("Use seis dígitos HEX".into());
            }
            v[i] = u32::from_str_radix(h, 16).map_err(|_| "Cor inválida")?;
        }
        let [a, b, c, d, e] = v;
        let lum = |v: u32| {
            let line = |x: u32| {
                let n = (x & 255) as f32 / 255.;
                if n <= 0.04045 {
                    n / 12.92
                } else {
                    ((n + 0.055) / 1.055).powf(2.4)
                }
            };
            line(v >> 16) * 0.2126 + line(v >> 8) * 0.7152 + line(v) * 0.0722
        };
        for (x, y) in [(a, c), (b, c), (a, d), (b, d)] {
            let (x, y) = (lum(x), lum(y));
            if (x.max(y) + 0.05) / (x.min(y) + 0.05) < 3.0 {
                return Err("Contraste insuficiente entre texto ou destaque e fundo".into());
            }
        }
        let mut p =
            kiba_theme::Palette::tonal(ThemeVariant::Bosque, a, b, c, d, e, lum(a) > lum(c));
        p.radius = self.radius.min(22) as f32;
        Ok(p)
    }
    pub fn save(&self) -> Result<(), String> {
        self.palette()?;
        if self.name.trim().is_empty()
            || self.name.len() > 64
            || !self
                .name
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c))
        {
            return Err("Use letras, números, espaço, - ou _ no nome".into());
        }
        let dir = config_path().with_file_name("themes");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join(format!("{}.json", self.name));
        let tmp = next_tmp_path(&file);
        let body = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut handle = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        if let Err(e) = handle.write_all(&body).and_then(|_| fs::rename(&tmp, file)) {
            let _ = fs::remove_file(&tmp);
            return Err(e.to_string());
        }
        Ok(())
    }
    pub fn delete(name: &str) -> Result<(), String> {
        if name.trim().is_empty()
            || name.len() > 64
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c))
        {
            return Err("Nome de tema inválido".into());
        }
        let file = config_path()
            .with_file_name("themes")
            .join(format!("{name}.json"));
        match fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Falha ao remover tema: {e}")),
        }
    }
    pub fn load_all() -> Vec<Self> {
        let mut list: Vec<Self> = fs::read_dir(config_path().with_file_name("themes"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|x| x == "json")
                    && p.is_file()
                    && p.metadata().is_ok_and(|m| m.len() < 65536)
            })
            .filter_map(|p| serde_json::from_slice(&fs::read(p).ok()?).ok())
            .filter(|t: &Self| t.palette().is_ok())
            .collect();
        list.sort_by_key(|t| t.name.clone());
        list
    }
}
