use super::snap::Snap;
use super::tree::{Container, InnerGaps, MIN_TILE, Mode, Node, Orientation, Rect, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Down,
    Up,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Previous,
    Next,
    Left,
    Right,
    Up,
    Down,
}

impl Toward {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "previous" => Self::Previous,
            "next" => Self::Next,
            "left" => Self::Left,
            "right" => Self::Right,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }

    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Previous => "previous",
            Self::Next => "next",
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    TakeIn,
    TakeOut,
    CycleWidth,
    Maximise,
    Centre,
}

impl Column {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "take-in" => Self::TakeIn,
            "take-out" => Self::TakeOut,
            "cycle-width" => Self::CycleWidth,
            "maximise" => Self::Maximise,
            "centre" => Self::Centre,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Focus(Direction),
    Move(Direction),
    Join(Direction),
    Next,
    Previous,
    Grow,
    Shrink,
    Balance,
    Flatten,
    RotateSplit,
    MakeMain,
    MoreInMain,
    FewerInMain,
    Layout,
    Float,
    Fullscreen,
    CloseWindow,
    CloseOthers,
    Reload,
    Service,
    BarFocus,
    BarPanel(&'static str),
    ChooseLayout,
    CycleLayout,
    ToggleDisplayAwake,
    ToggleNimble,
    FocusDisplay(Toward),
    SendToDisplay(Toward),
    SetLayout(Mode),
    Column(Column),
    Snap(Snap),
    ShowKeys,
    TogglePointerFocus(Option<bool>),
    RuleFromWindow,
    /// Undo this many layout changes on the Workspace, from 1 to 50.
    Undo(u8),
    /// Redo this many layout changes on the Workspace, from 1 to 50.
    Redo(u8),
}

pub const WINDOW_VERBS: [&str; 10] = [
    "bar-panel",
    "focus",
    "move",
    "resize",
    "join",
    "focus-display",
    "send-to-display",
    "layout",
    "column",
    "snap",
];

impl Action {
    pub fn standing(self) -> bool {
        matches!(self, Self::ToggleNimble | Self::ShowKeys | Self::Snap(_))
    }

    pub fn repeats(self) -> bool {
        matches!(
            self,
            Self::Grow | Self::Shrink | Self::Snap(Snap::Grow | Snap::Shrink)
        )
    }

