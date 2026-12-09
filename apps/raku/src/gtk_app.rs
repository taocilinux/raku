//! GTK4 + gtk4-layer-shell home screen (GM2; glass chrome, matugen-style icons).
//!
//! Feature `gtk`, off by default. Layer-shell background surface; home
//! grid + pages + dock + folders from `raku-core::layout`; launch via
//! `raku_core::apps::launch` (+ external `glaze_shell_v1.launch_origin` /
//! xdg-activation when available — `docs/external/gm2-launch.md`, external).
//! Portable logic is tested in `raku-core`; this layer only binds widgets.
//!
//! NOTE: not compile-verified on hosts without GTK4 + gtk4-layer-shell.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, GestureDrag,
    Grid, Image, Label, Orientation, Popover, ScrolledWindow,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use raku_core::apps::{self, AppId};
use raku_core::desktop::{self, AppEntry};
use raku_core::icons::{self, IconScheme};
use raku_core::layout::{self, Cell, DeviceClass, GridMetrics, ItemKind, Layout};
use raku_core::theme::{ColorScheme, chrome};

const APP_ID: &str = "dev.taoci.Raku";

struct ShellState {
    layout: Layout,
    registry: Vec<AppEntry>,
    metrics: GridMetrics,
    current_page: usize,
    /// pages per current render
    page_count: usize,
    /// GM3 navigation: app stack / switcher / back (`raku-core::nav`).
    nav: raku_core::nav::AppNav,
    /// App-icon colours from the wallpaper (matugen style, design §1.6).
    icon_scheme: IconScheme,
    icon_dirs: Vec<PathBuf>,
    icon_cache: PathBuf,
}

