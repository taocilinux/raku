//! Shelf: auto-categorised app library (design §2.3).
//!
//! Categories come from desktop-entry `Categories` (main + additional), in
//! order: **Suggestions** (on-device frecency), **Recently added** (registry
//! first-seen, 14 days), Internet, Productivity, Creativity, Media, Games,
//! Development, Education, Utilities, Other. Category tile: `glass.thin` 2x2
//! of first 3 icons + mini-grid of the rest. Desktop-only apps are greyed,
//! not hidden (`desktop_only` flag; filtering is a UI concern).

/// Category tile order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Suggestions,
    RecentlyAdded,
    Internet,
    Productivity,
    Creativity,
    Media,
    Games,
    Development,
    Education,
    Utilities,
    Other,
}

impl Category {
    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Category::Suggestions => "Suggestions",
            Category::RecentlyAdded => "Recently added",
            Category::Internet => "Internet",
            Category::Productivity => "Productivity",
            Category::Creativity => "Creativity",
            Category::Media => "Media",
            Category::Games => "Games",
            Category::Development => "Development",
            Category::Education => "Education",
            Category::Utilities => "Utilities",
            Category::Other => "Other",
        }
    }

    /// All categories in tile order.
    pub const ALL: [Category; 11] = [
        Category::Suggestions,
        Category::RecentlyAdded,
        Category::Internet,
        Category::Productivity,
        Category::Creativity,
        Category::Media,
        Category::Games,
        Category::Development,
        Category::Education,
        Category::Utilities,
        Category::Other,
    ];

    /// Category tile mini-grid layout hint (first 3 + rest mini-grid).
    pub const TILE_PREVIEW: usize = 3;
}

// --------------------------------------------------------- desktop mapping

/// Freedesktop `Categories` -> Shelf category membership (design §2.3).
/// An app can be in several tiles. No matching category -> `Other`.
pub fn categorize(categories: &[String]) -> Vec<Category> {
    let has = |names: &[&str]| {
        categories
            .iter()
            .any(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)))
    };
    let mut out = Vec::new();
    // Internet (Network, WebBrowser, Email, Chat)
    if has(&["Network", "WebBrowser", "Email", "Chat"]) {
        out.push(Category::Internet);
    }
    // Productivity (Office)
    if has(&["Office"]) {
        out.push(Category::Productivity);
    }
    // Creativity (Graphics, AudioVideo editors)
    if has(&[
        "Graphics",
        "AudioVideoEditing",
        "VideoEditing",
        "AudioVideoEditor",
    ]) {
        out.push(Category::Creativity);
    }
    // Media (AudioVideo, Audio, Video, Player)
    if has(&["AudioVideo", "Audio", "Video", "Player"]) {
        out.push(Category::Media);
    }
    if has(&["Game"]) {
        out.push(Category::Games);
    }
    if has(&["Development"]) {
        out.push(Category::Development);
    }
    if has(&["Education"]) {
        out.push(Category::Education);
    }
    // Utilities (Utility, System, Settings)
    if has(&["Utility", "System", "Settings"]) {
        out.push(Category::Utilities);
    }
    if out.is_empty() {
        out.push(Category::Other);
    }
    out
}

// ----------------------------------------------------------------- frecency

/// Frecency decay time constant in days: `e^(−age/7 d)`.
pub const FRECENCY_TAU_DAYS: f64 = 7.0;
/// Suggestions: top N.
pub const SUGGESTIONS_N: usize = 4;
/// Recently added: registry first-seen within this many days.
pub const RECENTLY_ADDED_DAYS: i64 = 14;
/// Time-of-day buckets (6 h each) for "time-of-day bucket match".
pub const TIME_BUCKETS: usize = 4;
/// Seconds in a day.
pub const SECS_PER_DAY: i64 = 86_400;
/// Bonus added when app was launched in the current time-of-day bucket.
/// Simplest reading of design's "+ time-of-day bucket match".
pub const TIME_BUCKET_BONUS: f64 = 1.0;

/// Which 6-hour bucket `unix_secs` falls in `[0, TIME_BUCKETS)`.
pub fn time_bucket(unix_secs: i64, offset_min: i32) -> usize {
    let t = unix_secs + offset_min as i64 * 60;
    let sod = t.rem_euclid(SECS_PER_DAY);
    ((sod / (SECS_PER_DAY / TIME_BUCKETS as i64)) as usize).min(TIME_BUCKETS - 1)
}

