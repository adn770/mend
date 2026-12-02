//! The keys overlay: every binding of the active keymap, by context (S043; D050, D055, D063).

use crossterm::event::{KeyCode as CtKey, KeyEvent, KeyEventKind, MouseEventKind};
use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{self, Action, Context, KeyNotation, KeySequence, Keymap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Widget};

use crate::ui::input;
use crate::ui::text::text_width;

/// The share of the screen the box may take at most, in tenths (D063).
const MAX_SHARE: u16 = 8;

/// The lines a wheel step scrolls, as in the panes (D061).
const WHEEL_STEP: usize = 3;

/// The blank columns between the border and the text, and between the keys and the label.
const PAD: usize = 1;
const GAP: usize = 2;

/// One row of a section: the keys in the notation of the configuration file and the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The keys, such as `ctrl+w l` or `:help`.
    pub keys: String,
    /// The human label, such as `next change`.
    pub label: String,
}

/// A context's heading and rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The heading: `Comparison`, `Sidebar`, `Conflicts`, `Prompts`, `Find` or `Command line`.
    pub title: &'static str,
    /// The rows, in table order.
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

/// One line of the list inside the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    /// The heading of section `.0`.
    Heading(usize),
    /// Row `.1` of section `.0`.
    Row(usize, usize),
    /// The blank line between two sections.
    Blank,
}