/// Run the shell (blocking).
pub fn run() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Raku")
        .decorated(false)
        .build();

    // ---- layer shell: background home, anchored all edges ------------
    window.init_layer_shell();
    window.set_layer(Layer::Background);
    window.set_namespace(Some("raku"));
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_exclusive_zone(0);
    for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
        window.set_anchor(edge, true);
    }

    let wallpaper = wallpaper_path();
    let look = wallpaper.as_deref().and_then(wallpaper_look);
    let status_ink = look.map(|l| l.1).unwrap_or(chrome::ON_WALLPAPER);
    install_css(&window, wallpaper.as_deref(), status_ink);

    // ---- state --------------------------------------------------------
    let home_path = home_path();
    let registry = scan_apps();
    let (w, h) = monitor_size().unwrap_or((390.0, 844.0));
    let class = DeviceClass::for_size(w, h);
    let metrics = class.metrics(w, h, h - 64.0 - 92.0 - 34.0 - 108.0);

    let mut layout = Layout::load(&home_path, metrics.cols, metrics.rows);
    if layout.placements.is_empty() {
        layout = seed_layout(&metrics, &registry);
        let _ = layout.save(&home_path);
    }

    let state = Rc::new(RefCell::new(ShellState {
        layout,
        registry,
        metrics,
        current_page: 0,
        page_count: 1,
        nav: raku_core::nav::AppNav::new(),
        icon_scheme: look.map(|l| l.0).unwrap_or_else(IconScheme::fallback),
        icon_dirs: icon_dirs(),
        icon_cache: cache_dir().join("icons"),
    }));

    // ---- root ---------------------------------------------------------
    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("raku-root");

    root.append(&status_bar());

    // pages
    let scrolled = ScrolledWindow::new();
    scrolled.set_kinetic_scrolling(false); // we drive paging manually
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    scrolled.set_policy(gtk4::PolicyType::External, gtk4::PolicyType::Never);
    let pages_box = GtkBox::new(Orientation::Horizontal, 0);
    scrolled.set_child(Some(&pages_box));
    root.append(&scrolled);

    // page dots (design §2.1: 6pt dots, 9pt pitch; incl. trailing Shelf page)
    let dots_box = GtkBox::new(
        Orientation::Horizontal,
        (layout::PAGE_DOT_PITCH - layout::PAGE_DOT_SIZE) as i32,
    );
    dots_box.set_halign(gtk4::Align::Center);
    root.append(&dots_box);

    // search pill
    let dots_row = GtkBox::new(Orientation::Horizontal, 8);
    dots_row.set_halign(gtk4::Align::Center);
    dots_row.set_margin_top(4);
    let search = Button::with_label("Search");
    search.add_css_class("raku-search-pill");
    dots_row.append(&search);
    root.append(&dots_row);

    // dock
    let dock = GtkBox::new(Orientation::Horizontal, 8);
    dock.add_css_class("raku-dock");
    dock.set_halign(gtk4::Align::Center);
    dock.set_margin_bottom(8);
    root.append(&dock);

    window.set_child(Some(&root));

    // render
    let render = {
        let state = state.clone();
        let pages_box = pages_box.clone();
        let dock = dock.clone();
        let scrolled = scrolled.clone();
        let dots_box = dots_box.clone();
        Rc::new(move || {
            render_pages(&state, &pages_box, &scrolled);
            render_dock(&state, &dock);
            render_dots(&state, &dots_box);
        })
    };

    // ---- paging: 1:1 drag, then a PAGE spring that any new drag grabs mid-flight
    let page_anim: Rc<RefCell<Option<raku_core::motion::Spring>>> = Rc::new(RefCell::new(None));
    {
        let adj = scrolled.hadjustment();
        let page_anim = page_anim.clone();
        let state = state.clone();
        let dots_box = dots_box.clone();
        let last = Rc::new(RefCell::new(None::<i64>));
        scrolled.add_tick_callback(move |_, clock| {
            let now = clock.frame_time();
            let dt = last
                .borrow_mut()
                .replace(now)
                .map(|p| ((now - p) as f64 / 1e6).clamp(0.0, 0.05))
                .unwrap_or(0.0);
            let mut anim = page_anim.borrow_mut();
            if let Some(sp) = anim.as_mut() {
                sp.advance(dt);
                let (x, _) = sp.value();
                adj.set_value(x);
                if sp.settled(0.5, 0.05, 60.0) {
                    adj.set_value(sp.target);
                    *anim = None;
                }
            }
            drop(anim);
            // dots follow the nearest page live, not only after the snap
            let page_w = adj.page_size().max(1.0);
            let page = (adj.value() / page_w).round().max(0.0) as usize;
            if page != state.borrow().current_page {
                state.borrow_mut().current_page = page;
                render_dots(&state, &dots_box);
            }
            glib::ControlFlow::Continue
        });
    }
    let go_to_page = {
        let adj = scrolled.hadjustment();
        let page_anim = page_anim.clone();
        let state = state.clone();
        Rc::new(move |page: usize, velocity_pt_per_s: f64| {
            let pages = state.borrow().page_count.max(1);
            let page_w = adj.page_size().max(1.0);
            let target = page.min(pages - 1) as f64 * page_w;
            let mut anim = page_anim.borrow_mut();
            match anim.as_mut() {
                Some(sp) if velocity_pt_per_s == 0.0 => sp.retarget(target),
                _ => {
                    *anim = Some(raku_core::motion::Spring::with_velocity(
                        raku_core::motion::PAGE,
                        adj.value(),
                        velocity_pt_per_s,
                        target,
                    ))
                }
            }
        })
    };
    {
        let drag = GestureDrag::new();
        // capture phase so the ScrolledWindow's own pan never runs alongside ours
        drag.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let state = state.clone();
        let adj: Adjustment = scrolled.hadjustment();
        let start_val = Rc::new(RefCell::new(0.0_f64));
        let start_page = Rc::new(RefCell::new(0_usize));
        let tracker = Rc::new(RefCell::new(raku_core::motion::VelocityTracker::new(16)));
        let claimed = Rc::new(std::cell::Cell::new(false));
        drag.connect_drag_begin({
            let claimed = claimed.clone();
            let start_val = start_val.clone();
            let start_page = start_page.clone();
            let tracker = tracker.clone();
            let adj = adj.clone();
            let page_anim = page_anim.clone();
            move |_, _, _| {
                claimed.set(false);
                // grab the page where it is, even mid-snap
                *page_anim.borrow_mut() = None;
                let v = adj.value();
                *start_val.borrow_mut() = v;
                let page_w = adj.page_size().max(1.0);
                *start_page.borrow_mut() = (v / page_w).round().max(0.0) as usize;
                let mut t = tracker.borrow_mut();
                t.clear();
                t.push(now_ms(), v);
            }
        });
        drag.connect_drag_update({
            let adj = adj.clone();
            let start_val = start_val.clone();
            let tracker = tracker.clone();
            let claimed = claimed.clone();
            move |g, dx, dy| {
                if !claimed.get() {
                    if dx.abs() < 6.0 || dx.abs() < dy.abs() {
                        return;
                    }
                    // a horizontal swipe: take it from the icon buttons
                    g.set_state(gtk4::EventSequenceState::Claimed);
                    claimed.set(true);
                }
                let base = *start_val.borrow();
                let upper = (adj.upper() - adj.page_size()).max(0.0);
                let v = (base - dx).clamp(0.0, upper);
                adj.set_value(v);
                tracker.borrow_mut().push(now_ms(), v);
            }
        });
        // release (or an icon button stealing the touch) always lands on a page, never part-way
        let finish = {
            let go_to_page = go_to_page.clone();
            let claimed = claimed.clone();
            Rc::new(move || {
                let page_w = adj.page_size().max(1.0);
                let cur = adj.value();
                let velocity_pt_per_ms = if claimed.get() { tracker.borrow().velocity(100.0) } else { 0.0 };
                tracker.borrow_mut().clear();
                let pages = state.borrow().page_count.max(1);
                let target = raku_core::motion::snap_page(
                    cur,
                    velocity_pt_per_ms,
                    page_w,
                    *start_page.borrow(),
                    pages,
                    raku_core::motion::PROJECT_R_NORMAL,
                );
                go_to_page(target, velocity_pt_per_ms * 1000.0);
                claimed.set(false);
            })
        };
        drag.connect_drag_end({
            let finish = finish.clone();
            move |_, _, _| finish()
        });
        drag.connect_cancel(move |_, _| finish());
        scrolled.add_controller(drag);
    }
    // dev hook: write "+1" or "-1" to $XDG_RUNTIME_DIR/raku-page to page without touch (screenshots)
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        let cmd = PathBuf::from(dir).join("raku-page");
        let go_to_page = go_to_page.clone();
        let state = state.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            if let Ok(s) = std::fs::read_to_string(&cmd) {
                let _ = std::fs::remove_file(&cmd);
                if let Ok(step) = s.trim().parse::<i64>() {
                    let cur = state.borrow().current_page as i64;
                    go_to_page((cur + step).max(0) as usize, 0.0);
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // ---- GM3 home-bar recogniser (design §4.1) ----------------------
    // Portable `raku_core::nav::HomeBar`; recognises Home / Switcher /
    // quick switch / cancel on the consumed bottom 24pt band. Gesture
    // *emission* to `glaze_shell_v1.gesture` + compositor-drawn switcher
    // are external (`docs/external/gm3-navigation.md`); here we apply the
    // decision to `raku_core::nav::AppNav`.
    {
        let homebar = Rc::new(RefCell::new(raku_core::nav::HomeBar::new(w, h)));
        let drag = GestureDrag::new();
        let state = state.clone();
        drag.connect_drag_begin({
            let state = state.clone();
            let homebar = homebar.clone();
            move |_, x, y| {
                let ctx = {
                    let st = state.borrow();
                    raku_core::nav::Context {
                        from_home: st.nav.foreground().is_none() && !st.nav.switcher_open(),
                        from_shelf: st.current_page >= st.page_count,
                    }
                };
                homebar.borrow_mut().on_down(now_ms(), x, y, ctx);
            }
        });
        drag.connect_drag_update({
            let homebar = homebar.clone();
            move |g, dx, dy| {
                // GestureDrag reports offset from drag start; absolute = start + offset.
                let (sx, sy) = g.start_point().unwrap_or((0.0, 0.0));
                homebar.borrow_mut().on_move(now_ms(), sx + dx, sy + dy);
            }
        });
        drag.connect_drag_end({
            let state = state.clone();
            let homebar = homebar.clone();
            move |g, dx, dy| {
                let (sx, sy) = g.start_point().unwrap_or((0.0, 0.0));
                let ev = homebar.borrow_mut().on_up(now_ms(), sx + dx, sy + dy);
                if let raku_core::nav::HomeBarEvent::Released(r) = ev
                    && let Some(gesture) = r.gesture
                {
                    let mut st = state.borrow_mut();
                    // app-consumed back is a per-app callback in production;
                    // shell-owned apps pass `false`.
                    let _ = raku_core::nav::apply(&mut st.nav, gesture, false);
                }
            }
        });
        root.add_controller(drag);
    }

    // render once mapped, and again after first allocation
    {
        let render = render.clone();
        window.connect_map(move |_| render());
    }

    window.present();
    render();
}

// -------------------------------------------------------------- rendering

fn render_pages(state: &Rc<RefCell<ShellState>>, pages_box: &GtkBox, scrolled: &ScrolledWindow) {
    while let Some(child) = pages_box.first_child() {
        pages_box.remove(&child);
    }
    let st = state.borrow();
    let m = st.metrics;
    let width = match scrolled.width() {
        w if w > 1 => w as f64,
        _ => monitor_size().map(|m| m.0).unwrap_or(390.0),
    };
    let layout = &st.layout;
    let page_count = layout.page_count().max(1) + 1; // + Shelf page (GM7); render home pages + empty shelf slot
    let page_w = width.max(1.0);
    pages_box.set_width_request((page_w * page_count as f64) as i32);

    for page in 0..page_count {
        let grid = Grid::new();
        grid.add_css_class("raku-page");
        grid.set_width_request((page_w - 2.0 * m.margin) as i32);
        grid.set_column_homogeneous(true);
        grid.set_row_spacing(0);
        grid.set_margin_start(m.margin as i32);
        grid.set_margin_end(m.margin as i32);

        if page == page_count - 1 {
            // trailing Shelf page placeholder (GM7 implements Shelf)
            let label = Label::new(Some("Shelf"));
            label.add_css_class("raku-shelf-placeholder");
            grid.attach(&label, 0, 0, 1, 1);
        } else {
            // empty cells keep 4 equal columns even on a sparse page
            for c in 0..m.cols {
                let sp = GtkBox::new(Orientation::Vertical, 0);
                sp.set_hexpand(true);
                grid.attach(&sp, c as i32, m.rows as i32, 1, 1);
            }
            for item in layout.page_items(page) {
                let cell = item.cell;
                let widget = item_widget(state, item, &pages_box.clone(), page_w);
                widget.set_size_request(-1, m.pitch_y as i32);
                grid.attach(
                    &widget,
                    cell.col as i32,
                    cell.row as i32,
                    item.item.span.w as i32,
                    item.item.span.h as i32,
                );
            }
        }
        pages_box.append(&grid);
    }
    drop(st);
    // pages count for snap
    state.borrow_mut().page_count = page_count;
    // keep scroll adjustment in sync
    scrolled.hadjustment().set_upper(page_w * page_count as f64);
    scrolled.hadjustment().set_page_size(page_w);
}

fn item_widget(
    state: &Rc<RefCell<ShellState>>,
    item: &layout::Placement,
    _pages_box: &GtkBox,
    _page_w: f64,
) -> Button {
    let button = Button::new();
    button.add_css_class("raku-icon");
    let inner = GtkBox::new(Orientation::Vertical, 4);
    inner.set_halign(gtk4::Align::Center);

    let icon_size = state.borrow().metrics.icon as i32;

    let name = {
        let st = state.borrow();
        match &item.item.kind {
            ItemKind::App => display_name_for(&st, &item.item.id),
            ItemKind::Folder { folder } => st
                .layout
                .folder(folder)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| "Folder".into()),
            ItemKind::Widget { widget } => widget.clone(),
        }
    };

    match &item.item.kind {
        ItemKind::Folder { folder } => {
            // 3x3 mini-grid preview on a tile (design §2.1)
            let grid = Grid::new();
            grid.add_css_class("raku-folder-tile");
            grid.set_column_spacing(2);
            grid.set_row_spacing(2);
            let preview = {
                let st = state.borrow();
                st.layout.folder_preview(folder, layout::FOLDER_PREVIEW_MAX)
            };
            let mini = ((icon_size - 8) / layout::FOLDER_PREVIEW_COLS as i32).max(8);
            for (i, app_id) in preview.iter().take(layout::FOLDER_PREVIEW_MAX).enumerate() {
                let ic = icon_widget(state, app_id, mini);
                grid.attach(
                    &ic,
                    (i % layout::FOLDER_PREVIEW_COLS) as i32,
                    (i / layout::FOLDER_PREVIEW_COLS) as i32,
                    1,
                    1,
                );
            }
            inner.append(&grid);
        }
        ItemKind::App => {
            inner.append(&icon_widget(state, &item.item.id, icon_size));
        }
        ItemKind::Widget { .. } => {
            let icon = Image::from_icon_name("image-x-generic");
            icon.set_pixel_size(icon_size);
            inner.append(&icon);
        }
    }

    let label = Label::new(Some(&name));
    label.add_css_class("raku-icon-label");
    label.set_visible(show_labels());
    button.set_tooltip_text(Some(&name));
    label.set_max_width_chars(12);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    inner.append(&label);

    button.set_child(Some(&inner));

    // folder tiles show 3x3 preview; open popover on click
    let is_folder = matches!(item.item.kind, ItemKind::Folder { .. });
    let item_id = item.item.id.clone();
    let state = state.clone();
    button.connect_clicked(move |btn| {
        if is_folder {
            open_folder(&state, btn, &item_id);
        } else {
            launch_app(&state, &item_id, btn);
        }
    });
    button
}

