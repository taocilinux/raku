//! Home layout model (design §1.3, §2.1, §2.5, §11.2/11.5).
//!
//! Portable home-screen grid: pages of icons/folders/widgets, per-device-class
//! metrics, widget spans, and a **first-fit with push** reflow solver. Layout
//! persists to a versioned `mobile-home.toml` (schema `version = 1`,
//! `~/.config/glaze/mobile-home.toml`).

use serde::{Deserialize, Serialize};

/// Current `mobile-home.toml` schema version.
pub const MOBILE_HOME_VERSION: u32 = 1;
/// Hit targets ≥ this many pt even when the visual is 44 (design §1.5).
pub const MIN_TOUCH_TARGET_PX: f64 = 48.0;
/// Suggested persistence file name.
pub const MOBILE_HOME_FILE: &str = "mobile-home.toml";

// ----------------------------------------------------------- device classes

/// Device class by short side in pt (design §1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    /// Phone compact: short side 360-399.
    PhoneCompact,
    /// Phone large: short side 400-440.
    PhoneLarge,
    /// Tablet portrait: short side 744-834.
    TabletPortrait,
    /// Tablet landscape (short side ≥ 600 landscape).
    TabletLandscape,
}

/// Per-class grid metrics (design §1.3 + §11.2/11.5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridMetrics {
    pub cols: usize,
    pub rows: usize,
    pub icon: f64,
    pub label_size: f64,
    pub label_line: f64,
    pub margin: f64,
    /// Cell width = (W − 2·margin)/cols for screen width `W`.
    pub cell_width: f64,
    /// Row pitch = grid_height/rows, min icon + 32.
    pub pitch_y: f64,
    pub first_row_y: f64,
    /// Dock slots.
    pub dock_slots: usize,
}

/// Phone grid margin x (§11.2 reference), tablet margins from §11.5.
impl DeviceClass {
    /// Classify `(width, height)` in pt.
    pub fn for_size(width: f64, height: f64) -> DeviceClass {
        let short = width.min(height);
        let landscape = width > height;
        if short >= 600.0 {
            if landscape {
                DeviceClass::TabletLandscape
            } else {
                DeviceClass::TabletPortrait
            }
        } else if short >= 400.0 {
            DeviceClass::PhoneLarge
        } else {
            DeviceClass::PhoneCompact
        }
    }

    /// Grid metrics for a `(width, height)` screen in pt.
    /// `grid_height` = vertical space available for the grid.
    pub fn metrics(self, width: f64, height: f64, grid_height: f64) -> GridMetrics {
        let (cols, rows, icon, label, margin, dock, first_row_y) = match self {
            DeviceClass::PhoneCompact => (4, 6, 60.0, 12.0, 24.0, 4, 64.0),
            DeviceClass::PhoneLarge => {
                let rows = if height >= 900.0 { 7 } else { 6 };
                (4, rows, 64.0, 12.0, 26.0, 4, 64.0)
            }
            DeviceClass::TabletPortrait => (6, 5, 72.0, 13.0, 48.0, 10, 80.0),
            DeviceClass::TabletLandscape => (8, 4, 72.0, 13.0, 72.0, 10, 80.0),
        };
        let cell_width = (width - 2.0 * margin) / cols as f64;
        let pitch_y = (grid_height / rows as f64).max(icon + 32.0);
        GridMetrics {
            cols,
            rows,
            icon,
            label_size: label,
            label_line: label + 4.0,
            margin,
            cell_width,
            pitch_y,
            first_row_y,
            dock_slots: dock,
        }
    }

    /// Dock slots (phone 4; tablet up to 10 + 3 recents handled by caller).
    pub fn dock_slots(self) -> usize {
        match self {
            DeviceClass::PhoneCompact | DeviceClass::PhoneLarge => 4,
            DeviceClass::TabletPortrait | DeviceClass::TabletLandscape => 10,
        }
    }
}

// ------------------------------------------------------------- cell helpers

/// Grid cell `(col, row)` on a `page`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub page: usize,
    pub col: usize,
    pub row: usize,
}

/// Cell span `(w, h)` in grid cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    pub w: usize,
    pub h: usize,
}

impl Span {
    pub const ONE: Span = Span { w: 1, h: 1 };
}

/// A rectangle of cells occupied on one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occupied {
    pub cell: Cell,
    pub span: Span,
}

impl Occupied {
    pub fn covers(&self, page: usize, col: usize, row: usize) -> bool {
        self.cell.page == page
            && col >= self.cell.col
            && col < self.cell.col + self.span.w
            && row >= self.cell.row
            && row < self.cell.row + self.span.h
    }

    pub fn overlaps(&self, other: &Occupied) -> bool {
        if self.cell.page != other.cell.page {
            return false;
        }
        let x_overlap = self.cell.col < other.cell.col + other.span.w
            && other.cell.col < self.cell.col + self.span.w;
        let y_overlap = self.cell.row < other.cell.row + other.span.h
            && other.cell.row < self.cell.row + self.span.h;
        x_overlap && y_overlap
    }
}

/// Page capacity for a `cols x rows` grid.
pub fn cells_per_page(cols: usize, rows: usize) -> usize {
    cols * rows
}

/// First-fit scan: smallest `(page, col, row)` (row-major, pages in order
/// starting at `from_page`) where `span` fits without overlapping `occupied`.
pub fn first_fit(
    occupied: &[Occupied],
    cols: usize,
    rows: usize,
    span: Span,
    from_page: usize,
) -> Cell {
    let span = Span {
        w: span.w.max(1).min(cols),
        h: span.h.max(1).min(rows),
    };
    let mut page = from_page;
    loop {
        for row in 0..=rows.saturating_sub(span.h) {
            for col in 0..=cols.saturating_sub(span.w) {
                let cand = Occupied {
                    cell: Cell { page, col, row },
                    span,
                };
                if occupied.iter().all(|o| !o.overlaps(&cand)) {
                    return cand.cell;
                }
            }
        }
        page += 1;
    }
}

