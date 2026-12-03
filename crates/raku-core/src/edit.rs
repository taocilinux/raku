//! Edit-mode ("jiggle") state machine (design §2.5).
//!
//! Pure FSM: the view layer feeds [`Event`]s (with hit-tested [`Hover`]),
//! the FSM emits [`Action`]s incl. haptics. Layout changes are applied by the
//! caller via [`crate::layout`].
//!
//! - Enter: long-press 500 ms on an icon → context menu (Edit home, Share,
//!   Remove, app actions); moving > 10 pt while held, or long-press 700 ms on
//!   empty space → edit mode, `medium` haptic.
//! - Jiggle: rotation ±1.6°, period 260 ms, random phase per icon, alternating
//!   direction, +0.5 pt vertical bob. Reduced motion: no jiggle, static 2 pt
//!   outline + "–" badges.
//! - Drag: lifted scale 1.12, level-3 shadow, follows finger zero lag;
//!   neighbours reflow `reflow` spring; page edge hover 24 pt for 600 ms →
//!   page flip; hover on an icon 400 ms → target scales 1.15, plate merges;
//!   drop creates/enters folder.
//! - Exit: Done, home gesture, tap empty space.

use crate::haptics::Haptic;
use crate::layout::Cell;

/// Long-press on icon → context menu (ms).
pub const ICON_MENU_MS: u64 = 500;
/// Long-press on empty space → edit mode (ms).
pub const EMPTY_EDIT_MS: u64 = 700;
/// Moving > this many pt while held → edit mode (+ drag).
pub const MOVE_TO_EDIT_PT: f64 = 10.0;
/// Page edge band (pt).
pub const EDGE_PT: f64 = 24.0;
/// Hover in page edge band for this long → page flip (ms).
pub const EDGE_FLIP_MS: u64 = 600;
/// Hover on an icon for this long → folder target (ms).
pub const FOLDER_HOVER_MS: u64 = 400;
/// Jiggle period (ms).
pub const JIGGLE_PERIOD_MS: u64 = 260;
/// Jiggle rotation amplitude (degrees).
pub const JIGGLE_DEGREES: f64 = 1.6;
/// Jiggle vertical bob (pt).
pub const BOB_PT: f64 = 0.5;
/// Lifted drag scale.
pub const LIFTED_SCALE: f64 = 1.12;
/// Folder target scale when hovering an icon.
pub const FOLDER_TARGET_SCALE: f64 = 1.15;
/// Reduced-motion static outline width (pt).
pub const REDUCED_OUTLINE_PT: f64 = 2.0;

/// What the finger is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A home item (app/folder/widget id).
    Icon(String),
    /// Empty grid space.
    Empty,
}

/// Hit-tested drag hover supplied by the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hover {
    /// Over an empty cell.
    Cell(Cell),
    /// Over another icon (folder-create target).
    OnIcon(String),
    /// Over an existing folder.
    Folder(String),
    /// In a page-edge band.
    Edge(Side),
    /// Nothing in particular.
    None,
}

/// Which page edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Context menu entries (design §2.5 Enter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    /// Enter edit mode.
    EditHome,
    Share,
    Remove,
    /// App-specific action (design: app actions).
    AppAction(String),
    /// Dismiss the menu.
    Dismiss,
}

/// Inputs to the FSM.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Finger down.
    Down {
        target: Target,
        pos: (f32, f32),
        at_ms: u64,
    },
    /// Finger moved; `hover` hit-tested by the view.
    Move {
        pos: (f32, f32),
        at_ms: u64,
        hover: Hover,
    },
    /// Finger up.
    Up { pos: (f32, f32), at_ms: u64 },
    /// Clock tick for long-press / hover timers.
    Tick { at_ms: u64 },
    /// "Done" button.
    Done,
    /// Home gesture.
    Home,
    /// Tap on empty space.
    TapEmpty,
    /// Context-menu selection.
    Menu(MenuAction),
}