/// App icon image (`px` pt); file paths and theme names both supported.
fn icon_widget(state: &Rc<RefCell<ShellState>>, id: &str, px: i32) -> Image {
    let icon_name = {
        let st = state.borrow();
        icon_name_for(&st, id)
    };
    let themed = icon_name.starts_with("raku-").then(|| {
        let st = state.borrow();
        icons::themed_icon_path(&st.icon_dirs, &st.icon_cache, &st.icon_scheme, &icon_name)
    });
    let icon = if let Some(Some(path)) = themed {
        Image::from_file(path)
    } else if icon_name.starts_with('/') {
        Image::from_file(&icon_name)
    } else {
        Image::from_icon_name(&icon_name)
    };
    icon.set_pixel_size(px);
    icon
}

fn icon_name_for(st: &ShellState, id: &str) -> String {
    if let Some(app) = AppId::from_id(id) {
        app.icon_name().to_string()
    } else if let Some(e) = st.registry.iter().find(|e| e.id == id) {
        e.icon
            .clone()
            .unwrap_or_else(|| "application-x-executable".into())
    } else {
        "application-x-executable".into()
    }
}

fn display_name_for(st: &ShellState, id: &str) -> String {
    if let Some(app) = AppId::from_id(id) {
        app.name().to_string()
    } else if let Some(e) = st.registry.iter().find(|e| e.id == id) {
        e.name.clone()
    } else {
        id.to_string()
    }
}