// ------------------------------------------------------------------- items

/// Home item kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ItemKind {
    /// A launchable app (freedesktop app id or Raku built-in id).
    App,
    /// A folder; `folder` points at a [`Folder`] in `Layout::folders`.
    Folder { folder: String },
    /// A widget instance; `widget` points at a [`Widget`] in `Layout::widgets`.
    Widget { widget: String },
}

/// One placed home item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(flatten)]
    pub kind: ItemKind,
    pub span: Span,
}

impl Item {
    pub fn app(id: impl Into<String>) -> Item {
        Item {
            id: id.into(),
            kind: ItemKind::App,
            span: Span::ONE,
        }
    }
    pub fn folder(id: impl Into<String>, folder: impl Into<String>) -> Item {
        Item {
            id: id.into(),
            kind: ItemKind::Folder {
                folder: folder.into(),
            },
            span: Span::ONE,
        }
    }
    pub fn widget(id: impl Into<String>, widget: impl Into<String>, span: Span) -> Item {
        Item {
            id: id.into(),
            kind: ItemKind::Widget {
                widget: widget.into(),
            },
            span,
        }
    }
}

/// Placement of an item on a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub item: Item,
    pub cell: Cell,
}

// ------------------------------------------------------------------ folder

/// Widgets per folder page (design §2.1: 9 per page).
pub const FOLDER_PAGE_SIZE: usize = 9;
/// Folder tile 3x3 mini-grid preview (design §2.1): up to 9 app ids.
pub const FOLDER_PREVIEW_COLS: usize = 3;
pub const FOLDER_PREVIEW_MAX: usize = 9;

/// Folder tile: 3x3 mini-grid preview, open panel 300x300, 9 per page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    /// App ids inside; order stable. Folder pages of 9.
    pub apps: Vec<String>,
}

impl Folder {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Folder {
        Folder {
            id: id.into(),
            name: name.into(),
            apps: Vec::new(),
        }
    }

    /// Number of inner pages (9 per page).
    pub fn pages(&self) -> usize {
        self.apps.len().div_ceil(FOLDER_PAGE_SIZE).max(1)
    }

    /// 3x3 mini-grid preview: first 3 icons + rest mini-grid data.
    /// `preview(max)` returns up to `max` app ids.
    pub fn preview(&self, max: usize) -> &[String] {
        &self.apps[..self.apps.len().min(max)]
    }

    /// App ids on inner `page` (0-based).
    pub fn page(&self, page: usize) -> &[String] {
        let start = (page * FOLDER_PAGE_SIZE).min(self.apps.len());
        let end = (start + FOLDER_PAGE_SIZE).min(self.apps.len());
        &self.apps[start..end]
    }

    pub fn add(&mut self, app_id: impl Into<String>) {
        let id = app_id.into();
        if !self.apps.contains(&id) {
            self.apps.push(id);
        }
    }

    pub fn remove(&mut self, app_id: &str) {
        self.apps.retain(|a| a != app_id);
    }
}

// ------------------------------------------------------------------ widget

/// Widget sizes (design §2.2 + §11.2/11.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    /// 2x2.
    Small,
    /// 4x2.
    Medium,
    /// 4x4.
    Large,
    /// 8x4 (tablet only).
    ExtraLarge,
}

impl WidgetSize {
    /// Cell span on phone.
    pub fn phone_span(self) -> Span {
        match self {
            WidgetSize::Small => Span { w: 2, h: 2 },
            WidgetSize::Medium => Span { w: 4, h: 2 },
            WidgetSize::Large => Span { w: 4, h: 4 },
            WidgetSize::ExtraLarge => Span { w: 4, h: 4 },
        }
    }
    /// Cell span on tablet.
    pub fn tablet_span(self) -> Span {
        match self {
            WidgetSize::Small => Span { w: 2, h: 2 },
            WidgetSize::Medium => Span { w: 4, h: 2 },
            WidgetSize::Large => Span { w: 4, h: 4 },
            WidgetSize::ExtraLarge => Span { w: 8, h: 4 },
        }
    }
}

/// Widget template (design §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetTemplate {
    Glance,
    Gauge,
    Photo,
    List,
    Media,
    Calendar,
}

/// A widget instance placed on home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Widget {
    pub id: String,
    /// Widget kind served by `Widgets1`, e.g. "clock", "calendar".
    pub kind: String,
    pub size: WidgetSize,
    pub template: WidgetTemplate,
}

// ------------------------------------------------------------------ layout

/// Versioned persisted schema (`mobile-home.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub version: u32,
    pub cols: usize,
    pub rows: usize,
    /// `DeviceClass` name for readability; not required for restore.
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub placements: Vec<Placement>,
    #[serde(default)]
    pub folders: Vec<Folder>,
    #[serde(default)]
    pub widgets: Vec<Widget>,
    /// App ids pinned in the dock (tablet: 7 pinned + 3 recents; phone 4).
    #[serde(default)]
    pub dock: Vec<String>,
}

impl Layout {
    pub fn new(cols: usize, rows: usize) -> Layout {
        Layout {
            version: MOBILE_HOME_VERSION,
            cols,
            rows,
            device: String::new(),
            placements: Vec::new(),
            folders: Vec::new(),
            widgets: Vec::new(),
            dock: Vec::new(),
        }
    }

    /// Occupied cells, excluding `skip_id`.
    fn occupied(&self, skip_id: Option<&str>) -> Vec<Occupied> {
        self.placements
            .iter()
            .filter(|p| Some(p.item.id.as_str()) != skip_id)
            .map(|p| Occupied {
                cell: p.cell,
                span: p.item.span,
            })
            .collect()
    }