/// What the view should do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Open the context menu for `target`.
    OpenMenu(Target),
    CloseMenu,
    /// Enter edit mode.
    EnterEdit,
    /// Leave edit mode; layout persisted by caller.
    ExitEdit,
    /// Item lifted for drag (scale 1.12, level-3 shadow).
    Lift(String),
    /// Drag position update (zero-lag follow).
    DragMove {
        id: String,
        pos: (f32, f32),
    },
    /// Neighbours reflow (`reflow` spring 0.32/0.82).
    Reflow,
    /// Page flip (also fires `selection` haptic).
    PageFlip(Side),
    /// Folder target highlight change (scale 1.15, plate merge).
    FolderTarget {
        id: String,
        active: bool,
    },
    /// Drop at `at`.
    Drop {
        id: String,
        at: DropTarget,
    },
    /// Remove item.
    Remove(Target),
    /// Share item.
    Share(Target),
    /// App-specific menu action.
    AppAction {
        target: Target,
        action: String,
    },
    /// Haptic event.
    Haptic(Haptic),
}

/// Drop destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropTarget {
    /// Empty cell.
    Cell { cell: Cell },
    /// On another icon -> create folder (named after shared category) / add.
    OnIcon { id: String },
    /// Into an existing folder.
    Folder { id: String },
    /// Dropped in page-edge (page already flipped).
    Edge(Side),
    /// Cancelled / no target.
    None,
}