fn open_folder(state: &Rc<RefCell<ShellState>>, anchor: &Button, item_id: &str) {
    let folder_id = {
        let st = state.borrow();
        match st.layout.get(item_id).map(|p| &p.item.kind) {
            Some(ItemKind::Folder { folder }) => folder.clone(),
            _ => return,
        }
    };
    let popover = Popover::new();
    popover.set_parent(anchor);
    popover.add_css_class("raku-folder");
    let panel = Grid::new();
    panel.set_column_spacing(8);
    panel.set_row_spacing(8);
    let apps: Vec<String> = {
        let st = state.borrow();
        st.layout
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| f.apps.clone())
            .unwrap_or_default()
    };
    let name = {
        let st = state.borrow();
        st.layout
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Folder".into())
    };
    let title = Label::new(Some(&name));
    title.add_css_class("raku-folder-title");
    panel.attach(&title, 0, 0, 3, 1);
    for (i, app_id) in apps.iter().take(9).enumerate() {
        let fake_item = layout::Placement {
            item: layout::Item::app(app_id.clone()),
            cell: Cell {
                page: 0,
                col: 0,
                row: 0,
            },
        };
        let w = item_widget(
            state,
            &fake_item,
            &GtkBox::new(Orientation::Vertical, 0),
            0.0,
        );
        panel.attach(&w, (i % 3) as i32, (i / 3 + 1) as i32, 1, 1);
    }
    popover.set_child(Some(&panel));
    popover.popup();
}

