//! The keys overlay: every action of the active keymap once, by topic, the topics flowing into
//! columns (S043, S067; D050, D055, D063, D070).

use crossterm::event::{KeyCode as CtKey, KeyEvent, KeyEventKind, MouseEventKind};
use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{
    self, Action, Context, ContextListing, KeyCode, KeyNotation, KeySequence, Keymap, Modifiers,
    Topic,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Widget};

use crate::ui::colors::Styles;
use crate::ui::input;
use crate::ui::text::text_width;

/// The share of the screen the box may take at most, in tenths (D070).
const MAX_SHARE: u16 = 9;

/// The lines a wheel step scrolls, as in the panes (D061).
const WHEEL_STEP: usize = 3;

/// The blank columns between the border and the text, on each side.
const PAD: usize = 1;
/// The blank columns between an action's keys and its label (D070).
const GAP: usize = 2;
/// The blank columns between two columns of topics (D070).
const COLUMN_GAP: usize = 1;

/// The mark after a key bound only in the sidebar, for an action with other keys (D070).
const SIDEBAR_MARK: &str = " (sidebar)";

/// One line of a topic: the keys in the chosen notation and the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The keys, joined by `, `, such as `alt+down, ctrl+d` or `⌃W l`.
    pub keys: String,
    /// The human label, such as `next change`.
    pub label: String,
}

/// A topic's heading and lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The heading, the topic's name, such as `Changes` or `Sidebar list` (D070).
    pub title: &'static str,
    /// The lines, in the order of S033's action table.
    pub rows: Vec<Row>,
}

/// What the overlay did with a key: the key never goes on to the panes (D050, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The overlay took the key and stays open.
    Consumed,
    /// The overlay took the key and closed.
    Closed,
}

/// One column of topics on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Column {
    /// The sections it holds, as indices, in order.
    sections: Vec<usize>,
    /// The sizes of those sections stacked with a blank line between them.
    size: Measure,
}

/// The topics placed in columns.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Layout {
    columns: Vec<Column>,
    /// The columns' widths with the gaps between them.
    width: usize,
    /// The tallest column's lines.
    height: usize,
}

/// The sizes of a section, or of sections stacked in a column: the widest keys, where the
/// labels start after the gap, the widest label and heading, and the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Measure {
    keys: usize,
    label: usize,
    heading: usize,
    lines: usize,
}

impl Measure {
    /// `self` with `below` stacked under it after a blank line.
    fn stack(self, below: Measure) -> Measure {
        Measure {
            keys: self.keys.max(below.keys),
            label: self.label.max(below.label),
            heading: self.heading.max(below.heading),
            lines: self.lines + 1 + below.lines,
        }
    }

    /// The width: the widest line or heading.
    fn width(&self) -> usize {
        (self.keys + GAP + self.label).max(self.heading)
    }

    fn of(section: &Section) -> Measure {
        let widest = |width: fn(&Row) -> usize| section.rows.iter().map(width).max().unwrap_or(0);
        Measure {
            keys: widest(|r| text_width(&r.keys)),
            label: widest(|r| text_width(&r.label)),
            heading: text_width(section.title),
            lines: 1 + section.rows.len(),
        }
    }
}

/// A key listed on an action's line: a key sequence or a vim command.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ListedKey {
    Keys(KeySequence),
    Command(String),
}

/// The overlay and its scroll position.
#[derive(Debug, Clone)]
pub struct KeysOverlay {
    sections: Vec<Section>,
    /// The sizes of `sections`, one each.
    measures: Vec<Measure>,
    /// The single keys bound to `show-keys` in any context, which close the overlay; the hint
    /// names the comparison ones.
    close_keys: Vec<keymap::KeyEvent>,
    hint: String,
    scroll: usize,
}