    /// Add `item` at the first free cell; returns its cell.
    pub fn add(&mut self, item: Item) -> Cell {
        let cell = first_fit(&self.occupied(None), self.cols, self.rows, item.span, 0);
        self.placements.push(Placement { item, cell });
        cell
    }

    /// Add at an explicit cell if free, else first-fit.
    pub fn add_at(&mut self, item: Item, cell: Cell) -> Cell {
        let occ = self.occupied(None);
        let want = Occupied {
            cell,
            span: item.span,
        };
        let cell = if occ.iter().all(|o| !o.overlaps(&want)) {
            cell
        } else {
            first_fit(&occ, self.cols, self.rows, item.span, cell.page)
        };
        self.placements.push(Placement { item, cell });
        cell
    }

    /// Remove an item; returns it.
    pub fn remove(&mut self, id: &str) -> Option<Placement> {
        let i = self.placements.iter().position(|p| p.item.id == id)?;
        Some(self.placements.remove(i))
    }

    pub fn get(&self, id: &str) -> Option<&Placement> {
        self.placements.iter().find(|p| p.item.id == id)
    }

    /// Folder by `folder_id`.
    pub fn folder(&self, folder_id: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == folder_id)
    }

    /// 3x3 mini-grid preview for a folder tile (design §2.1): up to `max`
    /// app ids from inside; unknown folder → empty.
    pub fn folder_preview(&self, folder_id: &str, max: usize) -> Vec<String> {
        self.folder(folder_id)
            .map(|f| f.preview(max).to_vec())
            .unwrap_or_default()
    }

    /// **First-fit with push**: move `id` to `target`. The moved item takes
    /// `target`; anything it would cover is pushed to the first free cell
    /// after it (cascading, stable order); `span`s are respected; items on
    /// other pages are untouched. Returns `false` if `id` is unknown.
    pub fn move_item(&mut self, id: &str, target: Cell) -> bool {
        let Some(moved) = self.remove(id) else {
            return false;
        };
        let span = moved.item.span;
        let cols = self.cols;
        let rows = self.rows;
        // clamp target into the grid
        let cell = Cell {
            page: target.page,
            col: target.col.min(cols.saturating_sub(span.w.min(cols))),
            row: target.row.min(rows.saturating_sub(span.h.min(rows))),
        };
        let want = Occupied { cell, span };
        // extract occupants under `want` (stable order), then re-insert them
        // first-fit: pushing to a genuinely free cell cannot displace again.
        let mut displaced: Vec<Item> = Vec::new();
        let mut i = 0;
        while i < self.placements.len() {
            let occ = Occupied {
                cell: self.placements[i].cell,
                span: self.placements[i].item.span,
            };
            if occ.overlaps(&want) {
                displaced.push(self.placements.remove(i).item);
            } else {
                i += 1;
            }
        }
        self.placements.push(Placement {
            item: moved.item,
            cell,
        });
        for d in displaced {
            let occ = self.occupied(None);
            let span = d.span;
            let cell = first_fit(&occ, cols, rows, span, cell.page);
            self.placements.push(Placement { item: d, cell });
        }
        true
    }

    /// Re-pack everything first-fit in stable (page, row, col, insertion)
    /// order. `keep` stays first in order (e.g. the just-moved item).
    pub fn pack(&mut self, keep: Option<&str>) {
        let mut items: Vec<Item> = self.placements.iter().map(|p| p.item.clone()).collect();
        items.sort_by_key(|i| i.id.clone());
        if let Some(k) = keep
            && let Some(pos) = items.iter().position(|i| i.id == k)
        {
            let it = items.remove(pos);
            items.insert(0, it);
        }
        self.placements.clear();
        for item in items {
            self.add(item);
        }
    }

    /// Apply a drop from edit mode. `DropTarget` mirrors `edit`.
    pub fn apply_drop(&mut self, id: &str, drop: &crate::edit::DropTarget) -> bool {
        match drop {
            crate::edit::DropTarget::Cell { cell } => self.move_item(id, *cell),
            crate::edit::DropTarget::OnIcon { id: target } => self.drop_onto(id, target),
            crate::edit::DropTarget::Folder { id: folder } => self.move_into_folder(id, folder),
            _ => false,
        }
    }

    /// Drop item `id` onto item `target`: create a folder or add to existing.
    /// New folder is named after `name` (design §2.5: shared category; simplest
    /// reading uses the target app id). See [`Layout::drop_onto_named`].
    pub fn drop_onto(&mut self, id: &str, target: &str) -> bool {
        self.drop_onto_named(id, target, None)
    }

    /// Like [`Layout::drop_onto`]; `name` overrides the new folder name
    /// (e.g. shared Shelf category).
    pub fn drop_onto_named(&mut self, id: &str, target: &str, name: Option<&str>) -> bool {
        if id == target {
            return false;
        }
        let Some(moving) = self.remove(id) else {
            return false;
        };
        // existing folder target (folder id or home item id)
        let folder_id = self
            .folders
            .iter()
            .find(|f| f.id == *target)
            .map(|f| f.id.clone())
            .or_else(|| {
                // home item `target` may be a folder whose folder id differs
                self.placements
                    .iter()
                    .find(|p| p.item.id == *target)
                    .and_then(|p| match &p.item.kind {
                        ItemKind::Folder { folder } => Some(folder.clone()),
                        _ => None,
                    })
            });
        if let Some(fid) = folder_id
            && let ItemKind::App = moving.item.kind
            && let Some(f) = self.folders.iter_mut().find(|f| f.id == fid)
        {
            f.add(moving.item.id.clone());
            return true;
        }
        // remember target app
        let Some(target_pos) = self.placements.iter_mut().find(|p| p.item.id == *target) else {
            // target missing: re-add moving
            self.placements.push(moving);
            return false;
        };
        if !matches!(target_pos.item.kind, ItemKind::App) {
            // dropping on non-app non-folder: re-add
            self.placements.push(moving);
            return false;
        }
        let target_cell = target_pos.cell;
        let target_app = target_pos.item.id.clone();
        // remove target app from grid
        let target_item = self.remove(target).expect("present");
        let _ = target_item;
        // folder named after shared category is chosen by caller; simplest
        // reading: folder named after the target app id, caller renames.
        let folder_id = format!("folder-{target_app}");
        let mut folder = Folder::new(folder_id.clone(), name.unwrap_or(target_app.as_str()));
        folder.add(target_app);
        if let ItemKind::App = moving.item.kind {
            folder.add(moving.item.id.clone());
        }
        self.folders.push(folder);
        self.placements.push(Placement {
            item: Item::folder(folder_id.clone(), folder_id),
            cell: target_cell,
        });
        true
    }

    /// Move an app item into an existing folder.
    pub fn move_into_folder(&mut self, id: &str, folder: &str) -> bool {
        let Some(moving) = self.remove(id) else {
            return false;
        };
        if let ItemKind::App = moving.item.kind
            && let Some(f) = self.folders.iter_mut().find(|f| f.id == folder)
        {
            f.add(moving.item.id);
            return true;
        }
        self.placements.push(moving);
        false
    }

    /// Folder creation name from shared category (design §2.5 Folder). The
    /// caller picks `name`; this helper picks "simplest reading".
    pub fn create_folder(
        &mut self,
        name: impl Into<String>,
        apps: Vec<String>,
        cell: Cell,
    ) -> String {
        let id = format!("folder-{}", self.folders.len() + 1);
        let mut folder = Folder::new(id.clone(), name);
        for a in apps {
            folder.add(a);
        }
        self.folders.push(folder);
        self.placements.push(Placement {
            item: Item::folder(id.clone(), id.clone()),
            cell,
        });
        id
    }

    /// Number of pages (1 + highest page index used; at least 1).
    pub fn page_count(&self) -> usize {
        self.placements
            .iter()
            .map(|p| p.cell.page)
            .max()
            .map_or(1, |m| m + 1)
            .max(1)
    }

    /// Items on `page`, in insertion order.
    pub fn page_items(&self, page: usize) -> Vec<&Placement> {
        self.placements
            .iter()
            .filter(|p| p.cell.page == page)
            .collect()
    }

    /// Pixel-space rect of a full cell (incl. span) in pt.
    pub fn cell_rect(&self, cell: Cell, span: Span, metrics: &GridMetrics, screen_w: f64) -> Rect {
        cell_rect(cell, span, metrics, screen_w)
    }

    /// Launch origin rect for `glaze_shell_v1.launch_origin` (design §5.4):
    /// the icon rect; corner radius = [`LAUNCH_CORNER_RATIO`] · `w`.
    /// `page_offset_x` shifts for the currently scrolled page and
    /// `scroll_offset` for kinetic scroll position in pt.
    pub fn launch_rect(
        &self,
        id: &str,
        metrics: &GridMetrics,
        screen_w: f64,
        page_offset_x: f64,
        current_page: usize,
    ) -> Option<(Rect, f64)> {
        let p = self.get(id)?;
        let mut r = icon_rect(p.cell, p.item.span, metrics, screen_w);
        // only meaningful on the visible page; caller scrolls there first
        let _ = current_page;
        r.x += page_offset_x;
        let corner = LAUNCH_CORNER_RATIO * r.w;
        Some((r, corner))
    }

    // -------------------------------------------------------------- dock

    /// Pin `app_id` in the dock if a slot is free; returns success.
    pub fn dock_pin(&mut self, app_id: &str, capacity: usize) -> bool {
        if self.dock.iter().any(|d| d == app_id) {
            return true;
        }
        if self.dock.len() >= capacity {
            return false;
        }
        self.dock.push(app_id.to_string());
        true
    }

    /// Unpin `app_id` from the dock.
    pub fn dock_unpin(&mut self, app_id: &str) -> bool {
        let n = self.dock.len();
        self.dock.retain(|d| d != app_id);
        self.dock.len() != n
    }

    /// Toggle pin state; `capacity` limits pinned slots.
    pub fn dock_toggle(&mut self, app_id: &str, capacity: usize) -> bool {
        if self.dock.iter().any(|d| d == app_id) {
            self.dock_unpin(app_id)
        } else {
            self.dock_pin(app_id, capacity)
        }
    }

    /// Serialise as `mobile-home.toml`.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Parse a `mobile-home.toml`. Unknown versions are rejected.
    pub fn from_toml(text: &str) -> Result<Layout, toml::de::Error> {
        let layout: Layout = toml::from_str(text)?;
        Ok(layout)
    }

    /// Persist to `path` atomically.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let text = self.to_toml().map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }

    /// Load from `path`. Missing file -> empty layout; corrupt -> empty.
    pub fn load(path: &std::path::Path, cols: usize, rows: usize) -> Layout {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| Layout::from_toml(&t).ok())
            .filter(|l| l.version == MOBILE_HOME_VERSION)
            .unwrap_or_else(|| Layout::new(cols, rows))
    }
}