fn launch_app(state: &Rc<RefCell<ShellState>>, id: &str, _origin: &Button) {
    // `glaze_shell_v1.launch_origin` + xdg-activation are external
    // (docs/external/gm2-launch.md). Here: resolve + spawn portably.
    let outcome = {
        let st = state.borrow();
        apps::launch(id, &st.registry)
    };
    if let apps::LaunchOutcome::Builtin(app) = outcome {
        // Native pages land in GM4+; record MRU in caller. Nothing to spawn.
        let _ = app;
    }
}

fn render_dock(state: &Rc<RefCell<ShellState>>, dock: &GtkBox) {
    while let Some(child) = dock.first_child() {
        dock.remove(&child);
    }
    let st = state.borrow();
    for id in st.layout.dock.clone() {
        let fake_item = layout::Placement {
            item: layout::Item::app(id),
            cell: Cell {
                page: 0,
                col: 0,
                row: 0,
            },
        };
        let w = item_widget(
            state,
            &fake_item,
            &GtkBox::new(Orientation::Vertical, 0),
            0.0,
        );
        dock.append(&w);
    }
}

/// Page dots from `raku-core::layout::page_dots` (design §2.1).
fn render_dots(state: &Rc<RefCell<ShellState>>, dots_box: &GtkBox) {
    while let Some(child) = dots_box.first_child() {
        dots_box.remove(&child);
    }
    let (page_count, current) = {
        let st = state.borrow();
        (st.page_count.max(1), st.current_page)
    };
    for active in layout::page_dots(page_count, current) {
        let dot = GtkBox::new(Orientation::Horizontal, 0);
        dot.add_css_class("raku-page-dot");
        dot.set_width_request(layout::PAGE_DOT_SIZE as i32);
        dot.set_height_request(layout::PAGE_DOT_SIZE as i32);
        dot.set_opacity(layout::page_dot_alpha(active));
        dots_box.append(&dot);
    }
}