impl KeysOverlay {
    /// An overlay over `keymap`, the active keymap `name` with its overrides applied. Bindings
    /// that need the kitty protocol are listed only when `kitty` is true. Keys are written in
    /// `notation` (D070).
    pub fn new(
        keymap: &Keymap,
        name: KeymapName,
        kitty: bool,
        notation: KeyNotation,
    ) -> KeysOverlay {
        let section = match name {
            KeymapName::Meld => KeySection::Meld,
            KeymapName::Vim => KeySection::VimNormal,
        };
        let listing = keymap
            .table(section)
            .map(|t| t.listing())
            .unwrap_or_default();
        let defaults = Keymap::defaults(name)
            .table(section)
            .map(|t| t.listing())
            .unwrap_or_default();
        let show_keys = || {
            listing.iter().flat_map(move |l| {
                l.bindings
                    .iter()
                    .filter(move |b| b.action == Some(Action::ShowKeys) && (kitty || !b.kitty_only))
                    .filter_map(move |b| Some((l.context, single_key(&b.keys)?)))
            })
        };
        let hint_keys: Vec<keymap::KeyEvent> = show_keys()
            .filter(|&(context, _)| context == Context::Comparison)
            .map(|(_, key)| key)
            .collect();
        let close_keys: Vec<keymap::KeyEvent> = show_keys().map(|(_, key)| key).collect();
        let sections: Vec<Section> = Topic::ALL
            .iter()
            .map(|&topic| Section {
                title: topic.title(),
                rows: topic_rows(&listing, &defaults, topic, kitty, notation),
            })
            .filter(|s| !s.rows.is_empty())
            .collect();
        KeysOverlay {
            measures: sections.iter().map(Measure::of).collect(),
            sections,
            close_keys,
            hint: close_hint(&hint_keys, notation),
            scroll: 0,
        }
    }

    /// The topics, in the order of D070; a topic without a binding is left out.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// How to close the overlay: `esc` or the key of `show-keys`, with the word `close`.
    pub fn close_hint(&self) -> &str {
        &self.hint
    }

    /// The box of the overlay on a screen of `screen`: centred, at most 90% of its width and
    /// height (D070).
    pub fn frame(&self, screen: Rect) -> Rect {
        self.frame_of(screen, &self.layout(screen))
    }

    /// The box on `screen` around `layout`, the topics as [`KeysOverlay::layout`] places them
    /// there.
    fn frame_of(&self, screen: Rect, layout: &Layout) -> Rect {
        let (max_width, max_height) = max_box(screen);
        let fit = |content: usize, max: u16| u16::try_from(content + 2).map_or(max, |c| c.min(max));
        let width = fit(
            layout.width.max(text_width(&self.hint)) + 2 * PAD,
            max_width,
        );
        let height = fit(layout.height, max_height);
        Rect::new(
            screen.x + (screen.width - width) / 2,
            screen.y + (screen.height - height) / 2,
            width,
            height,
        )
    }

    /// The first line of the list shown, from 0.
    pub fn scroll(&self) -> usize {
        self.scroll
    }

    /// Takes a key: scrolls, closes on `esc` or the key of `show-keys`, ignores the rest.
    pub fn key(&mut self, key: KeyEvent, screen: Rect) -> Outcome {
        if key.kind == KeyEventKind::Release {
            return Outcome::Consumed;
        }
        if key.code == CtKey::Esc
            || input::key_event(key).is_some_and(|k| self.close_keys.contains(&k))
        {
            return Outcome::Closed;
        }
        if key.modifiers.is_empty() {
            let (viewport, max_scroll) = self.scroll_room(screen);
            let page = viewport.max(1);
            match key.code {
                CtKey::Up | CtKey::Char('k') => self.scroll_up(1),
                CtKey::Down | CtKey::Char('j') => self.scroll_down(1, max_scroll),
                CtKey::PageUp => self.scroll_up(page),
                CtKey::PageDown => self.scroll_down(page, max_scroll),
                _ => {}
            }
        }
        Outcome::Consumed
    }