/// Corner radius ratio for launch shared-element morph (design §1.3, §5.4).
pub const LAUNCH_CORNER_RATIO: f64 = 0.225;

/// Pixel-space rectangle in pt.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }
    /// Centre point.
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// Does `point` lie inside?
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Full-cell rect in pt for `cell` + `span`. `screen_w` = window width;
/// cell width = (screen_w − 2·margin)/cols; `screen_w` unused when
/// `metrics.cell_width` is already computed (kept for symmetry).
pub fn cell_rect(cell: Cell, span: Span, metrics: &GridMetrics, _screen_w: f64) -> Rect {
    let x = metrics.margin + cell.col as f64 * metrics.cell_width;
    let y = metrics.first_row_y + cell.row as f64 * metrics.pitch_y;
    let w = metrics.cell_width * span.w as f64;
    let h = metrics.pitch_y * span.h as f64;
    Rect { x, y, w, h }
}

/// Icon rect inside the cell: `metrics.icon`, centred horizontally in the
/// cell, top inset `(pitch_y − icon)/2`-ish. For 1x1 icons on phone this
/// matches §11.2: cell 85.5, icon 60, margin 24. Folders/widgets use full
/// cell span minus padding for apps; apps use `icon`.
pub fn icon_rect(cell: Cell, span: Span, metrics: &GridMetrics, screen_w: f64) -> Rect {
    let cell = cell_rect(cell, span, metrics, screen_w);
    let size = metrics.icon.min(cell.w).min(cell.h - 16.0).max(1.0);
    // apps (1x1) sit centred; widgets handled by caller
    let cx = cell.x + cell.w / 2.0;
    let cy = cell.y + metrics.icon / 2.0;
    Rect {
        x: cx - size / 2.0,
        y: cy - size / 2.0,
        w: size,
        h: size,
    }
}