/// Monotonic time in ms for velocity sampling.
fn now_ms() -> f64 {
    glib::monotonic_time() as f64 / 1000.0
}

// ------------------------------------------------------------------ misc

fn seed_layout(metrics: &GridMetrics, registry: &[AppEntry]) -> Layout {
    // Seed from discovered installed apps (freedesktop registry). Raku
    // built-ins (`AppId::ALL`) resolve at launch time but have no native
    // page yet (GM4+); they aren't seeded so home has no dead icons.
    let ids: Vec<String> = registry.iter().map(|e| e.id.clone()).collect();
    let mut layout = layout::seed_default(metrics, &ids, "phone");
    // HyperOS-style dock: phone, messages, browser, camera (whichever exist)
    let wanted: [&[&str]; 4] = [
        &["org.gnome.Calls", "org.kde.dialer"],
        &["sm.puri.Chatty", "org.kde.spacebar"],
        &["org.mozilla.firefox-esr", "firefox", "org.kde.angelfish"],
        &["org.gnome.Snapshot", "megapixels", "org.kde.plasma.camera"],
    ];
    let dock: Vec<String> = wanted
        .iter()
        .filter_map(|opts| {
            opts.iter().find_map(|o| ids.iter().find(|id| id.trim_end_matches(".desktop").eq_ignore_ascii_case(o)).cloned())
        })
        .collect();
    if !dock.is_empty() {
        layout.dock = dock;
    }
    layout
}

fn scan_apps() -> Vec<AppEntry> {
    let home = std::env::var("HOME").unwrap_or_default();
    let data_home = std::env::var("XDG_DATA_HOME").ok();
    let data_dirs = std::env::var("XDG_DATA_DIRS").ok();
    let dirs = desktop::applications_dirs(data_home.as_deref(), data_dirs.as_deref(), &home);
    let current = std::env::var("XDG_CURRENT_DESKTOP")
        .map(|s| s.split(':').map(|x| x.to_string()).collect::<Vec<_>>())
        .unwrap_or_default();
    desktop::scan(&dirs, &current)
        .into_iter()
        .filter(|e| !e.terminal && !HIDDEN_APPS.iter().any(|h| e.id.eq_ignore_ascii_case(h)))
        .collect()
}