    /// Takes a mouse wheel step (`ScrollUp` or `ScrollDown`).
    pub fn wheel(&mut self, kind: MouseEventKind, screen: Rect) {
        match kind {
            MouseEventKind::ScrollUp => self.scroll_up(WHEEL_STEP),
            MouseEventKind::ScrollDown => {
                let (_, max_scroll) = self.scroll_room(screen);
                self.scroll_down(WHEEL_STEP, max_scroll);
            }
            _ => {}
        }
    }

    /// Draws the overlay's box, centred on `screen`, into `buf`, with the focus look of D070:
    /// the box's border and the topic headings in the focused border's style of `styles`, the
    /// keys, the labels and the footer hint in the normal text style.
    ///
    /// `screen` is the area the overlay covers, inside `buf`'s area and the same one given to
    /// [`KeysOverlay::key`] and [`KeysOverlay::wheel`]: the scroll limits are measured on it, so
    /// a part of the box outside the buffer would hide the end of the list.
    pub fn render_styled(&self, screen: Rect, buf: &mut Buffer, styles: &Styles) {
        self.draw(screen, buf, styles.focused_border());
    }

    /// As [`KeysOverlay::render_styled`] without any style: only the tests of S043 and S067 use
    /// it, unchanged, to check the overlay's layout, text and scrolling (S103 AC5).
    #[cfg(test)]
    pub fn render(&self, screen: Rect, buf: &mut Buffer) {
        self.draw(screen, buf, Style::new());
    }

    /// Draws the box with its border and the topic headings in `focus`; the keys, the labels
    /// and the footer hint take the normal text style.
    fn draw(&self, screen: Rect, buf: &mut Buffer, focus: Style) {
        let layout = self.layout(screen);
        let full = self.frame_of(screen, &layout);
        let scroll = self.scroll.min(max_scroll(&layout, full));
        let frame = full.intersection(buf.area);
        Clear.render(frame, buf);
        // The hint is patched onto the border's cells, so it undoes the border's style.
        let hint = Line::from(self.hint.as_str())
            .style(Style::reset())
            .centered();
        let block = Block::bordered().border_style(focus).title_bottom(hint);
        let inner = block.inner(frame);
        block.render(frame, buf);
        let viewport = usize::from(inner.height);
        let mut put = |x: usize, line: usize, text: &str, style: Style| {
            let Some(row) = line.checked_sub(scroll).filter(|&r| r < viewport) else {
                return;
            };
            let (Ok(x), Ok(row)) = (u16::try_from(x), u16::try_from(row)) else {
                return;
            };
            let x = inner.x.saturating_add(x);
            if x < inner.right() {
                let room = usize::from(inner.right() - x);
                buf.set_stringn(x, inner.y + row, text, room, style);
            }
        };
        let mut left = PAD;
        for column in &layout.columns {
            let mut line = 0;
            for (n, &i) in column.sections.iter().enumerate() {
                if n > 0 {
                    line += 1;
                }
                let section = &self.sections[i];
                put(left, line, section.title, focus);
                for row in &section.rows {
                    line += 1;
                    put(left, line, &row.keys, Style::new());
                    put(
                        left + column.size.keys + GAP,
                        line,
                        &row.label,
                        Style::new(),
                    );
                }
                line += 1;
            }
            left += column.size.width() + COLUMN_GAP;
        }
    }

    /// The topics placed in columns on `screen`: as many columns as fit the box's width, each
    /// filled top to bottom up to the box's height; when they do not fit, the columns grow
    /// taller, and fewer, until they do, and the list scrolls (D070).
    fn layout(&self, screen: Rect) -> Layout {
        let (max_width, max_height) = max_box(screen);
        let room_width = usize::from(max_width).saturating_sub(2 + 2 * PAD);
        let room_height = usize::from(max_height).saturating_sub(2).max(1);
        let all = self.flow(usize::MAX);
        (room_height..all.height)
            .map(|height| self.flow(height))
            .find(|layout| layout.width <= room_width)
            .unwrap_or(all)
    }