/// FSM state (orthogonal to [`Edit::editing`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Idle,
    /// Finger down, timers running.
    Pressed {
        target: Target,
    },
    /// Context menu open.
    Menu {
        target: Target,
    },
    /// Dragging item `id`.
    Dragging {
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Press {
    target: Target,
    start_ms: u64,
    start_pos: (f32, f32),
    moved: bool,
}

/// Edit-mode state machine.
#[derive(Debug, Clone)]
pub struct Edit {
    pub state: State,
    /// Whether edit (jiggle) mode is active.
    editing: bool,
    /// Reduced motion: no jiggle; static outline + "–" badges.
    pub reduced_motion: bool,
    press: Option<Press>,
    hover: Hover,
    edge_since: Option<(Side, u64)>,
    folder_since: Option<(String, u64)>,
    folder_active: Option<String>,
    drag_pos: (f32, f32),
}

impl Default for Edit {
    fn default() -> Self {
        Self::new()
    }
}

impl Edit {
    pub fn new() -> Edit {
        Edit {
            state: State::Idle,
            editing: false,
            reduced_motion: false,
            press: None,
            hover: Hover::None,
            edge_since: None,
            folder_since: None,
            folder_active: None,
            drag_pos: (0.0, 0.0),
        }
    }

    pub fn editing(&self) -> bool {
        self.editing
    }

    pub fn dragging(&self) -> Option<&str> {
        match &self.state {
            State::Dragging { id } => Some(id),
            _ => None,
        }
    }

    pub fn hover(&self) -> &Hover {
        &self.hover
    }

    pub fn folder_active(&self) -> Option<&str> {
        self.folder_active.as_deref()
    }

    /// Feed an event; returns emitted actions in order.
    pub fn handle(&mut self, ev: Event) -> Vec<Action> {
        let mut out = Vec::new();
        match ev {
            Event::Down { target, pos, at_ms } => self.on_down(target, pos, at_ms, &mut out),
            Event::Move { pos, at_ms, hover } => self.on_move(pos, at_ms, hover, &mut out),
            Event::Up { pos, at_ms } => self.on_up(pos, at_ms, &mut out),
            Event::Tick { at_ms } => self.on_tick(at_ms, &mut out),
            Event::Done | Event::Home => self.exit_edit(&mut out),
            Event::TapEmpty => {
                if self.editing {
                    self.exit_edit(&mut out);
                }
            }
            Event::Menu(action) => self.on_menu(action, &mut out),
        }
        out
    }

    fn on_down(&mut self, target: Target, pos: (f32, f32), at_ms: u64, out: &mut Vec<Action>) {
        self.press = Some(Press {
            target: target.clone(),
            start_ms: at_ms,
            start_pos: pos,
            moved: false,
        });
        if self.editing {
            match &target {
                Target::Icon(id) => {
                    let id = id.clone();
                    self.state = State::Dragging { id: id.clone() };
                    self.drag_pos = pos;
                    self.edge_since = None;
                    self.folder_since = None;
                    out.push(Action::Lift(id));
                }
                Target::Empty => self.state = State::Pressed { target },
            }
        } else if !matches!(self.state, State::Dragging { .. }) {
            self.state = State::Pressed { target };
        }
    }

    fn on_move(&mut self, pos: (f32, f32), at_ms: u64, hover: Hover, out: &mut Vec<Action>) {
        self.hover = hover.clone();
        if let Some(p) = &mut self.press {
            let dx = pos.0 - p.start_pos.0;
            let dy = pos.1 - p.start_pos.1;
            if (dx * dx + dy * dy).sqrt() > MOVE_TO_EDIT_PT as f32 {
                p.moved = true;
            }
        }
        match self.state.clone() {
            State::Pressed { target } => {
                if self.press.as_ref().is_some_and(|p| p.moved) {
                    // moving >10pt while held -> edit mode (+ drag if on icon)
                    if !self.editing {
                        self.enter_edit(out);
                    }
                    match target {
                        Target::Icon(id) => {
                            self.state = State::Dragging { id: id.clone() };
                            self.drag_pos = pos;
                            out.push(Action::Lift(id));
                        }
                        Target::Empty => self.state = State::Idle,
                    }
                    self.press = None;
                }
            }
            State::Dragging { id } => {
                self.drag_pos = pos;
                out.push(Action::DragMove {
                    id: id.clone(),
                    pos,
                });
                self.track_edge(hover.clone(), at_ms);
                self.track_folder(hover, at_ms, out);
                self.check_timers(at_ms, out);
            }
            _ => {}
        }
    }

    fn on_up(&mut self, _pos: (f32, f32), _at_ms: u64, out: &mut Vec<Action>) {
        match self.state.clone() {
            State::Dragging { id } => {
                if let Some(prev) = self.folder_active.take() {
                    out.push(Action::FolderTarget {
                        id: prev,
                        active: false,
                    });
                }
                let at = match &self.hover {
                    Hover::Cell(cell) => DropTarget::Cell { cell: *cell },
                    Hover::OnIcon(t) => DropTarget::OnIcon { id: t.clone() },
                    Hover::Folder(f) => DropTarget::Folder { id: f.clone() },
                    Hover::Edge(s) => DropTarget::Edge(*s),
                    Hover::None => DropTarget::None,
                };
                out.push(Action::Drop { id, at });
                out.push(Action::Reflow);
                self.state = State::Idle; // still editing
                self.edge_since = None;
                self.folder_since = None;
                self.hover = Hover::None;
            }
            State::Pressed { target } => {
                let was_moved = self.press.as_ref().is_some_and(|p| p.moved);
                // tap on empty space in edit mode exits editing
                if self.editing && !was_moved && matches!(target, Target::Empty) {
                    self.exit_edit(out);
                } else {
                    self.state = State::Idle;
                }
            }
            _ => {}
        }
        self.press = None;
    }

    fn on_tick(&mut self, at_ms: u64, out: &mut Vec<Action>) {
        match self.state.clone() {
            State::Pressed { target } => {
                let Some(p) = &self.press else { return };
                if p.moved {
                    return;
                }
                let held = at_ms.saturating_sub(p.start_ms);
                match target {
                    Target::Icon(_) if held >= ICON_MENU_MS && !self.editing => {
                        out.push(Action::OpenMenu(target.clone()));
                        self.state = State::Menu { target };
                    }
                    Target::Empty if held >= EMPTY_EDIT_MS => {
                        if !self.editing {
                            self.enter_edit(out);
                        }
                        self.state = State::Idle;
                        self.press = None;
                    }
                    _ => {}
                }
            }
            State::Dragging { .. } => self.check_timers(at_ms, out),
            _ => {}
        }
    }

    fn on_menu(&mut self, action: MenuAction, out: &mut Vec<Action>) {
        let State::Menu { target } = self.state.clone() else {
            return;
        };
        match action {
            MenuAction::EditHome => {
                out.push(Action::CloseMenu);
                self.enter_edit(out);
                self.state = State::Idle;
            }
            MenuAction::Share => {
                out.push(Action::Share(target));
                out.push(Action::CloseMenu);
                self.state = State::Idle;
            }
            MenuAction::Remove => {
                out.push(Action::Remove(target));
                out.push(Action::CloseMenu);
                self.state = State::Idle;
            }
            MenuAction::AppAction(name) => {
                out.push(Action::AppAction {
                    target,
                    action: name,
                });
                out.push(Action::CloseMenu);
                self.state = State::Idle;
            }
            MenuAction::Dismiss => {
                out.push(Action::CloseMenu);
                self.state = State::Idle;
            }
        }
    }

    fn enter_edit(&mut self, out: &mut Vec<Action>) {
        if !self.editing {
            self.editing = true;
            out.push(Action::EnterEdit);
            out.push(Action::Haptic(Haptic::Medium));
        }
    }

    fn exit_edit(&mut self, out: &mut Vec<Action>) {
        if self.editing {
            out.push(Action::ExitEdit);
        }
        self.editing = false;
        self.state = State::Idle;
        self.press = None;
        self.edge_since = None;
        self.folder_since = None;
        self.folder_active = None;
        self.hover = Hover::None;
    }

    fn track_edge(&mut self, hover: Hover, at_ms: u64) {
        match hover {
            Hover::Edge(side) => match self.edge_since {
                Some((s, _)) if s == side => {}
                _ => self.edge_since = Some((side, at_ms)),
            },
            _ => self.edge_since = None,
        }
    }

    fn track_folder(&mut self, hover: Hover, at_ms: u64, out: &mut Vec<Action>) {
        match hover {
            Hover::OnIcon(id) | Hover::Folder(id) => match &self.folder_since {
                Some((s, _)) if *s == id => {}
                _ => self.folder_since = Some((id, at_ms)),
            },
            _ => {
                self.folder_since = None;
                if let Some(prev) = self.folder_active.take() {
                    out.push(Action::FolderTarget {
                        id: prev,
                        active: false,
                    });
                }
            }
        }
    }

    fn check_timers(&mut self, at_ms: u64, out: &mut Vec<Action>) {
        if let Some((side, since)) = self.edge_since
            && at_ms.saturating_sub(since) >= EDGE_FLIP_MS
        {
            out.push(Action::PageFlip(side));
            out.push(Action::Haptic(Haptic::Selection));
            self.edge_since = Some((side, at_ms)); // re-arm
            self.folder_since = None;
            if let Some(prev) = self.folder_active.take() {
                out.push(Action::FolderTarget {
                    id: prev,
                    active: false,
                });
            }
        }
        if let Some((id, since)) = self.folder_since.clone()
            && at_ms.saturating_sub(since) >= FOLDER_HOVER_MS
            && self.folder_active.as_deref() != Some(id.as_str())
        {
            out.push(Action::FolderTarget {
                id: id.clone(),
                active: true,
            });
            self.folder_active = Some(id);
        }
    }
}

/// Jiggle transform for `id` at `at_ms`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jiggle {
    pub rotation_deg: f64,
    pub bob_pt: f64,
}