/// Helper entries that are not apps anyone opens from a phone home screen.
const HIDDEN_APPS: &[&str] = &[
    "foot.desktop",
    "footclient.desktop",
    "foot-server.desktop",
    "ibus-setup.desktop",
    "rygel-preferences.desktop",
    "org.gnome.Tour.desktop",
    "mobi.phosh.PhoshTour.desktop",
    "org.kde.drkonqi.coredump.gui.desktop",
    "sm.puri.OSK0.desktop",
    "osk-select.desktop",
];

fn show_labels() -> bool {
    std::env::var("RAKU_LABELS").is_ok_and(|v| v == "1")
}

/// Logical size of the first monitor, for grid metrics.
fn monitor_size() -> Option<(f64, f64)> {
    let display = gdk::Display::default()?;
    let mon = display.monitors().item(0)?.downcast::<gdk::Monitor>().ok()?;
    let g = mon.geometry();
    Some((g.width() as f64, g.height() as f64))
}

fn home_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    layout::mobile_home_path(xdg.as_deref(), &home)
}

/// Status bar (design §1.7): time left, Ember slot centred (empty until a
/// Live task runs), signal, Wi-Fi and battery right.
fn status_bar() -> GtkBox {
    let bar = GtkBox::new(Orientation::Horizontal, 0);
    bar.add_css_class("raku-status");
    bar.set_height_request(47);

    let time = Label::new(None);
    time.add_css_class("raku-status-time");
    time.set_hexpand(true);
    time.set_xalign(0.0);
    let tick = {
        let time = time.clone();
        move || {
            if let Ok(t) = glib::DateTime::now_local().and_then(|now| now.format("%H:%M")) {
                time.set_text(&t);
            }
        }
    };
    tick();
    glib::timeout_add_seconds_local(15, move || {
        tick();
        glib::ControlFlow::Continue
    });
    bar.append(&time);

    let ember = GtkBox::new(Orientation::Horizontal, 0);
    ember.add_css_class("raku-ember");
    ember.set_visible(false);
    bar.append(&ember);

    let right = GtkBox::new(Orientation::Horizontal, 6);
    right.set_hexpand(true);
    right.set_halign(gtk4::Align::End);
    for name in [
        "network-cellular-signal-good-symbolic",
        "network-wireless-signal-good-symbolic",
        "battery-good-symbolic",
    ] {
        let i = Image::from_icon_name(name);
        i.set_pixel_size(16);
        right.append(&i);
    }
    bar.append(&right);
    bar
}

/// Wallpaper: `RAKU_WALLPAPER`, then `~/.local/share/raku/wallpaper.{jpg,png}`,
/// then `/usr/share/raku/wallpaper.jpg`.
fn wallpaper_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RAKU_WALLPAPER") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut c: Vec<PathBuf> = Vec::new();
    if let Some(h) = &home {
        c.push(h.join(".local/share/raku/wallpaper.jpg"));
        c.push(h.join(".local/share/raku/wallpaper.png"));
    }
    c.push(PathBuf::from("/usr/share/raku/wallpaper.jpg"));
    c.into_iter().find(|p| p.exists())
}

/// Decode the wallpaper: icon scheme from its seed colour, and the status-bar
/// ink that reads on its top strip (dark ink on a light wallpaper).
fn wallpaper_look(path: &std::path::Path) -> Option<(IconScheme, raku_core::theme::Color)> {
    let tex = gdk::Texture::from_file(&gtk4::gio::File::for_path(path)).ok()?;
    let (w, h) = (tex.width() as usize, tex.height() as usize);
    let mut buf = vec![0u8; w * h * 4];
    tex.download(&mut buf, w * 4);
    // gdk default memory format is B8G8R8A8 premultiplied; the palette wants RGBA.
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let p = raku_core::dynamic::palette_from_rgba(&buf, w, h, ColorScheme::Dark, false);
    Some((IconScheme::from_palette(&p), p.label_on_wallpaper_top))
}