/// The overlay and its scroll position.
#[derive(Debug, Clone)]
pub struct KeysOverlay {
    sections: Vec<Section>,
    items: Vec<Item>,
    /// The single keys bound to `show-keys` in any context, which close the overlay; the hint
    /// names the comparison ones.
    close_keys: Vec<keymap::KeyEvent>,
    hint: String,
    keys_width: usize,
    width: usize,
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
        let _ = notation;
        let section = match name {
            KeymapName::Meld => KeySection::Meld,
            KeymapName::Vim => KeySection::VimNormal,
        };
        let listing = keymap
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
        let sections: Vec<Section> = listing
            .into_iter()
            .map(|l| Section {
                title: title(l.context),
                rows: l
                    .bindings
                    .iter()
                    .filter(|b| kitty || !b.kitty_only)
                    .map(|b| Row {
                        keys: b.keys.to_string(),
                        label: b.label().to_string(),
                    })
                    .chain(l.commands.iter().map(|c| {
                        Row {
                            keys: c.name.clone(),
                            label: c
                                .actions
                                .iter()
                                .map(|a| a.label())
                                .collect::<Vec<_>>()
                                .join(" "),
                        }
                    }))
                    .collect(),
            })
            .filter(|s| !s.rows.is_empty())
            .collect();
        let hint = close_hint(&hint_keys);
        let rows = || sections.iter().flat_map(|s| &s.rows);
        let keys_width = rows().map(|r| text_width(&r.keys)).max().unwrap_or(0);
        let label_width = rows().map(|r| text_width(&r.label)).max().unwrap_or(0);
        let heading_width = sections
            .iter()
            .map(|s| text_width(s.title))
            .max()
            .unwrap_or(0);
        let width = (keys_width + GAP + label_width)
            .max(heading_width)
            .max(text_width(&hint))
            + 2 * PAD;
        let mut items = Vec::new();
        for (i, s) in sections.iter().enumerate() {
            if i > 0 {
                items.push(Item::Blank);
            }
            items.push(Item::Heading(i));
            items.extend((0..s.rows.len()).map(|r| Item::Row(i, r)));
        }
        KeysOverlay {
            sections,
            items,
            close_keys,
            hint,
            keys_width,
            width,
            scroll: 0,
        }
    }

    /// The sections, in the order Comparison, Sidebar, Conflicts, Prompts, Find, Command line;
    /// a context without rows is left out.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// How to close the overlay: `esc` or the key of `show-keys`, with the word `close`.
    pub fn close_hint(&self) -> &str {
        &self.hint
    }

    /// The box of the overlay on a screen of `screen`: centred, at most 80% of its width and
    /// height.
    pub fn frame(&self, screen: Rect) -> Rect {
        let share = |n: u16| u16::try_from(u32::from(n) * u32::from(MAX_SHARE) / 10).unwrap_or(n);
        let fit = |content: usize, max: u16| u16::try_from(content + 2).map_or(max, |c| c.min(max));
        let width = fit(self.width, share(screen.width));
        let height = fit(self.items.len(), share(screen.height));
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
            let page = self.viewport(screen).max(1);
            match key.code {
                CtKey::Up | CtKey::Char('k') => self.scroll_up(1),
                CtKey::Down | CtKey::Char('j') => self.scroll_down(1, screen),
                CtKey::PageUp => self.scroll_up(page),
                CtKey::PageDown => self.scroll_down(page, screen),
                _ => {}
            }
        }
        Outcome::Consumed
    }

    /// Takes a mouse wheel step (`ScrollUp` or `ScrollDown`).
    pub fn wheel(&mut self, kind: MouseEventKind, screen: Rect) {
        match kind {
            MouseEventKind::ScrollUp => self.scroll_up(WHEEL_STEP),
            MouseEventKind::ScrollDown => self.scroll_down(WHEEL_STEP, screen),
            _ => {}
        }
    }

    /// Draws the overlay's box, centred on `screen`, into `buf`.
    ///
    /// `screen` is the area the overlay covers, inside `buf`'s area and the same one given to
    /// [`KeysOverlay::key`] and [`KeysOverlay::wheel`]: the scroll limits are measured on it, so
    /// a part of the box outside the buffer would hide the end of the list.
    pub fn render(&self, screen: Rect, buf: &mut Buffer) {
        let frame = self.frame(screen).intersection(buf.area);
        Clear.render(frame, buf);
        let block = Block::bordered().title_bottom(Line::from(self.hint.as_str()).centered());
        let inner = block.inner(frame);
        block.render(frame, buf);
        let scroll = self.scroll.min(self.max_scroll(screen));
        let left = inner.x.saturating_add(u16::try_from(PAD).unwrap_or(0));
        let label_x = left.saturating_add(u16::try_from(self.keys_width + GAP).unwrap_or(u16::MAX));
        let visible = self
            .items
            .iter()
            .skip(scroll)
            .take(usize::from(inner.height));
        for (y, item) in (inner.y..).zip(visible) {
            let mut put = |x: u16, text: &str| {
                if x < inner.right() {
                    let room = usize::from(inner.right() - x);
                    buf.set_stringn(x, y, text, room, Style::new());
                }
            };
            match *item {
                Item::Heading(s) => put(left, self.sections[s].title),
                Item::Row(s, r) => {
                    let row = &self.sections[s].rows[r];
                    put(left, &row.keys);
                    put(label_x, &row.label);
                }
                Item::Blank => {}
            }
        }
    }

    /// The lines of the list the box shows at once on `screen`.
    fn viewport(&self, screen: Rect) -> usize {
        usize::from(self.frame(screen).height.saturating_sub(2))
    }

    /// The last first line: the one that shows the end of the list at the bottom of the box.
    fn max_scroll(&self, screen: Rect) -> usize {
        self.items.len().saturating_sub(self.viewport(screen))
    }

    fn scroll_up(&mut self, lines: usize) {
        self.scroll = self.scroll.saturating_sub(lines);
    }

    fn scroll_down(&mut self, lines: usize, screen: Rect) {
        self.scroll = (self.scroll + lines).min(self.max_scroll(screen));
    }
}

/// The heading of a context (D063).
fn title(context: Context) -> &'static str {
    match context {
        Context::Comparison => "Comparison",
        Context::Sidebar => "Sidebar",
        Context::Conflicts => "Conflicts",
        Context::Prompts => "Prompts",
        Context::FindBar => "Find",
        Context::CommandLine => "Command line",
    }
}

/// The hint naming `esc` and the keys of `show-keys`: `esc or ctrl+p to close`.
fn close_hint(keys: &[keymap::KeyEvent]) -> String {
    let names: Vec<String> = std::iter::once("esc".to_string())
        .chain(keys.iter().map(ToString::to_string))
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
mod tests;