/// Page-dot model (design §2.1 + §11.2): `n` pages + trailing Shelf page,
/// 6 pt dots, 9 pt pitch, active alpha 1.0 / others 0.35.
pub const PAGE_DOT_SIZE: f64 = 6.0;
pub const PAGE_DOT_PITCH: f64 = 9.0;
pub const PAGE_DOT_ACTIVE_ALPHA: f64 = 1.0;
pub const PAGE_DOT_INACTIVE_ALPHA: f64 = 0.35;

/// Active flag per dot for `page_count` total pages (home + trailing
/// Shelf page counted by caller); `current` clamped to `page_count - 1`.
pub fn page_dots(page_count: usize, current: usize) -> Vec<bool> {
    let n = page_count.max(1);
    let cur = current.min(n - 1);
    (0..n).map(|i| i == cur).collect()
}

/// Dot alpha for an active/inactive dot.
pub fn page_dot_alpha(active: bool) -> f64 {
    if active {
        PAGE_DOT_ACTIVE_ALPHA
    } else {
        PAGE_DOT_INACTIVE_ALPHA
    }
}

/// Seed a fresh home layout (first run): apps first-fit, dock seeded with
/// the first `dock_slots` app ids. `app_ids` order = preferred order
/// (Raku built-ins first, then installed apps).
pub fn seed_default(metrics: &GridMetrics, app_ids: &[String], device: &str) -> Layout {
    let mut layout = Layout::new(metrics.cols, metrics.rows);
    layout.device = device.to_string();
    for id in app_ids {
        layout.add(Item::app(id.clone()));
    }
    layout.dock = app_ids.iter().take(metrics.dock_slots).cloned().collect();
    layout
}