fn icon_dirs() -> Vec<PathBuf> {
    let mut d: Vec<PathBuf> = std::env::var_os("RAKU_ICON_DIR")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    d.extend(icons::TEMPLATE_DIRS.iter().map(PathBuf::from));
    d
}

fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("raku")
}

/// Glass chrome over the wallpaper (design §1.1, `theme::chrome`). GTK cannot
/// blur behind a layer surface; the compositor draws the blur (§1.2), so the
/// shell paints tint + fill only.
fn install_css(
    window: &ApplicationWindow,
    wallpaper: Option<&std::path::Path>,
    status_ink: raku_core::theme::Color,
) {
    let bg = match wallpaper {
        Some(p) => format!(
            "background: {} url(\"file://{}\") center / cover no-repeat;",
            chrome::css(chrome::APP_BG_DARK),
            p.display()
        ),
        None => format!("background: {};", chrome::css(chrome::APP_BG_DARK)),
    };
    let glass = format!(
        "background-color: {fill}; background-image: linear-gradient({tint}, {tint}); box-shadow: inset 0 1px {hi}, inset 0 0 0 1px {hair};",
        fill = chrome::css(chrome::GLASS_FILL),
        tint = chrome::css(chrome::GLASS_TINT),
        hi = chrome::css(chrome::EDGE_HIGHLIGHT),
        hair = chrome::css(chrome::EDGE_HAIRLINE),
    );
    let css = format!(
        r#"
.raku-root {{ {bg} color: {on}; font-family: "Google Sans Flex", "Inter", "Noto Sans", sans-serif; }}
.raku-status {{ min-height: 47px; padding: 0 26px; color: {status}; }}
.raku-status-time {{ font-weight: 600; font-size: 16px; font-feature-settings: "tnum"; }}
.raku-ember {{ background: #000000; border-radius: 999px; min-height: 34px; min-width: 120px; }}
.raku-page {{ padding: 0; }}
.raku-icon {{ background: none; border: none; box-shadow: none; padding: 4px; transition: transform 160ms ease-out; }}
.raku-icon:active {{ transform: scale(0.92); }}
.raku-icon image {{ -gtk-icon-shadow: 0 1px 3px rgba(0,0,0,0.35); }}
.raku-icon:focus-visible {{ outline: 2px solid {accent}; outline-offset: 2px; border-radius: 18px; }}
.raku-icon-label {{ font-size: 12px; font-weight: 500; color: {on}; text-shadow: 0 1px 3px rgba(0,0,0,0.45); }}
.raku-search-pill {{ {glass} color: {on}; border-radius: 999px; min-height: 36px; min-width: 112px; padding: 0 16px; border: none; }}
.raku-page-dot {{ background: {on}; border-radius: 3px; min-width: 6px; min-height: 6px; margin-top: 4px; margin-bottom: 4px; }}
.raku-folder-tile {{ {glass} border-radius: 18px; padding: 6px; }}
.raku-dock {{ {glass} border-radius: {panel}px; padding: 10px 12px; margin-bottom: 14px; }}
.raku-dock .raku-icon {{ padding: 2px 6px; }}
.raku-folder, .raku-folder > contents {{ {glass} border-radius: {folder}px; padding: 18px; color: {on}; }}
.raku-folder-title {{ font-weight: 600; font-size: 22px; margin-bottom: 8px; }}
.raku-shelf-placeholder {{ font-size: 34px; font-weight: 700; margin: 24px; }}
"#,
        on = chrome::css(chrome::ON_WALLPAPER),
        status = chrome::css(status_ink),
        accent = chrome::css(chrome::ACCENT_DARK),
        panel = chrome::RADIUS_PANEL,
        folder = chrome::RADIUS_FOLDER,
    );
    let provider = CssProvider::new();
    provider.load_from_data(&css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let _ = window;
}

/// Kept for parity with `glib` callback style; unused in minimal GM2 binding.
#[allow(dead_code)]
fn noop() -> glib::ControlFlow {
    glib::ControlFlow::Continue
}