/// One launchable app as registered.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppEntry {
    pub app_id: String,
    pub name: String,
    /// Freedesktop `Categories` (main + additional).
    pub categories: Vec<String>,
    /// Registry first-seen (unix seconds).
    pub first_seen_unix: i64,
    /// Unix seconds of each recorded launch (ascending not required).
    pub launches: Vec<i64>,
    /// Desktop-only apps are greyed, not hidden.
    pub desktop_only: bool,
}

impl AppEntry {
    pub fn launch_count(&self) -> u64 {
        self.launches.len() as u64
    }

    pub fn last_launch(&self) -> Option<i64> {
        self.launches.iter().max().copied()
    }

    /// Frecency score at `now_unix` (simplest reading of
    /// `launches · e^(−age/7 d) + time-of-day bucket match`):
    /// `count · e^(−days_since_last/7)` + bonus if launched in current bucket.
    pub fn frecency(&self, now_unix: i64, offset_min: i32) -> f64 {
        if self.launches.is_empty() {
            return 0.0;
        }
        let last = self.last_launch().unwrap_or(0);
        let age_days = (now_unix - last).max(0) as f64 / SECS_PER_DAY as f64;
        let base = self.launches.len() as f64 * (-age_days / FRECENCY_TAU_DAYS).exp();
        let bucket = time_bucket(now_unix, offset_min);
        let bucket_match = self
            .launches
            .iter()
            .any(|&t| time_bucket(t, offset_min) == bucket);
        base + if bucket_match { TIME_BUCKET_BONUS } else { 0.0 }
    }

    pub fn categories(&self) -> Vec<Category> {
        categorize(&self.categories)
    }

    /// Recently added: first-seen within `RECENTLY_ADDED_DAYS`.
    pub fn recently_added(&self, now_unix: i64) -> bool {
        now_unix.saturating_sub(self.first_seen_unix) <= RECENTLY_ADDED_DAYS * SECS_PER_DAY
            && self.first_seen_unix <= now_unix
    }
}

/// One Shelf category tile.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryTile {
    pub category: Category,
    /// App ids ordered for display; tile shows first 3 + mini-grid of rest.
    pub apps: Vec<String>,
}

impl CategoryTile {
    pub fn total(&self) -> usize {
        self.apps.len()
    }
    /// First-3 preview ids.
    pub fn preview(&self) -> &[String] {
        &self.apps[..self.apps.len().min(Category::TILE_PREVIEW)]
    }
    /// Remaining ids for the mini-grid.
    pub fn rest(&self) -> &[String] {
        &self.apps[self.apps.len().min(Category::TILE_PREVIEW)..]
    }
}

/// Suggestions: top `SUGGESTIONS_N` by frecency (ties: app id).
pub fn suggestions(apps: &[AppEntry], now_unix: i64, offset_min: i32) -> Vec<String> {
    let mut scored: Vec<(f64, &AppEntry)> = apps
        .iter()
        .map(|a| (a.frecency(now_unix, offset_min), a))
        .filter(|(s, _)| *s > 0.0)
        .collect();
    scored.sort_by(|(sa, a), (sb, b)| {
        sb.partial_cmp(sa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.app_id.cmp(&b.app_id))
    });
    scored
        .into_iter()
        .take(SUGGESTIONS_N)
        .map(|(_, a)| a.app_id.clone())
        .collect()
}

/// Recently added: first-seen ≤ 14 days, newest first.
pub fn recently_added(apps: &[AppEntry], now_unix: i64) -> Vec<String> {
    let mut v: Vec<&AppEntry> = apps.iter().filter(|a| a.recently_added(now_unix)).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.first_seen_unix));
    v.into_iter().map(|a| a.app_id.clone()).collect()
}

/// Build all category tiles in order, skipping empty ones.
pub fn category_tiles(apps: &[AppEntry], now_unix: i64, offset_min: i32) -> Vec<CategoryTile> {
    let mut tiles: Vec<CategoryTile> = Vec::new();

    let sugg = suggestions(apps, now_unix, offset_min);
    if !sugg.is_empty() {
        tiles.push(CategoryTile {
            category: Category::Suggestions,
            apps: sugg,
        });
    }
    let recent = recently_added(apps, now_unix);
    if !recent.is_empty() {
        tiles.push(CategoryTile {
            category: Category::RecentlyAdded,
            apps: recent,
        });
    }

    for cat in Category::ALL
        .into_iter()
        .filter(|c| !matches!(c, Category::Suggestions | Category::RecentlyAdded))
    {
        let mut ids: Vec<String> = apps
            .iter()
            .filter(|a| a.categories().contains(&cat))
            .map(|a| a.app_id.clone())
            .collect();
        ids.sort_by(|a, b| {
            let na = apps
                .iter()
                .find(|x| &x.app_id == a)
                .map(|x| x.name.as_str())
                .unwrap_or("");
            let nb = apps
                .iter()
                .find(|x| &x.app_id == b)
                .map(|x| x.name.as_str())
                .unwrap_or("");
            na.to_lowercase().cmp(&nb.to_lowercase()).then(a.cmp(b))
        });
        if !ids.is_empty() {
            tiles.push(CategoryTile {
                category: cat,
                apps: ids,
            });
        }
    }
    tiles
}