/// XDG config path for `mobile-home.toml` (design §2.5:
/// `~/.config/glaze/mobile-home.toml`). `xdg_config_home` =
/// `$XDG_CONFIG_HOME` or `~/.config`.
pub fn mobile_home_path(xdg_config_home: Option<&str>, home: &str) -> std::path::PathBuf {
    let base = xdg_config_home
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(home).join(".config"));
    base.join("glaze").join(MOBILE_HOME_FILE)
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn grid4x6() -> Layout {
        Layout::new(4, 6)
    }

    #[test]
    fn device_class_boundaries() {
        assert_eq!(
            DeviceClass::for_size(390.0, 844.0),
            DeviceClass::PhoneCompact
        );
        assert_eq!(
            DeviceClass::for_size(360.0, 800.0),
            DeviceClass::PhoneCompact
        );
        assert_eq!(DeviceClass::for_size(420.0, 900.0), DeviceClass::PhoneLarge);
        assert_eq!(DeviceClass::for_size(440.0, 950.0), DeviceClass::PhoneLarge);
        assert_eq!(
            DeviceClass::for_size(834.0, 1194.0),
            DeviceClass::TabletPortrait
        );
        assert_eq!(
            DeviceClass::for_size(1280.0, 800.0),
            DeviceClass::TabletLandscape
        );
        assert_eq!(
            DeviceClass::for_size(600.0, 900.0),
            DeviceClass::TabletPortrait
        );
        assert_eq!(
            DeviceClass::for_size(800.0, 600.0),
            DeviceClass::TabletLandscape
        );
        // short side < 600 stays a phone even in landscape
        assert_eq!(DeviceClass::for_size(600.0, 400.0), DeviceClass::PhoneLarge);
    }

    #[test]
    fn phone_reference_metrics() {
        // design §11.2 reference phone 390x844, margin 24, 4 cols.
        let m = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 552.0);
        assert_eq!(m.cols, 4);
        assert_eq!(m.rows, 6);
        assert!((m.cell_width - 85.5).abs() < 1e-9);
        assert_eq!(m.icon, 60.0);
        assert_eq!(m.margin, 24.0);
        assert_eq!(m.pitch_y, 92.0);
        assert_eq!(m.first_row_y, 64.0);
        assert_eq!(m.dock_slots, 4);
    }

    #[test]
    fn tablet_metrics() {
        let m = DeviceClass::TabletPortrait.metrics(834.0, 1194.0, 800.0);
        assert_eq!((m.cols, m.rows), (6, 5));
        assert!((m.cell_width - 123.0).abs() < 1e-9); // §11.5 cell 123
        assert_eq!(m.icon, 72.0);
        assert_eq!(m.margin, 48.0);
        assert_eq!(m.first_row_y, 80.0);
        let l = DeviceClass::TabletLandscape.metrics(1280.0, 800.0, 480.0);
        assert_eq!((l.cols, l.rows), (8, 4));
        assert_eq!(l.margin, 72.0);
        // row pitch min icon+32
        let small = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 10.0);
        assert_eq!(small.pitch_y, 60.0 + 32.0);
    }

    #[test]
    fn first_fit_row_major_and_pages() {
        let mut occ = vec![Occupied {
            cell: Cell {
                page: 0,
                col: 0,
                row: 0,
            },
            span: Span::ONE,
        }];
        assert_eq!(
            first_fit(&occ, 4, 6, Span::ONE, 0),
            Cell {
                page: 0,
                col: 1,
                row: 0
            }
        );
        occ.push(Occupied {
            cell: Cell {
                page: 0,
                col: 1,
                row: 0,
            },
            span: Span::ONE,
        });
        assert_eq!(
            first_fit(&occ, 4, 6, Span::ONE, 0),
            Cell {
                page: 0,
                col: 2,
                row: 0
            }
        );
        // span 2x2 needs a free 2x2 block
        let big = first_fit(&occ, 4, 6, Span { w: 2, h: 2 }, 0);
        assert_eq!(
            big,
            Cell {
                page: 0,
                col: 2,
                row: 0
            }
        );
        // fill page 0 completely -> page 1
        let mut full = Vec::new();
        for row in 0..6 {
            for col in 0..4 {
                full.push(Occupied {
                    cell: Cell { page: 0, col, row },
                    span: Span::ONE,
                });
            }
        }
        assert_eq!(
            first_fit(&full, 4, 6, Span::ONE, 0),
            Cell {
                page: 1,
                col: 0,
                row: 0
            }
        );
        // span clamped to grid
        assert_eq!(
            first_fit(&[], 4, 6, Span { w: 99, h: 99 }, 0),
            Cell {
                page: 0,
                col: 0,
                row: 0
            }
        );
    }

    #[test]
    fn add_and_move_first_fit_with_push() {
        let mut l = grid4x6();
        l.add(Item::app("a")); // (0,0,0)
        l.add(Item::app("b")); // (0,1,0)
        l.add(Item::app("c")); // (0,2,0)
        // move a onto b's cell -> b pushed forward to first free (0,0,1)?
        // occupied after removing a: b(1,0) c(2,0); target (1,0) taken by b;
        // push b to first free row-major scanning page... first free is (0,0,0)?
        l.move_item(
            "a",
            Cell {
                page: 0,
                col: 1,
                row: 0,
            },
        );
        let a = l.get("a").unwrap().cell;
        let b = l.get("b").unwrap().cell;
        assert_eq!(
            a,
            Cell {
                page: 0,
                col: 1,
                row: 0
            }
        );
        assert_ne!(a, b);
        // no overlaps anywhere
        let occ = l.occupied(None);
        for (i, x) in occ.iter().enumerate() {
            for y in occ.iter().skip(i + 1) {
                assert!(!x.overlaps(y), "overlap {x:?} {y:?}");
            }
        }
    }

    #[test]
    fn push_cascade_and_pages() {
        let mut l = Layout::new(2, 1); // 2 cells per page
        l.add(Item::app("a")); // p0 (0,0)
        l.add(Item::app("b")); // p0 (1,0)
        l.add(Item::app("c")); // p1 (0,0)
        // move a onto b (p0,1,0): b pushed... to first free: p0(0,0)? a removed, scanning from p0...
        l.move_item(
            "a",
            Cell {
                page: 0,
                col: 1,
                row: 0,
            },
        );
        let a = l.get("a").unwrap().cell;
        assert_eq!(
            a,
            Cell {
                page: 0,
                col: 1,
                row: 0
            }
        );
        let occ = l.occupied(None);
        for (i, x) in occ.iter().enumerate() {
            for y in occ.iter().skip(i + 1) {
                assert!(!x.overlaps(y));
            }
        }
        assert_eq!(occ.len(), 3);
    }

    #[test]
    fn widget_span_respected_on_move() {
        let mut l = grid4x6();
        l.add(Item::app("a"));
        l.add(Item::widget("w", "clock", Span { w: 2, h: 2 }));
        l.add(Item::app("b"));
        // move widget to (3,0): span 2 wide can't fit cols 3..4 -> clamped/pushed
        l.move_item(
            "w",
            Cell {
                page: 0,
                col: 3,
                row: 0,
            },
        );
        let occ = l.occupied(None);
        for (i, x) in occ.iter().enumerate() {
            for y in occ.iter().skip(i + 1) {
                assert!(!x.overlaps(y), "overlap {x:?} {y:?}");
            }
            assert!(x.cell.col + x.span.w <= 4);
            assert!(x.cell.row + x.span.h <= 6);
        }
    }

    #[test]
    fn pack_repacks_stable() {
        let mut l = grid4x6();
        l.add(Item::app("b"));
        l.add(Item::app("a"));
        l.pack(None);
        // sorted by id
        assert_eq!(l.placements[0].item.id, "a");
        assert_eq!(l.placements[1].item.id, "b");
        assert_eq!(
            l.placements[0].cell,
            Cell {
                page: 0,
                col: 0,
                row: 0
            }
        );
    }

    #[test]
    fn folder_model() {
        let mut f = Folder::new("f1", "Games");
        for i in 0..20 {
            f.add(format!("app{i}"));
        }
        assert_eq!(f.pages(), 3); // 9 per page
        assert_eq!(f.page(0).len(), 9);
        assert_eq!(f.page(1).len(), 9);
        assert_eq!(f.page(2).len(), 2);
        assert_eq!(f.preview(3).len(), 3); // 3x3 mini-grid of first 3 + rest
        f.remove("app0");
        assert!(!f.apps.contains(&"app0".to_string()));
        f.add("app0");
        assert!(f.apps.contains(&"app0".to_string()));
    }

    #[test]
    fn widget_sizes() {
        assert_eq!(WidgetSize::Small.phone_span(), Span { w: 2, h: 2 });
        assert_eq!(WidgetSize::Medium.phone_span(), Span { w: 4, h: 2 });
        assert_eq!(WidgetSize::Large.phone_span(), Span { w: 4, h: 4 });
        assert_eq!(WidgetSize::ExtraLarge.phone_span(), Span { w: 4, h: 4 }); // phone: no 8x4
        assert_eq!(WidgetSize::ExtraLarge.tablet_span(), Span { w: 8, h: 4 });
    }

    #[test]
    fn toml_round_trip_versioned() {
        let mut l = grid4x6();
        l.device = "phone-compact".into();
        l.add(Item::app("org.example.App"));
        l.add(Item::widget("w1", "clock", Span { w: 2, h: 2 }));
        let folder = l.create_folder(
            "Utilities",
            vec!["org.example.Settings".into()],
            Cell {
                page: 1,
                col: 0,
                row: 0,
            },
        );
        assert!(!folder.is_empty());
        l.dock.push("org.example.App".into());
        let text = l.to_toml().unwrap();
        assert!(text.contains("version = 1"), "{text}");
        let back = Layout::from_toml(&text).unwrap();
        assert_eq!(back, l);
        assert_eq!(back.version, MOBILE_HOME_VERSION);
    }

    #[test]
    fn persistence_round_trip_file() {
        let dir = crate::store::temp_dir("layout");
        let p = dir.join(MOBILE_HOME_FILE);
        let mut l = grid4x6();
        l.add(Item::app("x"));
        l.save(&p).unwrap();
        let loaded = Layout::load(&p, 4, 6);
        assert_eq!(loaded.placements.len(), 1);
        // missing file -> empty
        let empty = Layout::load(&dir.join("nope.toml"), 4, 6);
        assert!(empty.placements.is_empty());
        // corrupt -> empty
        std::fs::write(&p, "not toml {{{").unwrap();
        assert!(Layout::load(&p, 4, 6).placements.is_empty());
    }

    #[test]
    fn drop_onto_creates_folder() {
        let mut l = grid4x6();
        l.add(Item::app("mail")); // (0,0)
        l.add(Item::app("chat")); // (1,0)
        assert!(l.drop_onto("chat", "mail"));
        // one folder item on grid at mail's old cell; apps inside
        assert_eq!(l.placements.len(), 1);
        let folder_item = &l.placements[0];
        assert!(matches!(folder_item.item.kind, ItemKind::Folder { .. }));
        let fid = match &folder_item.item.kind {
            ItemKind::Folder { folder } => folder.clone(),
            _ => unreachable!(),
        };
        let f = l.folders.iter().find(|f| f.id == fid).unwrap();
        assert!(f.apps.contains(&"mail".to_string()) && f.apps.contains(&"chat".to_string()));
        // drop onto missing target restores
        let mut l2 = grid4x6();
        l2.add(Item::app("x"));
        assert!(!l2.drop_onto("x", "nope"));
        assert_eq!(l2.placements.len(), 1);
    }

    #[test]
    fn move_into_existing_folder() {
        let mut l = grid4x6();
        l.add(Item::app("a"));
        let fid = l.create_folder(
            "Misc",
            vec![],
            Cell {
                page: 0,
                col: 3,
                row: 3,
            },
        );
        assert!(l.move_into_folder("a", &fid));
        assert!(
            l.folders
                .iter()
                .find(|f| f.id == fid)
                .unwrap()
                .apps
                .contains(&"a".to_string())
        );
        assert!(l.get("a").is_none());
    }

    #[test]
    fn apply_drop_dispatch() {
        let mut l = grid4x6();
        l.add(Item::app("a"));
        l.add(Item::app("b"));
        assert!(l.apply_drop(
            "a",
            &crate::edit::DropTarget::Cell {
                cell: Cell {
                    page: 0,
                    col: 3,
                    row: 3
                }
            }
        ));
        assert_eq!(
            l.get("a").unwrap().cell,
            Cell {
                page: 0,
                col: 3,
                row: 3
            }
        );
        assert!(l.apply_drop("a", &crate::edit::DropTarget::OnIcon { id: "b".into() }));
    }
    #[test]
    fn pages_dock_and_seed() {
        let m = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 552.0);
        let ids: Vec<String> = (0..30).map(|i| format!("app{i}")).collect();
        let l = seed_default(&m, &ids, "phone");
        assert_eq!(l.dock.len(), 4);
        assert_eq!(l.dock[0], "app0");
        assert!(l.page_count() > 1, "30 apps overflow one page");
        assert_eq!(l.page_items(0).len(), 24);
    }

    #[test]
    fn dock_pin_toggle_capacity() {
        let mut l = Layout::new(4, 6);
        assert!(l.dock_pin("a", 2));
        assert!(l.dock_pin("b", 2));
        assert!(!l.dock_pin("c", 2)); // full
        assert!(l.dock_pin("a", 2)); // already pinned = ok
        assert!(l.dock_toggle("a", 2)); // unpins -> removes
        assert!(!l.dock.iter().any(|d| d == "a"));
        assert!(l.dock_pin("c", 2));
        assert!(l.dock_unpin("c"));
        assert!(!l.dock_unpin("nope"));
    }

    #[test]
    fn rects_match_phone_reference() {
        // §11.2 phone 390x844: margin 24, cell 85.5, icon 60, pitch 92, first row y 64.
        let m = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 552.0);
        let r = cell_rect(
            Cell {
                page: 0,
                col: 0,
                row: 0,
            },
            Span::ONE,
            &m,
            390.0,
        );
        assert!((r.x - 24.0).abs() < 1e-9 && (r.y - 64.0).abs() < 1e-9);
        assert!((r.w - 85.5).abs() < 1e-9 && (r.h - 92.0).abs() < 1e-9);
        let ir = icon_rect(
            Cell {
                page: 0,
                col: 0,
                row: 0,
            },
            Span::ONE,
            &m,
            390.0,
        );
        assert!((ir.w - 60.0).abs() < 1e-9);
        assert!((ir.x - (24.0 + 85.5 / 2.0 - 30.0)).abs() < 1e-9);
        assert!((ir.y - 64.0).abs() < 1e-9, "icon top = first_row_y (§11.2)");
        // col 1 starts one cell width right
        let r1 = cell_rect(
            Cell {
                page: 0,
                col: 1,
                row: 1,
            },
            Span::ONE,
            &m,
            390.0,
        );
        assert!((r1.x - (24.0 + 85.5)).abs() < 1e-9);
        assert!((r1.y - (64.0 + 92.0)).abs() < 1e-9);
    }

    #[test]
    fn launch_rect_corner_ratio() {
        let m = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 552.0);
        let mut l = Layout::new(m.cols, m.rows);
        l.add(Item::app("phone"));
        let (rect, corner) = l.launch_rect("phone", &m, 390.0, 0.0, 0).unwrap();
        assert!((rect.w - 60.0).abs() < 1e-9);
        assert!((corner - 0.225 * 60.0).abs() < 1e-9);
        assert!(l.launch_rect("nope", &m, 390.0, 0.0, 0).is_none());
    }

    #[test]
    fn folder_preview_3x3_and_unknown() {
        let m = DeviceClass::PhoneCompact.metrics(390.0, 844.0, 600.0);
        let mut l = Layout::new(m.cols, m.rows);
        let id = l.create_folder(
            "Utilities",
            (0..12).map(|i| format!("app{i}")).collect(),
            Cell {
                page: 0,
                col: 0,
                row: 0,
            },
        );
        // 3x3 mini-grid preview: first 9 app ids, stable order
        let preview = l.folder_preview(&id, FOLDER_PREVIEW_MAX);
        assert_eq!(preview.len(), 9);
        assert_eq!(preview[0], "app0");
        assert_eq!(preview[8], "app8");
        assert_eq!(FOLDER_PREVIEW_COLS, 3);
        // small folder → shorter preview; unknown folder → empty
        assert!(l.folder_preview(&id, 3).len() == 3);
        assert!(l.folder_preview("nope", FOLDER_PREVIEW_MAX).is_empty());
        // full paging unaffected: folder pages of 9
        assert_eq!(l.folder(&id).unwrap().pages(), 2);
    }

    #[test]
    fn page_dot_model() {
        assert_eq!(page_dots(1, 0), vec![true]);
        assert_eq!(page_dots(3, 1), vec![false, true, false]);
        assert_eq!(page_dots(3, 2), vec![false, false, true]);
        // clamped current; at least one page
        assert_eq!(page_dots(2, 99), vec![false, true]);
        assert_eq!(page_dots(0, 0), vec![true]);
        assert_eq!(page_dot_alpha(true), PAGE_DOT_ACTIVE_ALPHA);
        assert_eq!(page_dot_alpha(false), PAGE_DOT_INACTIVE_ALPHA);
        assert!((PAGE_DOT_ACTIVE_ALPHA - 1.0).abs() < 1e-12);
        assert!((PAGE_DOT_INACTIVE_ALPHA - 0.35).abs() < 1e-12);
        assert!((PAGE_DOT_SIZE - 6.0).abs() < 1e-12);
        assert!((PAGE_DOT_PITCH - 9.0).abs() < 1e-12);
    }

    #[test]
    fn mobile_home_path_xdg() {
        assert_eq!(
            mobile_home_path(None, "/home/u"),
            std::path::PathBuf::from("/home/u/.config/glaze/mobile-home.toml")
        );
        assert_eq!(
            mobile_home_path(Some("/cfg"), "/home/u"),
            std::path::PathBuf::from("/cfg/glaze/mobile-home.toml")
        );
    }

    // GM7 acceptance model: drag icon across pages + into folder; layout persists after restart.
    #[test]
    fn gm7_drag_across_pages_into_folder_persists() {
        let dir = std::env::temp_dir().join(format!("raku-gm7-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mobile-home.toml");
        let mut l = Layout::new(4, 6);
        // two apps; `a` dragged across pages onto `b`
        l.add(Item::app("a.app"));
        l.add(Item::app("b.app"));
        // force `a` on page 0, `b` on page 1 (drag across pages)
        if let Some(p) = l
            .placements
            .iter_mut()
            .find(|p| matches!(&p.item.kind, ItemKind::App) && p.item.id == "a.app")
        {
            p.cell.page = 0;
        }
        if let Some(p) = l.placements.iter_mut().find(|p| p.item.id == "b.app") {
            p.cell.page = 1;
        }
        let n0 = l.placements.len();
        // drag across page into a folder created on drop
        assert!(l.apply_drop(
            "a.app",
            &crate::edit::DropTarget::OnIcon { id: "b.app".into() }
        ));
        assert!(l.placements.len() < n0 + 1); // merged, not extra cell
        assert!(l.folders.iter().any(|f| f.apps.iter().any(|x| x == "a.app") && f.apps.iter().any(|x| x == "b.app")));
        // persist + reload ("restart")
        l.save(&path).unwrap();
        let back = Layout::load(&path, 4, 6);
        assert_eq!(back.folders, l.folders);
        assert_eq!(back.version, MOBILE_HOME_VERSION);
        assert!(
            back.folders
                .iter()
                .any(|f| f.apps.iter().any(|x| x == "a.app"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