    /// The topics flowed into columns of at most `height` lines; a topic taller than that has a
    /// column of its own.
    fn flow(&self, height: usize) -> Layout {
        let mut columns: Vec<Column> = Vec::new();
        for (i, &m) in self.measures.iter().enumerate() {
            match columns.last_mut() {
                Some(column) if column.size.stack(m).lines <= height => {
                    column.sections.push(i);
                    column.size = column.size.stack(m);
                }
                _ => columns.push(Column {
                    sections: vec![i],
                    size: m,
                }),
            }
        }
        let width = columns.iter().map(|c| c.size.width()).sum::<usize>()
            + COLUMN_GAP * columns.len().saturating_sub(1);
        let height = columns.iter().map(|c| c.size.lines).max().unwrap_or(0);
        Layout {
            columns,
            width,
            height,
        }
    }

    /// The lines the box shows at once on `screen` and the largest scroll, from one layout.
    fn scroll_room(&self, screen: Rect) -> (usize, usize) {
        let layout = self.layout(screen);
        let frame = self.frame_of(screen, &layout);
        (viewport(frame), max_scroll(&layout, frame))
    }

    fn scroll_up(&mut self, lines: usize) {
        self.scroll = self.scroll.saturating_sub(lines);
    }

    fn scroll_down(&mut self, lines: usize, max_scroll: usize) {
        self.scroll = (self.scroll + lines).min(max_scroll);
    }
}

/// The lines of the list the box `frame` shows at once, inside its border.
fn viewport(frame: Rect) -> usize {
    usize::from(frame.height.saturating_sub(2))
}

/// The last first line: the one that shows the end of `layout` at the bottom of the box `frame`.
fn max_scroll(layout: &Layout, frame: Rect) -> usize {
    layout.height.saturating_sub(viewport(frame))
}

/// The largest box on `screen`: 90% of its width and height, rounded down (D070).
fn max_box(screen: Rect) -> (u16, u16) {
    let share = |n: u16| u16::try_from(u32::from(n) * u32::from(MAX_SHARE) / 10).unwrap_or(n);
    (share(screen.width), share(screen.height))
}

/// The lines of `topic` from `listing`, the live table, with keys in `notation`; `defaults`, the
/// built-in table, orders each action's keys (D070). The prompts, the find bar and the command
/// line hold no action of their own (see [`Topic`]), so their lines come from their contexts and
/// commands.
fn topic_rows(
    listing: &[ContextListing],
    defaults: &[ContextListing],
    topic: Topic,
    kitty: bool,
    notation: KeyNotation,
) -> Vec<Row> {
    match topic {
        Topic::Prompts => fixed_rows(listing, Context::Prompts, notation),
        Topic::FindBar => fixed_rows(listing, Context::FindBar, notation),
        Topic::CommandLine => command_rows(listing),
        _ => Action::all()
            .iter()
            .filter(|a| a.topic() == topic)
            .filter_map(|&action| {
                let keys = action_keys(listing, defaults, action, kitty, notation)?;
                Some(Row {
                    keys,
                    label: action.label().to_string(),
                })
            })
            .collect(),
    }
}