    pub fn parse(command: &str) -> Option<Self> {
        use Action::*;
        Some(match command {
            "next" => Next,
            "previous" => Previous,
            "resize grow" => Grow,
            "resize shrink" => Shrink,
            "balance" => Balance,
            "flatten" => Flatten,
            "rotate-split" => RotateSplit,
            "make-main" => MakeMain,
            "more-in-main" => MoreInMain,
            "fewer-in-main" => FewerInMain,
            "toggle-layout" => Layout,
            "toggle-float" => Float,
            "toggle-fullscreen" => Fullscreen,
            "close-window" => CloseWindow,
            "close-others" => CloseOthers,
            "reload" => Reload,
            "service" => Service,
            "bar-focus" => BarFocus,
            "choose-layout" => ChooseLayout,
            "cycle-layout" => CycleLayout,
            "toggle-display-awake" => ToggleDisplayAwake,
            "toggle-nimble" => ToggleNimble,
            "show-keys" => ShowKeys,
            "toggle-pointer-focus" => TogglePointerFocus(None),
            "rule-from-window" => RuleFromWindow,
            "undo" => Undo(1),
            "redo" => Redo(1),
            "layout tiles" => SetLayout(Mode::Tiles),
            "layout split" => SetLayout(Mode::Split),
            "layout main-and-stack" => SetLayout(Mode::MainAndStack),
            "layout accordion" => SetLayout(Mode::Accordion),
            "layout scrolling" => SetLayout(Mode::Scrolling),
            "layout zones" => SetLayout(Mode::Zones),
            "layout float" => SetLayout(Mode::Float),
            _ => {
                let (verb, dir) = command.split_once(' ')?;
                match verb {
                    "bar-panel" => return crate::bar::widgets::panel_command(dir).map(BarPanel),
                    "focus-display" => return Toward::parse(dir).map(FocusDisplay),
                    "send-to-display" => return Toward::parse(dir).map(SendToDisplay),
                    "column" => return self::Column::parse(dir).map(Column),
                    "snap" => return self::Snap::parse(dir).map(Snap),
                    "undo" => return steps(dir).map(Undo),
                    "redo" => return steps(dir).map(Redo),
                    "toggle-pointer-focus" => {
                        return match dir {
                            "on" => Some(TogglePointerFocus(Some(true))),
                            "off" => Some(TogglePointerFocus(Some(false))),
                            _ => None,
                        };
                    }
                    _ => {}
                }
                let dir = match dir {
                    "left" => Direction::Left,
                    "right" => Direction::Right,
                    "up" => Direction::Up,
                    "down" => Direction::Down,
                    _ => return None,
                };
                match verb {
                    "focus" => Focus(dir),
                    "move" => Move(dir),
                    "join" => Join(dir),
                    _ => return None,
                }
            }
        })
    }
}

/// How many layout changes `undo 3` or `redo 3` steps: 1 up to the history's 50.
fn steps(text: &str) -> Option<u8> {
    text.parse::<u8>()
        .ok()
        .filter(|count| (1..=super::history::STEPS as u8).contains(count))
}

pub const DESK_COMMANDS: [&str; 11] = [
    "desk-switch",
    "desk-next",
    "desk-previous",
    "desk-back",
    "desk-send",
    "desk-send-and-follow",
    "desk-send-next",
    "desk-send-previous",
    "desk-move-all-then-switch",
    "desk-move-to-display",
    "desk-swap-displays",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskVerb {
    Switch,
    Next,
    Previous,
    Back,
    Send,
    SendAndFollow,
    SendNext,
    SendPrevious,
    MoveAllThenSwitch,
    /// Moves the focused Workspace toward a display, or brings one `here`.
    MoveToDisplay,
    /// Exchanges the Workspaces shown on the focused display and another.
    SwapDisplays,
}

impl DeskVerb {
    pub const ALL: [Self; 11] = [
        Self::Switch,
        Self::Next,
        Self::Previous,
        Self::Back,
        Self::Send,
        Self::SendAndFollow,
        Self::SendNext,
        Self::SendPrevious,
        Self::MoveAllThenSwitch,
        Self::MoveToDisplay,
        Self::SwapDisplays,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Switch => "desk-switch",
            Self::Next => "desk-next",
            Self::Previous => "desk-previous",
            Self::Back => "desk-back",
            Self::Send => "desk-send",
            Self::SendAndFollow => "desk-send-and-follow",
            Self::SendNext => "desk-send-next",
            Self::SendPrevious => "desk-send-previous",
            Self::MoveAllThenSwitch => "desk-move-all-then-switch",
            Self::MoveToDisplay => "desk-move-to-display",
            Self::SwapDisplays => "desk-swap-displays",
        }
    }

    pub fn parse(verb: &str) -> Option<Self> {
        let suffix = verb
            .strip_prefix("workspace-")
            .or_else(|| verb.strip_prefix("desk-"))?;
        Self::ALL
            .into_iter()
            .find(|desk| desk.code().strip_prefix("desk-") == Some(suffix))
    }

    pub const fn needs_name(self) -> bool {
        matches!(
            self,
            Self::Switch
                | Self::Send
                | Self::SendAndFollow
                | Self::MoveAllThenSwitch
                | Self::MoveToDisplay
                | Self::SwapDisplays
        )
    }

    /// Whether the command moves Workspaces between displays: its argument
    /// is a direction, or for `MoveToDisplay`, `here` and a Workspace.
    pub const fn moves_display(self) -> bool {
        matches!(self, Self::MoveToDisplay | Self::SwapDisplays)
    }

    pub const fn steps(self) -> bool {
        matches!(
            self,
            Self::Next | Self::Previous | Self::SendNext | Self::SendPrevious
        )
    }
}

pub fn desk_verb(verb: &str) -> Option<&'static str> {
    DeskVerb::parse(verb).map(DeskVerb::code)
}

pub fn desk_needs_name(command: &str) -> bool {
    DeskVerb::parse(command).is_some_and(DeskVerb::needs_name)
}

pub fn desk_steps(command: &str) -> bool {
    DeskVerb::parse(command).is_some_and(DeskVerb::steps)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeskCommand {
    pub command: DeskVerb,
    pub desk: Option<String>,
    pub no_wrap: bool,
    /// `workspace-switch --toggle`: a press while that Workspace is focused goes back.
    pub toggle: bool,
}

/// Where `workspace-move-to-display` or `workspace-swap-displays` sends a Workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayMove {
    /// The focused Workspace, or the one shown there, toward another display.
    Toward(Toward),
    /// The named Workspace to the focused display.
    Here(String),
}

impl DisplayMove {
    pub fn parse(command: DeskVerb, argument: &str) -> Option<Self> {
        let argument = argument.trim();
        if command == DeskVerb::MoveToDisplay
            && let Some(name) = argument.strip_prefix("here")
            && name.starts_with(char::is_whitespace)
        {
            return Some(Self::Here(name.trim().to_owned()));
        }
        if !command.moves_display() {
            return None;
        }
        Toward::parse(argument).map(Self::Toward)
    }
}

/// The flag that makes a second press of a Workspace's key go back.
pub const TOGGLE: &str = "--toggle";