fn fnv1a(id: &str) -> u32 {
    let mut h = 0x811c_9dc5u32;
    for b in id.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Deterministic per-icon random phase in `[0, 2π)`.
pub fn phase_for(id: &str) -> f64 {
    (fnv1a(id) % 1000) as f64 / 1000.0 * std::f64::consts::TAU
}

/// Per-icon alternating direction: +1 / −1.
pub fn direction_for(id: &str) -> f64 {
    if fnv1a(id).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

/// Jiggle transform. Reduced motion: no jiggle (static outline + badges).
pub fn jiggle(id: &str, at_ms: u64, reduced_motion: bool) -> Jiggle {
    if reduced_motion {
        return Jiggle {
            rotation_deg: 0.0,
            bob_pt: 0.0,
        };
    }
    let t = (at_ms % JIGGLE_PERIOD_MS) as f64 / JIGGLE_PERIOD_MS as f64;
    let phase = phase_for(id);
    let wave = (t * std::f64::consts::TAU + phase).sin();
    Jiggle {
        rotation_deg: JIGGLE_DEGREES * wave * direction_for(id),
        bob_pt: BOB_PT * (1.0 - (t * std::f64::consts::TAU + phase).cos()) / 2.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(p: usize, c: usize, r: usize) -> Cell {
        Cell {
            page: p,
            col: c,
            row: r,
        }
    }

    fn editing() -> Edit {
        let mut e = Edit::new();
        e.handle(Event::Down {
            target: Target::Empty,
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        e.handle(Event::Tick {
            at_ms: EMPTY_EDIT_MS,
        });
        assert!(e.editing());
        e
    }

    #[test]
    fn long_press_icon_opens_menu_at_500ms() {
        let mut e = Edit::new();
        e.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (10.0, 10.0),
            at_ms: 0,
        });
        assert!(
            e.handle(Event::Tick {
                at_ms: ICON_MENU_MS - 1
            })
            .is_empty()
        );
        let out = e.handle(Event::Tick {
            at_ms: ICON_MENU_MS,
        });
        assert!(out.contains(&Action::OpenMenu(Target::Icon("a".into()))));
        assert_eq!(
            e.state,
            State::Menu {
                target: Target::Icon("a".into())
            }
        );
    }

    #[test]
    fn long_press_empty_enters_edit_at_700ms_medium_haptic() {
        let mut e = Edit::new();
        e.handle(Event::Down {
            target: Target::Empty,
            pos: (5.0, 5.0),
            at_ms: 100,
        });
        assert!(!e.editing());
        e.handle(Event::Tick {
            at_ms: 100 + EMPTY_EDIT_MS - 1,
        });
        assert!(!e.editing());
        let out = e.handle(Event::Tick {
            at_ms: 100 + EMPTY_EDIT_MS,
        });
        assert!(out.contains(&Action::EnterEdit));
        assert!(out.contains(&Action::Haptic(Haptic::Medium)));
        assert!(e.editing());
    }

    #[test]
    fn move_10pt_while_held_enters_edit_and_drags() {
        let mut e = Edit::new();
        e.handle(Event::Down {
            target: Target::Icon("x".into()),
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        assert!(
            e.handle(Event::Move {
                pos: (5.0, 5.0),
                at_ms: 50,
                hover: Hover::None
            })
            .is_empty()
        );
        assert_eq!(
            e.state,
            State::Pressed {
                target: Target::Icon("x".into())
            }
        );
        let out = e.handle(Event::Move {
            pos: (20.0, 0.0),
            at_ms: 60,
            hover: Hover::Cell(cell(0, 1, 0)),
        });
        assert!(out.contains(&Action::EnterEdit));
        assert!(out.contains(&Action::Haptic(Haptic::Medium)));
        assert!(out.contains(&Action::Lift("x".into())));
        assert_eq!(e.state, State::Dragging { id: "x".into() });
    }

    #[test]
    fn menu_actions() {
        let mut e = Edit::new();
        e.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        e.handle(Event::Tick {
            at_ms: ICON_MENU_MS,
        });
        let out = e.handle(Event::Menu(MenuAction::EditHome));
        assert!(out.contains(&Action::EnterEdit) && out.contains(&Action::CloseMenu));
        assert!(e.editing());

        let mut e2 = Edit::new();
        e2.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        e2.handle(Event::Tick {
            at_ms: ICON_MENU_MS,
        });
        let out = e2.handle(Event::Menu(MenuAction::Remove));
        assert!(out.contains(&Action::Remove(Target::Icon("a".into()))));

        let mut e3 = Edit::new();
        e3.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        e3.handle(Event::Tick {
            at_ms: ICON_MENU_MS,
        });
        assert!(
            e3.handle(Event::Menu(MenuAction::Share))
                .contains(&Action::Share(Target::Icon("a".into())))
        );

        let mut e4 = Edit::new();
        e4.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 0,
        });
        e4.handle(Event::Tick {
            at_ms: ICON_MENU_MS,
        });
        let out = e4.handle(Event::Menu(MenuAction::AppAction("quit".into())));
        assert!(out.contains(&Action::AppAction {
            target: Target::Icon("a".into()),
            action: "quit".into()
        }));
    }

    #[test]
    fn drag_drop_flow() {
        let mut e = editing();
        let out = e.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 1000,
        });
        assert!(out.contains(&Action::Lift("a".into())));
        e.handle(Event::Move {
            pos: (50.0, 50.0),
            at_ms: 1100,
            hover: Hover::Cell(cell(0, 2, 2)),
        });
        let out = e.handle(Event::Up {
            pos: (50.0, 50.0),
            at_ms: 1200,
        });
        assert!(out.contains(&Action::Drop {
            id: "a".into(),
            at: DropTarget::Cell {
                cell: cell(0, 2, 2)
            }
        }));
        assert!(out.contains(&Action::Reflow));
        assert!(e.editing()); // still editing after drop
        assert_eq!(e.dragging(), None);
    }

    #[test]
    fn edge_hover_flips_page_600ms() {
        let mut e = editing();
        e.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 1000,
        });
        let t0 = 1100;
        e.handle(Event::Move {
            pos: (5.0, 5.0),
            at_ms: t0,
            hover: Hover::Edge(Side::Right),
        });
        assert!(
            !e.handle(Event::Tick {
                at_ms: t0 + EDGE_FLIP_MS - 1
            })
            .iter()
            .any(|a| matches!(a, Action::PageFlip(_)))
        );
        let out = e.handle(Event::Tick {
            at_ms: t0 + EDGE_FLIP_MS,
        });
        assert!(out.contains(&Action::PageFlip(Side::Right)));
        assert!(out.contains(&Action::Haptic(Haptic::Selection)));
    }

    #[test]
    fn folder_hover_400ms_creates_target() {
        let mut e = editing();
        e.handle(Event::Down {
            target: Target::Icon("a".into()),
            pos: (0.0, 0.0),
            at_ms: 1000,
        });
        let t0 = 1100;
        e.handle(Event::Move {
            pos: (5.0, 5.0),
            at_ms: t0,
            hover: Hover::OnIcon("b".into()),
        });
        assert!(
            !e.handle(Event::Tick {
                at_ms: t0 + FOLDER_HOVER_MS - 1
            })
            .iter()
            .any(|a| matches!(a, Action::FolderTarget { active: true, .. }))
        );
        let out = e.handle(Event::Tick {
            at_ms: t0 + FOLDER_HOVER_MS,
        });
        assert!(out.contains(&Action::FolderTarget {
            id: "b".into(),
            active: true
        }));
        assert_eq!(e.folder_active(), Some("b"));
        e.handle(Event::Move {
            pos: (5.0, 5.0),
            at_ms: t0 + 500,
            hover: Hover::OnIcon("b".into()),
        });
        let out = e.handle(Event::Up {
            pos: (5.0, 5.0),
            at_ms: t0 + 600,
        });
        assert!(out.contains(&Action::Drop {
            id: "a".into(),
            at: DropTarget::OnIcon { id: "b".into() }
        }));
        assert!(out.contains(&Action::FolderTarget {
            id: "b".into(),
            active: false
        }));
    }

    #[test]
    fn exit_edit_done_home_tapempty() {
        for ev in [Event::Done, Event::Home, Event::TapEmpty] {
            let mut e = editing();
            let out = e.handle(ev.clone());
            assert!(out.contains(&Action::ExitEdit), "{ev:?}");
            assert!(!e.editing());
        }
    }

    #[test]
    fn tap_empty_in_editing_exits() {
        let mut e = editing();
        e.handle(Event::Down {
            target: Target::Empty,
            pos: (0.0, 0.0),
            at_ms: 2000,
        });
        let out = e.handle(Event::Up {
            pos: (1.0, 1.0),
            at_ms: 2050,
        });
        assert!(out.contains(&Action::ExitEdit));
        assert!(!e.editing());
    }

    #[test]
    fn jiggle_math_and_reduced_motion() {
        let a = jiggle("app.one", 0, false);
        let b = jiggle("app.one", JIGGLE_PERIOD_MS, false);
        assert!((a.rotation_deg - b.rotation_deg).abs() < 1e-9); // period 260ms
        assert!(a.rotation_deg.abs() <= JIGGLE_DEGREES + 1e-9);
        assert!(a.bob_pt.abs() <= BOB_PT + 1e-9);
        assert_eq!(
            jiggle("app.one", 130, true),
            Jiggle {
                rotation_deg: 0.0,
                bob_pt: 0.0
            }
        );
        assert_eq!(REDUCED_OUTLINE_PT, 2.0);
        assert_eq!(LIFTED_SCALE, 1.12);
        assert_eq!(FOLDER_TARGET_SCALE, 1.15);
        assert_eq!(EDGE_PT, 24.0);
        // alternating direction across icons: signs can differ per id
        assert!([-1.0, 1.0].contains(&direction_for("app.one")));
    }

    #[test]
    fn phase_deterministic() {
        assert_eq!(phase_for("x"), phase_for("x"));
        assert!(phase_for("x") >= 0.0 && phase_for("x") < std::f64::consts::TAU);
    }
}