/// Alphabetical list (tap search field) + A-Z scrubber letters present.
pub fn alphabetical(apps: &[AppEntry]) -> Vec<String> {
    let mut ids: Vec<&AppEntry> = apps.iter().collect();
    ids.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.app_id.cmp(&b.app_id))
    });
    ids.into_iter().map(|a| a.app_id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, cats: &[&str]) -> AppEntry {
        AppEntry {
            app_id: id.into(),
            name: name.into(),
            categories: cats.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn category_mapping_order_and_membership() {
        let a = |c: &[&str]| categorize(&c.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["Network", "WebBrowser"]), vec![Category::Internet]);
        assert_eq!(
            a(&["Email", "Office"]),
            vec![Category::Internet, Category::Productivity]
        );
        assert_eq!(a(&["Office", "GTK"]), vec![Category::Productivity]);
        assert_eq!(a(&["Graphics"]), vec![Category::Creativity]);
        assert_eq!(
            a(&["AudioVideo", "VideoEditing"]),
            vec![Category::Creativity, Category::Media]
        );
        assert_eq!(a(&["AudioVideo", "Audio"]), vec![Category::Media]);
        assert_eq!(a(&["AudioVideo", "Player"]), vec![Category::Media]);
        assert_eq!(a(&["Game"]), vec![Category::Games]);
        assert_eq!(a(&["Development"]), vec![Category::Development]);
        assert_eq!(a(&["Education"]), vec![Category::Education]);
        assert_eq!(a(&["Utility"]), vec![Category::Utilities]);
        assert_eq!(a(&["System"]), vec![Category::Utilities]);
        assert_eq!(a(&["Settings"]), vec![Category::Utilities]);
        assert_eq!(a(&["GTK"]), vec![Category::Other]);
        assert_eq!(a(&[]), vec![Category::Other]);
        // case-insensitive
        assert_eq!(a(&["network"]), vec![Category::Internet]);
    }

    #[test]
    fn tile_order_constant() {
        let names: Vec<&str> = Category::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names,
            vec![
                "Suggestions",
                "Recently added",
                "Internet",
                "Productivity",
                "Creativity",
                "Media",
                "Games",
                "Development",
                "Education",
                "Utilities",
                "Other"
            ]
        );
    }

    #[test]
    fn time_buckets_6h() {
        assert_eq!(time_bucket(0, 0), 0);
        assert_eq!(time_bucket(5 * 3600, 0), 0);
        assert_eq!(time_bucket(6 * 3600, 0), 1);
        assert_eq!(time_bucket(12 * 3600, 0), 2);
        assert_eq!(time_bucket(18 * 3600, 0), 3);
        assert_eq!(time_bucket(23 * 3600, 0), 3);
        assert_eq!(time_bucket(SECS_PER_DAY + 3600, 0), 0);
    }

    #[test]
    fn frecency_math() {
        let now = 1_000_000_000i64;
        let mut a = app("x", "X", &[]);
        assert_eq!(a.frecency(now, 0), 0.0);
        // 2 launches just now -> 2 + bucket bonus if same bucket
        a.launches = vec![now, now];
        let s = a.frecency(now, 0);
        assert!((s - (2.0 + TIME_BUCKET_BONUS)).abs() < 1e-9, "{s}");
        // one week ago, no bucket match -> 1 * e^-1
        let week = now - 7 * SECS_PER_DAY;
        let b = AppEntry {
            launches: vec![week],
            ..app("y", "Y", &[])
        };
        let sb = b.frecency(now, 0);
        let expect = (-1.0f64).exp(); // 1 * e^(-1) ; bucket bonus depends on hour parity
        // bucket match may add bonus; check base part
        assert!(
            (sb - expect).abs() < 1e-9 || (sb - expect - TIME_BUCKET_BONUS).abs() < 1e-9,
            "{sb}"
        );
        // recency decays
        let old = AppEntry {
            launches: vec![now - 28 * SECS_PER_DAY],
            ..app("z", "Z", &[])
        };
        assert!(old.frecency(now, 0) < b.frecency(now, 0));
    }

    #[test]
    fn suggestions_top4() {
        let now = 1_000_000_000i64;
        let mk = |id: &str, count: usize| AppEntry {
            app_id: id.into(),
            name: id.into(),
            launches: (0..count).map(|i| now - i as i64 * 3600).collect(),
            ..Default::default()
        };
        let apps = vec![
            mk("a", 1),
            mk("b", 5),
            mk("c", 3),
            mk("d", 9),
            mk("e", 2),
            mk("f", 0),
        ];
        let s = suggestions(&apps, now, 0);
        assert_eq!(s.len(), 4);
        assert!(s.contains(&"d".to_string()));
        assert!(!s.contains(&"f".to_string())); // never launched
        assert!(!s.contains(&"a".to_string())); // 4th cutoff
    }

    #[test]
    fn recently_added_14_days() {
        let now = 1_000_000_000i64;
        let fresh = AppEntry {
            app_id: "new".into(),
            name: "n".into(),
            first_seen_unix: now - 3 * SECS_PER_DAY,
            ..Default::default()
        };
        let old = AppEntry {
            app_id: "old".into(),
            name: "o".into(),
            first_seen_unix: now - 15 * SECS_PER_DAY,
            ..Default::default()
        };
        let edge = AppEntry {
            app_id: "edge".into(),
            name: "e".into(),
            first_seen_unix: now - 14 * SECS_PER_DAY,
            ..Default::default()
        };
        let apps = vec![old.clone(), fresh.clone(), edge.clone()];
        let r = recently_added(&apps, now);
        assert!(r.contains(&"new".to_string()));
        assert!(r.contains(&"edge".to_string()));
        assert!(!r.contains(&"old".to_string()));
        // newest first
        assert_eq!(r[0], "new");
    }

    #[test]
    fn tiles_assembled_in_order_skipping_empty() {
        let now = 1_000_000_000i64;
        let apps = vec![
            AppEntry {
                app_id: "mail".into(),
                name: "Mail".into(),
                categories: vec!["Network".into(), "Email".into()],
                first_seen_unix: now,
                launches: vec![now],
                ..Default::default()
            },
            app_helper("calc", "Calculator", &["Utility"]),
            app_helper("term", "Terminal", &["System", "TerminalEmulator"]),
            app_helper("zz", "Zed", &[]),
        ];
        let tiles = category_tiles(&apps, now, 0);
        let cats: Vec<Category> = tiles.iter().map(|t| t.category).collect();
        // Suggestions first (mail launched), then Recently added (mail first_seen=now), Internet, Utilities, Other
        assert_eq!(cats[0], Category::Suggestions);
        assert_eq!(cats[1], Category::RecentlyAdded);
        let internet = tiles
            .iter()
            .find(|t| t.category == Category::Internet)
            .unwrap();
        assert_eq!(internet.apps, vec!["mail".to_string()]);
        assert_eq!(internet.preview().len(), 1);
        assert_eq!(internet.rest().len(), 0);
        let utils = tiles
            .iter()
            .find(|t| t.category == Category::Utilities)
            .unwrap();
        assert!(
            utils.apps.contains(&"calc".to_string()) && utils.apps.contains(&"term".to_string())
        );
        // order within category: alphabetical by name
        assert_eq!(utils.apps, vec!["calc".to_string(), "term".to_string()]);
        let other = tiles
            .iter()
            .find(|t| t.category == Category::Other)
            .unwrap();
        assert_eq!(other.apps, vec!["zz".to_string()]);
        // ordering: Internet before Utilities before Other
        let pos = |c: Category| cats.iter().position(|x| *x == c).unwrap();
        assert!(pos(Category::Internet) < pos(Category::Utilities));
        assert!(pos(Category::Utilities) < pos(Category::Other));
    }

    fn app_helper(id: &str, name: &str, cats: &[&str]) -> AppEntry {
        app(id, name, cats)
    }

    #[test]
    fn preview_split_first3_plus_rest() {
        let t = CategoryTile {
            category: Category::Internet,
            apps: (0..7).map(|i| format!("a{i}")).collect(),
        };
        assert_eq!(t.preview().len(), 3);
        assert_eq!(t.rest().len(), 4);
        assert_eq!(t.total(), 7);
    }

    #[test]
    fn alphabetical_list() {
        let apps = vec![
            app("b", "beta", &[]),
            app("a", "Alpha", &[]),
            app("c", "Beta", &[]),
        ];
        let ids = alphabetical(&apps);
        assert_eq!(ids, vec!["a".to_string(), "b".to_string(), "c".to_string()]);
    }
}