impl DeskCommand {
    pub fn from_args(verb: &str, args: &[&str]) -> Option<Self> {
        let command = DeskVerb::parse(verb)?;
        if command.moves_display() {
            let argument = args.join(" ");
            return DisplayMove::parse(command, &argument).map(|to| Self {
                command,
                desk: Some(match to {
                    DisplayMove::Here(name) => format!("here {name}"),
                    DisplayMove::Toward(_) => argument.trim().to_owned(),
                }),
                no_wrap: false,
                toggle: false,
            });
        }
        if command.needs_name() {
            let (desk, toggle) = match args {
                [TOGGLE, desk] if command == DeskVerb::Switch => (*desk, true),
                [desk] => match desk.strip_prefix(TOGGLE) {
                    Some(rest)
                        if command == DeskVerb::Switch && rest.starts_with(char::is_whitespace) =>
                    {
                        (rest.trim(), true)
                    }
                    _ => (*desk, false),
                },
                _ => return None,
            };
            return (!desk.is_empty() && desk != TOGGLE).then(|| Self {
                command,
                desk: Some(desk.to_owned()),
                no_wrap: false,
                toggle,
            });
        }
        if command.steps() {
            return match args {
                [] => Some(Self {
                    command,
                    desk: None,
                    no_wrap: false,
                    toggle: false,
                }),
                ["--no-wrap"] => Some(Self {
                    command,
                    desk: None,
                    no_wrap: true,
                    toggle: false,
                }),
                _ => None,
            };
        }
        args.is_empty().then_some(Self {
            command,
            desk: None,
            no_wrap: false,
            toggle: false,
        })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (verb, rest) = match text.split_once(char::is_whitespace) {
            Some((verb, rest)) => (verb, Some(rest.trim()).filter(|s| !s.is_empty())),
            None => (text, None),
        };
        match rest {
            Some(arg) => Self::from_args(verb, &[arg]),
            None => Self::from_args(verb, &[]),
        }
    }
}

pub(super) const RESIZE_STEP: f64 = 50.0;
pub(super) const LEAVES_SCROLLING: &str =
    "This shortcut switches between Tiles and Accordion. Choose one of them first.";
pub(super) const ROTATES_GROUPS: &str = "Rotate split works in Split and in groups in Tiles.";
pub(super) const SWITCHES_STACK: &str = "In Main and stack, this shortcut switches the stack. Focus a window in a stack of two or more.";
pub(super) const NOTHING_THERE: &str = "No tiled window in that direction.";
pub(super) const NO_ZONE_THERE: &str = "No zone in that direction.";

pub(super) fn at_edge(error: &str) -> bool {
    error == NOTHING_THERE || error == NO_ZONE_THERE
}

type Distance = (bool, i64, i64, WindowId);

pub(super) struct NeighbourSearch {
    x: i32,
    y: i32,
    dir: Direction,
    across: bool,
    start: i32,
    end: i32,
    best: Option<(Distance, WindowId, Rect)>,
}

impl NeighbourSearch {
    pub(super) fn new(frame: Rect, dir: Direction) -> Self {
        let (x, y) = frame.centre();
        let across = matches!(dir, Direction::Left | Direction::Right);
        // The span this window covers across the direction of travel.
        let (start, end) = if across {
            (frame.y, frame.y + frame.height)
        } else {
            (frame.x, frame.x + frame.width)
        };
        Self {
            x,
            y,
            dir,
            across,
            start,
            end,
            best: None,
        }
    }

    pub(super) fn consider(&mut self, other: WindowId, f: Rect) {
        let (a, b) = f.centre();
        let dx = i64::from(a) - i64::from(self.x);
        let dy = i64::from(b) - i64::from(self.y);
        let (forward, side) = match self.dir {
            Direction::Left => (-dx, dy),
            Direction::Right => (dx, dy),
            Direction::Up => (-dy, dx),
            Direction::Down => (dy, dx),
        };
        if forward <= 0 {
            return;
        }
        // A window level with this one comes before one off to the side,
        // even when the diagonal one's centre is nearer.
        let beside = if self.across {
            f.y < self.end && self.start < f.y + f.height
        } else {
            f.x < self.end && self.start < f.x + f.width
        };
        let key = (!beside, forward * forward + side * side, side.abs(), other);
        if self.best.is_none_or(|(least, _, _)| key < least) {
            self.best = Some((key, other, f));
        }
    }

    pub(super) fn finish(self) -> Option<(WindowId, Rect)> {
        self.best.map(|(_, id, rect)| (id, rect))
    }
}

pub(super) fn neighbour(
    frames: &[(WindowId, Rect)],
    id: WindowId,
    dir: Direction,
) -> Option<WindowId> {
    let &(_, frame) = frames.iter().find(|(w, _)| *w == id)?;
    let mut search = NeighbourSearch::new(frame, dir);
    for &(other, f) in frames {
        search.consider(other, f);
    }
    search.finish().map(|(target, _)| target)
}

impl Container {
    fn parent_of(
        &mut self,
        id: WindowId,
        inherited: Orientation,
    ) -> Option<(&mut Container, usize, Orientation)> {
        let orientation = self.orientation.unwrap_or(inherited);
        if let Some(index) = self
            .children
            .iter()
            .position(|c| c.node == Node::Window(id))
        {
            return Some((self, index, orientation));
        }
        self.children
            .iter_mut()
            .find_map(|child| match &mut child.node {
                Node::Window(_) => None,
                Node::Container(c) => c.parent_of(id, orientation.opposite()),
            })
    }
    fn accordion_sibling(
        &mut self,
        id: WindowId,
        dir: Direction,
        inherited: Orientation,
    ) -> Option<WindowId> {
        let (parent, index, axis) = self.parent_of(id, inherited)?;
        if parent.mode != Mode::Accordion {
            return None;
        }
        let forward = match (axis, dir) {
            (Orientation::Horizontal, Direction::Right)
            | (Orientation::Vertical, Direction::Down) => true,
            (Orientation::Horizontal, Direction::Left) | (Orientation::Vertical, Direction::Up) => {
                false
            }
            _ => return None,
        };
        let sibling = if forward {
            parent.children.get(index + 1)?
        } else {
            parent.children.get(index.checked_sub(1)?)?
        };
        match &sibling.node {
            Node::Window(other) => Some(*other),
            Node::Container(group) => {
                let windows = group.windows();
                if forward {
                    windows.first().copied()
                } else {
                    windows.last().copied()
                }
            }
        }
    }