/// The keys of `action` on its line, in table order: those of the built-in table `defaults` in
/// its order, then those the user's overrides bound to it; each once. The keys are every binding
/// of every context of `listing`, then the vim commands that run the action alone; a key bound
/// only in the sidebar is marked when the action has another key (D070). `None` when the action
/// has no key.
fn action_keys(
    listing: &[ContextListing],
    defaults: &[ContextListing],
    action: Action,
    kitty: bool,
    notation: KeyNotation,
) -> Option<String> {
    let mut keys = listed_keys(listing, action, kitty);
    if keys.is_empty() {
        return None;
    }
    let built_in = listed_keys(defaults, action, true);
    keys.sort_by_key(|(key, _)| {
        built_in
            .iter()
            .position(|(k, _)| k == key)
            .unwrap_or(usize::MAX)
    });
    let others = keys.iter().any(|(_, sidebar)| !sidebar);
    let written: Vec<String> = keys
        .iter()
        .map(|(key, sidebar)| {
            let text = match key {
                ListedKey::Keys(keys) => notation.sequence(keys),
                ListedKey::Command(name) => name.clone(),
            };
            if *sidebar && others {
                text + SIDEBAR_MARK
            } else {
                text
            }
        })
        .collect();
    Some(written.join(", "))
}

/// The keys of `action` in `listing`, in its order, each once with whether it is bound only in
/// the sidebar: every binding of every context (outside the kitty protocol unless `kitty`), then
/// the vim commands that run the action alone.
fn listed_keys(listing: &[ContextListing], action: Action, kitty: bool) -> Vec<(ListedKey, bool)> {
    let mut keys: Vec<(ListedKey, bool)> = Vec::new();
    let mut add = |key: ListedKey, sidebar: bool| match keys.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 &= sidebar,
        None => keys.push((key, sidebar)),
    };
    for l in listing {
        for b in &l.bindings {
            if b.action == Some(action) && (kitty || !b.kitty_only) {
                add(
                    ListedKey::Keys(b.keys.clone()),
                    l.context == Context::Sidebar,
                );
            }
        }
        for c in &l.commands {
            if c.actions == [action] {
                add(ListedKey::Command(c.name.clone()), false);
            }
        }
    }
    keys
}

/// The keys without an action of `context`, one line per fixed label with its keys in table
/// order (D063, D070).
fn fixed_rows(listing: &[ContextListing], context: Context, notation: KeyNotation) -> Vec<Row> {
    let mut rows: Vec<(&str, Vec<String>)> = Vec::new();
    let bindings = listing
        .iter()
        .filter(|l| l.context == context)
        .flat_map(|l| &l.bindings)
        .filter(|b| b.action.is_none());
    for b in bindings {
        let keys = notation.sequence(&b.keys);
        match rows.iter_mut().find(|(label, _)| *label == b.label()) {
            Some((_, have)) => have.push(keys),
            None => rows.push((b.label(), vec![keys])),
        }
    }
    rows.into_iter()
        .map(|(label, keys)| Row {
            keys: keys.join(", "),
            label: label.to_string(),
        })
        .collect()
}

/// The vim commands that run more than one action, one line per list of actions (D070).
fn command_rows(listing: &[ContextListing]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for c in listing.iter().flat_map(|l| &l.commands) {
        if c.actions.len() == 1 {
            continue;
        }
        let label = c
            .actions
            .iter()
            .map(|a| a.label())
            .collect::<Vec<_>>()
            .join(" ");
        match rows.iter_mut().find(|r| r.label == label) {
            Some(row) => {
                row.keys.push_str(", ");
                row.keys.push_str(&c.name);
            }
            None => rows.push(Row {
                keys: c.name.clone(),
                label,
            }),
        }
    }
    rows
}

/// The hint naming `esc` and the keys of `show-keys` in `notation`: `esc or ctrl+p to close`.
fn close_hint(keys: &[keymap::KeyEvent], notation: KeyNotation) -> String {
    let esc = keymap::KeyEvent::new(KeyCode::Esc, Modifiers::default());
    let names: Vec<String> = std::iter::once(&esc)
        .chain(keys)
        .map(|key| notation.key(key))
        .collect();
    let list = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => names.concat(),
    };
    format!("{list} to close")
}

/// The key of a one-key sequence.
fn single_key(keys: &KeySequence) -> Option<keymap::KeyEvent> {
    match keys.events() {
        [key] => Some(*key),
        _ => None,
    }
}

#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod tests;