    pub(super) fn balance(&mut self) {
        for child in &mut self.children {
            child.weight = 1.0;
            if let Node::Container(c) = &mut child.node {
                c.balance();
            }
        }
    }
    pub(super) fn join(&mut self, id: WindowId, other: WindowId, orientation: Orientation) {
        self.remove(id, orientation);
        let Some((parent, pos, axis)) = self.parent_of(other, orientation) else {
            return;
        };
        let mut group = Container {
            orientation: Some(axis.opposite()),
            ..Default::default()
        };
        group.insert(other);
        group.insert(id);
        parent.children[pos].node = Node::Container(group);
    }

    pub(super) fn toggle_mode(&mut self) {
        if self.mode == Mode::Split {
            self.arrange_again(&self.windows());
        }
        self.mode = match self.mode {
            Mode::Tiles | Mode::Split => Mode::Accordion,
            Mode::Accordion => Mode::Tiles,
            Mode::MainAndStack => Mode::MainAndStack,
            Mode::Scrolling => Mode::Scrolling,
            Mode::Zones => Mode::Zones,
            Mode::Float => Mode::Float,
        };
    }

    pub(super) fn flat_focus_target(
        &self,
        action: Action,
        id: WindowId,
        area: Rect,
    ) -> Result<Option<(WindowId, bool)>, String> {
        use Action::*;
        if matches!(action, Focus(_) | Next | Previous)
            && matches!(self.mode, Mode::Tiles | Mode::Accordion)
        {
            let mut pos = None;
            let mut flat = true;
            for (index, child) in self.children.iter().enumerate() {
                match child.node {
                    Node::Window(window) => {
                        if window == id {
                            pos = Some(index);
                        }
                    }
                    Node::Container(_) => {
                        flat = false;
                        break;
                    }
                }
            }
            if flat {
                let index = pos.ok_or("Focus a tiled window first.")?;
                let len = self.children.len();
                let accordion = self.mode == Mode::Accordion;
                let target_index = match action {
                    Next => (index + 1) % len,
                    Previous => (index + len - 1) % len,
                    Focus(dir) => {
                        let axis = self
                            .orientation
                            .unwrap_or_else(|| Orientation::automatic(area));
                        match (axis, dir) {
                            (Orientation::Horizontal, Direction::Right)
                            | (Orientation::Vertical, Direction::Down) => {
                                if index + 1 < len {
                                    index + 1
                                } else {
                                    return Err(NOTHING_THERE.into());
                                }
                            }
                            (Orientation::Horizontal, Direction::Left)
                            | (Orientation::Vertical, Direction::Up) => {
                                index.checked_sub(1).ok_or(NOTHING_THERE)?
                            }
                            _ => return Err(NOTHING_THERE.into()),
                        }
                    }
                    _ => unreachable!(),
                };
                if let Node::Window(target) = self.children[target_index].node {
                    return Ok(Some((target, accordion)));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn focus_target(
        &mut self,
        action: Action,
        id: WindowId,
        area: Rect,
        gap: InnerGaps,
        padding: i32,
    ) -> Result<Option<(WindowId, bool)>, String> {
        if let Some(target) = self.flat_focus_target(action, id, area)? {
            return Ok(Some(target));
        }
        let target = self.edit(action, id, area, gap, padding)?;
        Ok(target.map(|window| (window, self.has_accordion())))
    }

    pub(super) fn edit(
        &mut self,
        action: Action,
        id: WindowId,
        area: Rect,
        gap: InnerGaps,
        padding: i32,
    ) -> Result<Option<WindowId>, String> {
        use Action::*;
        if self.mode == Mode::Zones && !matches!(action, Next | Previous) {
            return Err("Change this layout in the zone editor.".into());
        }
        if self.mode == Mode::Scrolling && action == Layout {
            return Err(LEAVES_SCROLLING.into());
        }
        if let Move(dir) = action
            && matches!(self.mode, Mode::Tiles | Mode::Accordion)
        {
            let mut pos = None;
            let mut flat = true;
            for (index, child) in self.children.iter().enumerate() {
                match child.node {
                    Node::Window(window) => {
                        if window == id {
                            pos = Some(index);
                        }
                    }
                    Node::Container(_) => {
                        flat = false;
                        break;
                    }
                }
            }
            if flat {
                let index = pos.ok_or("Focus a tiled window first.")?;
                let axis = self
                    .orientation
                    .unwrap_or_else(|| Orientation::automatic(area));
                let target_index = match (axis, dir) {
                    (Orientation::Horizontal, Direction::Right)
                    | (Orientation::Vertical, Direction::Down) => {
                        if index + 1 < self.children.len() {
                            index + 1
                        } else {
                            return Err(NOTHING_THERE.into());
                        }
                    }
                    (Orientation::Horizontal, Direction::Left)
                    | (Orientation::Vertical, Direction::Up) => {
                        index.checked_sub(1).ok_or(NOTHING_THERE)?
                    }
                    _ => return Err(NOTHING_THERE.into()),
                };
                if let (Node::Window(a), Node::Window(b)) = (
                    &self.children[index].node,
                    &self.children[target_index].node,
                ) {
                    let (a, b) = (*a, *b);
                    self.children[index].node = Node::Window(b);
                    self.children[target_index].node = Node::Window(a);
                    return Ok(None);
                }
            }
        }
        let orientation = Orientation::automatic(area);
        let frames = self.frames(area, gap, padding, Some(id));
        let index = frames
            .iter()
            .position(|(w, _)| *w == id)
            .ok_or("Focus a tiled window first.")?;
        match action {
            Next | Previous => {
                let next = if action == Next {
                    (index + 1) % frames.len()
                } else {
                    (index + frames.len() - 1) % frames.len()
                };
                return Ok(Some(frames[next].0));
            }
            Focus(dir) | Move(dir) | Join(dir) => {
                let other = self
                    .accordion_sibling(id, dir, orientation)
                    .or_else(|| neighbour(&frames, id, dir))
                    .ok_or(NOTHING_THERE)?;
                match action {
                    Focus(_) => return Ok(Some(other)),
                    Move(_) => {
                        fn swap(c: &mut Container, a: WindowId, b: WindowId) {
                            for child in &mut c.children {
                                match &mut child.node {
                                    Node::Window(id) if *id == a => *id = b,
                                    Node::Window(id) if *id == b => *id = a,
                                    Node::Container(c) => swap(c, a, b),
                                    _ => {}
                                }
                            }
                        }
                        swap(self, id, other);
                    }
                    _ => {
                        self.join(id, other, orientation);
                    }
                }
            }
            Balance => self.balance(),
            Flatten if self.mode == Mode::Split => {
                let ids: Vec<WindowId> = frames.iter().map(|(w, _)| *w).collect();
                *self = super::split::spiral(&ids, area, gap);
            }
            Flatten => {
                let order: Vec<WindowId> = frames.iter().map(|(w, _)| *w).collect();
                self.arrange_again(&order);
                self.mode = Mode::Tiles;
            }
            RotateSplit
                if self.mode == Mode::MainAndStack
                    && self.children.iter().any(|c| c.node == Node::Window(id)) =>
            {
                return Err(ROTATES_GROUPS.into());
            }
            RotateSplit => super::split::rotate(self, id, area)?,
            MakeMain | MoreInMain | FewerInMain => {
                return Err("This works in the Main and stack layout.".into());
            }
            Layout => {
                let (p, _, _) = self.parent_of(id, orientation).unwrap();
                if p.mode == Mode::MainAndStack {
                    return Err(SWITCHES_STACK.into());
                }
                p.toggle_mode();
            }
            Grow | Shrink => {
                let (parent, pos, axis) = self.parent_of(id, orientation).unwrap();
                if !matches!(parent.mode, Mode::Tiles | Mode::Split | Mode::MainAndStack)
                    || parent.children.len() < 2
                {
                    return Err("Resize needs two adjacent tiles.".into());
                }
                let other = if pos + 1 < parent.children.len() {
                    pos + 1
                } else {
                    pos - 1
                };
                let (_, frame) = frames[index];
                let length = match axis {
                    Orientation::Horizontal => frame.width,
                    Orientation::Vertical => frame.height,
                };
                if length <= 0 {
                    return Err("This tile has no space to resize.".into());
                }
                let units = parent.children[pos].weight / f64::from(length);
                let (to, from) = if action == Grow {
                    (pos, other)
                } else {
                    (other, pos)
                };
                let floor = f64::from(MIN_TILE) * units;
                let delta =
                    (RESIZE_STEP * units).min((parent.children[from].weight - floor).max(0.0));
                parent.children[from].weight -= delta;
                parent.children[to].weight += delta;
            }
            _ => return Err("This command does not edit the tree.".into()),
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    fn tree() -> Container {
        let mut tree = Container::default();
        for id in 1..=3 {
            tree.insert(id);
        }
        tree
    }
    const NO_GAPS: InnerGaps = InnerGaps::all(0);
    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        width: 900,
        height: 600,
    };
    #[test]
    fn commands_follow_spatial_order_and_traverse_nested_groups() {
        let mut tree = tree();
        assert_eq!(
            tree.edit(Focus(Direction::Right), 1, AREA, NO_GAPS, 0),
            Ok(Some(2))
        );
        assert!(
            tree.edit(Move(Direction::Left), 1, AREA, NO_GAPS, 0)
                .is_err()
        );
        tree.edit(Move(Direction::Left), 2, AREA, NO_GAPS, 0)
            .unwrap();
        assert_eq!(tree.windows(), vec![2, 1, 3]);
        tree.edit(Join(Direction::Left), 3, AREA, NO_GAPS, 0)
            .unwrap();
        assert!(matches!(tree.children[1].node, Node::Container(_)));
        assert_eq!(tree.edit(Next, 3, AREA, NO_GAPS, 0), Ok(Some(2)));
        assert_eq!(tree.edit(Previous, 2, AREA, NO_GAPS, 0), Ok(Some(3)));
        tree.edit(Layout, 1, AREA, NO_GAPS, 0).unwrap();
        assert!(matches!(&tree.children[1].node,Node::Container(c) if c.mode==Mode::Accordion));
        tree.edit(Flatten, 2, AREA, NO_GAPS, 0).unwrap();
        assert_eq!(tree.children.len(), 3);
    }
    #[test]
    fn turning_split_into_an_accordion_undoes_the_halves_it_made() {
        let mut focused = super::super::split::spiral(&[1, 2, 3], AREA, NO_GAPS);
        let mut unfocused = focused.clone();
        focused.edit(Layout, 1, AREA, NO_GAPS, 0).unwrap();
        unfocused.toggle_mode();
        for tree in [focused, unfocused] {
            assert_eq!(tree.mode, Mode::Accordion);
            assert_eq!(tree.windows(), [1, 2, 3]);
            assert!(
                tree.frames(AREA, NO_GAPS, 0, Some(1))
                    .iter()
                    .all(|(_, frame)| frame.height == AREA.height)
            );
        }
    }
    #[test]
    fn focus_prefers_the_window_beside_over_a_nearer_one_diagonally() {
        use super::super::tree::Child;
        let row = |left: (WindowId, f64), right: (WindowId, f64)| Child {
            node: Node::Container(Container {
                children: [left, right]
                    .into_iter()
                    .map(|(id, weight)| Child {
                        node: Node::Window(id),
                        weight,
                    })
                    .collect(),
                ..Default::default()
            }),
            weight: 1.0,
        };
        // A narrow window 3 sits under window 1; window 4 fills the rest of
        // the bottom row.
        let mut tree = Container {
            orientation: Some(Orientation::Vertical),
            children: vec![row((1, 1.0), (2, 1.0)), row((3, 1.0), (4, 5.0))],
            ..Default::default()
        };
        let area = Rect {
            x: 0,
            y: 0,
            width: 1200,
            height: 800,
        };
        assert_eq!(
            tree.edit(Focus(Direction::Right), 3, area, NO_GAPS, 0),
            Ok(Some(4))
        );
        assert_eq!(
            tree.edit(Focus(Direction::Left), 4, area, NO_GAPS, 0),
            Ok(Some(3))
        );
        assert_eq!(
            tree.edit(Focus(Direction::Up), 3, area, NO_GAPS, 0),
            Ok(Some(1))
        );
    }

    #[test]
    fn accordion_directions_follow_its_order_not_its_overlapping_frames() {
        let mut tree = Container {
            mode: Mode::Accordion,
            ..Default::default()
        };
        for id in 1..=4 {
            tree.insert(id);
        }
        assert_eq!(
            tree.edit(Focus(Direction::Left), 4, AREA, NO_GAPS, 30),
            Ok(Some(3))
        );
        assert_eq!(
            tree.edit(Focus(Direction::Right), 2, AREA, NO_GAPS, 30),
            Ok(Some(3))
        );
        assert!(
            tree.edit(Focus(Direction::Left), 1, AREA, NO_GAPS, 30)
                .is_err()
        );
        tree.edit(Move(Direction::Left), 4, AREA, NO_GAPS, 30)
            .unwrap();
        assert_eq!(tree.windows(), vec![1, 2, 4, 3]);
    }

    #[test]
    fn desk_verbs_keep_both_spellings_and_refuse_others() {
        assert_eq!(DeskVerb::ALL.map(DeskVerb::code), DESK_COMMANDS);
        for verb in DeskVerb::ALL {
            let suffix = verb.code().strip_prefix("desk-").unwrap();
            assert_eq!(DeskVerb::parse(verb.code()), Some(verb));
            assert_eq!(DeskVerb::parse(&format!("workspace-{suffix}")), Some(verb));
        }
        for unknown in [
            "desk-",
            "workspace-",
            "desk-jump",
            "switch",
            "Workspace-switch",
            "workspace-desk-switch",
            "desks-switch",
            "bar-panel",
        ] {
            assert_eq!(DeskVerb::parse(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn desk_commands_take_a_desk_name_only_when_they_need_one() {
        let parse = DeskCommand::parse;
        assert_eq!(
            parse("desk-switch 1"),
            Some(DeskCommand {
                command: DeskVerb::Switch,
                desk: Some("1".into()),
                no_wrap: false,
                toggle: false,
            })
        );
        assert_eq!(
            parse(" desk-send-and-follow  My Desk ").unwrap().desk,
            Some("My Desk".into())
        );
        assert_eq!(parse("desk-back").unwrap().desk, None);
        for toggled in [
            parse("workspace-switch --toggle My Desk"),
            DeskCommand::from_args("workspace-switch", &["--toggle", "My Desk"]),
        ] {
            assert_eq!(
                toggled,
                Some(DeskCommand {
                    command: DeskVerb::Switch,
                    desk: Some("My Desk".into()),
                    no_wrap: false,
                    toggle: true,
                })
            );
        }
        assert!(!parse("workspace-send --toggle 1").unwrap().toggle);
        assert_eq!(
            parse("workspace-move-to-display here  My Desk")
                .unwrap()
                .desk,
            Some("here My Desk".into())
        );
        assert_eq!(
            DeskCommand::from_args("workspace-move-to-display", &["here", "My Desk"])
                .unwrap()
                .desk,
            Some("here My Desk".into())
        );
        assert_eq!(
            DisplayMove::parse(DeskVerb::MoveToDisplay, "here My Desk"),
            Some(DisplayMove::Here("My Desk".into()))
        );
        for name in [
            "Deep  work",
            "\u{4ed5}\u{4e8b}\u{3000}\u{7528}",
            "Deep\u{a0}work",
        ] {
            let command = parse(&format!("workspace-move-to-display here {name}")).unwrap();
            assert_eq!(
                DisplayMove::parse(DeskVerb::MoveToDisplay, &command.desk.unwrap()),
                Some(DisplayMove::Here(name.into()))
            );
        }
        assert_eq!(
            DisplayMove::parse(DeskVerb::SwapDisplays, "up"),
            Some(DisplayMove::Toward(Toward::Up))
        );
        for bad in [
            "workspace-move-to-display",
            "workspace-move-to-display here",
            "workspace-move-to-display 2",
            "workspace-swap-displays here Code",
            "workspace-swap-displays left --no-wrap",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(parse("workspace-switch --toggle"), None);
        assert_eq!(parse("desk-switch\t1").unwrap().desk, Some("1".into()));
        assert_eq!(
            parse("desk-next --no-wrap"),
            Some(DeskCommand {
                command: DeskVerb::Next,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert_eq!(
            parse(" desk-previous\t--no-wrap "),
            Some(DeskCommand {
                command: DeskVerb::Previous,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert_eq!(
            DeskCommand::from_args("desk-next", &[]),
            Some(DeskCommand {
                command: DeskVerb::Next,
                desk: None,
                no_wrap: false,
                toggle: false,
            })
        );
        assert_eq!(
            DeskCommand::from_args("desk-previous", &["--no-wrap"]),
            Some(DeskCommand {
                command: DeskVerb::Previous,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert_eq!(
            parse("workspace-next --no-wrap"),
            Some(DeskCommand {
                command: DeskVerb::Next,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert_eq!(
            parse(" workspace-previous\t--no-wrap "),
            Some(DeskCommand {
                command: DeskVerb::Previous,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert_eq!(
            DeskCommand::from_args("workspace-next", &[]),
            Some(DeskCommand {
                command: DeskVerb::Next,
                desk: None,
                no_wrap: false,
                toggle: false,
            })
        );
        assert_eq!(
            DeskCommand::from_args("workspace-previous", &["--no-wrap"]),
            Some(DeskCommand {
                command: DeskVerb::Previous,
                desk: None,
                no_wrap: true,
                toggle: false,
            })
        );
        assert!(desk_steps("workspace-next"));
        assert!(desk_steps("workspace-previous"));
        assert!(!desk_steps("workspace-back"));
        for command in DESK_COMMANDS
            .into_iter()
            .filter(|command| !DeskVerb::parse(command).unwrap().moves_display())
        {
            let workspace_spelling =
                format!("workspace-{}", command.strip_prefix("desk-").unwrap());
            for spelling in [command, workspace_spelling.as_str()] {
                let name = desk_needs_name(spelling);
                let steps = desk_steps(spelling);
                assert_eq!(parse(spelling).is_some(), !name, "{spelling}");
                assert_eq!(
                    parse(&format!("{spelling} 2")).is_some(),
                    name,
                    "{spelling}"
                );
                assert_eq!(
                    parse(&format!("{spelling} --no-wrap")).is_some(),
                    name || steps,
                    "{spelling}"
                );
                assert_eq!(
                    DeskCommand::from_args(spelling, &["--no-wrap"]).is_some(),
                    name || steps,
                    "{spelling}"
                );
                if let Some(parsed) = parse(&format!("{spelling} --no-wrap")) {
                    assert_eq!(parsed.command.code(), command, "{spelling}");
                    assert_eq!(parsed.no_wrap, steps, "{spelling}");
                }
            }
        }
        for bad in [
            "desk-switch ",
            "workspace-switch ",
            "desk-jump 1",
            "workspace-jump 1",
            "desk-next --wrap",
            "workspace-next --wrap",
            "desk-previous --wrap",
            "workspace-previous --wrap",
            "desk-next --NO-WRAP",
            "workspace-next --NO-WRAP",
            "desk-next --no-wrap --no-wrap",
            "workspace-next --no-wrap --no-wrap",
            "desk-previous --no-wrap 1",
            "workspace-previous --no-wrap 1",
            "desk-back --no-wrap",
            "workspace-back --no-wrap",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(
            DeskCommand::from_args("workspace-next", &["--no-wrap", "--no-wrap"]),
            None
        );
        assert_eq!(
            DeskCommand::from_args("workspace-switch", &["1", "--no-wrap"]),
            None
        );
        assert_eq!(
            DeskCommand::from_args("desk-next", &["--no-wrap", "--no-wrap"]),
            None
        );
        assert_eq!(
            DeskCommand::from_args("desk-switch", &["1", "--no-wrap"]),
            None
        );
        assert_eq!(Action::parse("desk-switch 1"), None);
    }

    #[test]
    fn bar_focus_is_a_command_without_arguments() {
        assert_eq!(Action::parse("bar-focus"), Some(BarFocus));
        assert_eq!(Action::parse("bar-focus left"), None);
        assert_eq!(Action::parse("bar-panel ai"), Some(BarPanel("aiUsage")));
        assert_eq!(
            Action::parse("bar-panel network"),
            Some(BarPanel("network"))
        );
        assert_eq!(
            Action::parse("bar-panel bluetooth"),
            Some(BarPanel("bluetooth"))
        );
        assert_eq!(Action::parse("bar-panel teams"), Some(BarPanel("teams")));
        assert_eq!(Action::parse("bar-panel github"), Some(BarPanel("github")));
        assert_eq!(Action::parse("bar-panel other"), None);
    }

    #[test]
    fn display_awake_is_a_command_without_arguments_and_never_edits_the_tree() {
        assert_eq!(
            Action::parse("toggle-display-awake"),
            Some(ToggleDisplayAwake)
        );
        assert_eq!(Action::parse("toggle-display-awake off"), None);
        assert!(
            tree()
                .edit(ToggleDisplayAwake, 1, AREA, NO_GAPS, 0)
                .is_err()
        );
    }

    #[test]
    fn toggle_nimble_is_a_command_without_arguments_and_never_edits_the_tree() {
        assert_eq!(Action::parse("toggle-nimble"), Some(ToggleNimble));
        assert_eq!(Action::parse("toggle-nimble now"), None);
        assert!(tree().edit(ToggleNimble, 1, AREA, NO_GAPS, 0).is_err());
    }

    #[test]
    fn bar_focus_does_not_edit_the_tree() {
        assert!(tree().edit(BarFocus, 1, AREA, NO_GAPS, 0).is_err());
    }

    #[test]
    fn repeated_grow_and_shrink_never_squeeze_a_tile_below_the_smallest_tile() {
        let widths = |tree: &Container| {
            tree.frames(AREA, NO_GAPS, 0, None)
                .into_iter()
                .map(|(_, r)| r.width)
                .collect::<Vec<_>>()
        };
        let mut shrunk = tree();
        let mut grown = tree();
        for _ in 0..12 {
            let _ = shrunk.edit(Shrink, 1, AREA, NO_GAPS, 0);
            let _ = grown.edit(Grow, 1, AREA, NO_GAPS, 0);
        }
        assert!(widths(&shrunk)[0] >= MIN_TILE, "{:?}", widths(&shrunk));
        assert!(widths(&grown)[1] >= MIN_TILE, "{:?}", widths(&grown));
        assert_eq!(widths(&shrunk).iter().sum::<i32>(), AREA.width);
    }

    #[test]
    fn resize_transfers_fifty_points_and_balance_restores_equal_shares() {
        let mut tree = tree();
        tree.edit(Grow, 1, AREA, NO_GAPS, 0).unwrap();
        let widths = |tree: &Container| {
            tree.frames(AREA, NO_GAPS, 0, None)
                .into_iter()
                .map(|(_, r)| r.width)
                .collect::<Vec<_>>()
        };
        assert_eq!(widths(&tree), vec![350, 250, 300]);
        tree.edit(Shrink, 1, AREA, NO_GAPS, 0).unwrap();
        assert_eq!(widths(&tree), vec![300, 300, 300]);
        tree.edit(Grow, 3, AREA, NO_GAPS, 0).unwrap();
        tree.edit(Balance, 3, AREA, NO_GAPS, 0).unwrap();
        assert_eq!(widths(&tree), vec![300, 300, 300]);
    }

    #[test]
    fn display_layout_column_and_snap_commands_are_read_by_name() {
        assert_eq!(
            Action::parse("focus-display left"),
            Some(FocusDisplay(Toward::Left))
        );
        assert_eq!(
            Action::parse("send-to-display next"),
            Some(SendToDisplay(Toward::Next))
        );
        assert_eq!(
            Action::parse("layout scrolling"),
            Some(SetLayout(Mode::Scrolling))
        );
        assert_eq!(Action::parse("layout float"), Some(SetLayout(Mode::Float)));
        assert_eq!(
            Action::parse("column cycle-width"),
            Some(Action::Column(super::Column::CycleWidth))
        );
        assert!(matches!(
            Action::parse("snap left-two-thirds"),
            Some(Action::Snap(_))
        ));
        assert_eq!(Action::parse("show-keys"), Some(ShowKeys));
        assert_eq!(Action::parse("rule-from-window"), Some(RuleFromWindow));
        assert_eq!(
            Action::parse("focus-display up"),
            Some(FocusDisplay(Toward::Up))
        );
        assert_eq!(
            Action::parse("send-to-display down"),
            Some(SendToDisplay(Toward::Down))
        );
        for unknown in [
            "focus-display above",
            "layout grid",
            "column",
            "snap everywhere",
        ] {
            assert_eq!(Action::parse(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn only_snap_the_window_and_the_key_list_work_with_window_management_off() {
        for command in ["snap left", "show-keys", "toggle-nimble"] {
            assert!(Action::parse(command).unwrap().standing(), "{command}");
        }
        for command in ["focus left", "layout tiles", "focus-display next"] {
            assert!(!Action::parse(command).unwrap().standing(), "{command}");
        }
    }
}
