//! The commit navigator of history mode: its size, its panels' text and the details of a commit
//! (S085; D012, D031, D057, D063, D067, D076).

use std::time::SystemTime;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use mend_core::git::Commit;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Clear, Widget};

use super::colors::Styles;
use super::sidebar::selected_row_style;
use super::text::{ELLIPSIS, char_width, text_width};

#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod tests;

/// The fewest rows the navigator takes (D076).
pub const MIN_ROWS: u16 = 5;

/// The screens shorter than this many rows start with the navigator hidden (D076).
const SHOWN_FROM_ROWS: u16 = 20;

/// How dates are shown in the details (D067).
const DATE_FORMAT: &str = "%Y-%m-%d %H:%M";

/// The left pane's title for a root commit's file (D076).
const EMPTY: &str = "empty";

/// What the commit list shows when no commit matches its filter (S088; D076).
pub const NO_MATCHING_COMMITS: &str = "no matching commits";

/// What the commit list shows while no loaded commit matches the filter but more remain to load
/// (S088, Q304).
pub const LOADING_COMMITS: &str = "loading\u{2026}";

/// The row that ends the commit list of a walk cut short by a failed page, and that a filter
/// with no match shows instead of [`NO_MATCHING_COMMITS`] (S091; D076, Q309).
pub const COMMITS_NOT_LOADED: &str = "commits not loaded: refresh to retry";

/// The rows of the navigator on a screen of `screen_rows` rows: `percent` of them, rounded down,
/// and at least [`MIN_ROWS`] (D076).
pub fn navigator_rows(screen_rows: u16, percent: u8) -> u16 {
    let share = u32::from(screen_rows) * u32::from(percent) / 100;
    u16::try_from(share).unwrap_or(u16::MAX).max(MIN_ROWS)
}

/// Whether the navigator starts hidden on a screen of `screen_rows` rows: under 20 (D076).
pub fn starts_hidden(screen_rows: u16) -> bool {
    screen_rows < SHOWN_FROM_ROWS
}

/// The widths of the commit list and of the message panel when `total` columns are right of the
/// sidebar (or the whole width, the sidebar being hidden): the list first; together they take
/// `total` and differ by at most one column (D076).
pub fn split_width(total: u16) -> (u16, u16) {
    let list = total / 2;
    (list, total - list)
}

/// `text` as the terminal may be sent it (D057, D063 S008): C0 control characters but the tab in
/// caret notation (`^@` to `^_`), DEL as `^?`, C1 control characters as their code in angle
/// brackets (`<9b>`); a tab and a line end are left as they are.
pub fn visible_text(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        match notation(c) {
            Some(atom) => shown.push_str(&atom),
            None => shown.push(c),
        }
    }
    shown
}

/// The notation of the control character `c`, `None` for any other character, a tab or a line
/// end (D063 S008).
fn notation(c: char) -> Option<String> {
    let code = u32::from(c);
    match c {
        '\t' | '\n' => None,
        '\u{7f}' => Some("^?".to_string()),
        _ if code < 0x20 => char::from_u32(code + 0x40).map(|caret| format!("^{caret}")),
        _ if (0x80..0xa0).contains(&code) => Some(format!("<{code:02x}>")),
        _ => None,
    }
}

/// The row of the commit list for `subject`: its control characters in caret notation, cut to
/// `width` columns with `…` at the end when it does not fit (D076).
pub fn subject_row(subject: &str, width: u16, tab_width: u8) -> String {
    let width = usize::from(width);
    let text: String = atoms(subject, tab_width).concat();
    if text_width(&text) <= width {
        return text;
    }
    let room = width.saturating_sub(text_width(ELLIPSIS));
    let mut cut = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = char_width(c);
        if used + w > room {
            break;
        }
        used += w;
        cut.push(c);
    }
    cut.push_str(ELLIPSIS);
    cut
}

/// The rows of the message panel for `message`, wrapped to `width` columns: control characters in
/// caret notation, each tab advancing to the next multiple of `tab_width` columns, measured from
/// the start of the line (D063 S008, D076).
pub fn message_rows(message: &str, width: u16, tab_width: u8) -> Vec<String> {
    message
        .split('\n')
        .flat_map(|line| wrap(&atoms(line, tab_width), usize::from(width)))
        .collect()
}

/// The pieces of one line of commit text as drawn: a character, a notation (never split) or the
/// spaces a tab takes, its stops measured from the start of the line.
fn atoms(line: &str, tab_width: u8) -> Vec<String> {
    let tab = usize::from(tab_width.max(1));
    let mut column = 0;
    let mut atoms = Vec::new();
    for c in line.chars() {
        let atom = match c {
            '\t' => " ".repeat(tab - column % tab),
            // A line end inside a single-line text is a control character like any other.
            '\n' => "^J".to_string(),
            _ => notation(c).unwrap_or_else(|| c.to_string()),
        };
        column += text_width(&atom);
        atoms.push(atom);
    }
    atoms
}

/// The rows of one line's `atoms` within `width` columns: as many atoms as fit on each row, an
/// atom that does not fit starting the next one; the spaces a break falls on are dropped so that
/// no row starts with them. An empty line is one empty row.
fn wrap(atoms: &[String], width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for atom in atoms {
        let w = text_width(atom);
        if used + w > width && !row.is_empty() {
            rows.push(std::mem::take(&mut row));
            used = 0;
        }
        if row.is_empty() && !rows.is_empty() && atom.trim().is_empty() {
            continue;
        }
        row.push_str(atom);
        used += w;
    }
    if !row.is_empty() || rows.is_empty() {
        rows.push(row);
    }
    rows
}

/// One item of the details subpanel: its line and the characters its key takes at its start,
/// drawn bold; none for the line of branch and tag names, which has no key (D076, Q345).
#[derive(Debug, Clone, PartialEq, Eq)]
struct DetailItem {
    line: String,
    key_chars: usize,
}

impl DetailItem {
    /// The item `<key> <value>`.
    fn keyed(key: &str, value: &str) -> DetailItem {
        DetailItem {
            line: format!("{key} {value}"),
            key_chars: key.chars().count(),
        }
    }
}

/// The items of the details subpanel of `commit`, dates shown in `zone` (D067, D076).
fn details_items(commit: &Commit, zone: &TimeZone) -> Vec<DetailItem> {
    let date = |time| formatted_date(time, zone);
    let mut items = vec![DetailItem::keyed("commit", &visible_text(&commit.id))];
    items.push(DetailItem::keyed(
        "author",
        &format!(
            "{} {}",
            visible_text(&commit.author_name),
            date(commit.author_date)
        ),
    ));
    let same_committer = commit.committer_name == commit.author_name
        && commit.committer_email == commit.author_email
        && commit.committer_date == commit.author_date;
    if !same_committer {
        items.push(DetailItem::keyed(
            "committer",
            &format!(
                "{} {}",
                visible_text(&commit.committer_name),
                date(commit.committer_date)
            ),
        ));
    }
    let short = commit.short_id.len();
    let parents: Vec<String> = commit
        .parents
        .iter()
        .map(|parent| visible_text(short_id(parent, short)))
        .collect();
    match parents.as_slice() {
        [] => {}
        [one] => items.push(DetailItem::keyed("parent", one)),
        many => items.push(DetailItem::keyed("parents", &many.join(" "))),
    }
    if !commit.names.is_empty() {
        let names: Vec<String> = commit.names.iter().map(|n| visible_text(n)).collect();
        items.push(DetailItem {
            line: names.join(", "),
            key_chars: 0,
        });
    }
    items
}

/// The rows of `item` wrapped to `width` columns, each with the columns of the key it holds at
/// its start: the key is bold on the rows it is drawn on, the rows after it plain (D076, Q297).
fn detail_rows(item: &DetailItem, width: u16, tab_width: u8) -> Vec<DetailRow> {
    let mut key_left = item.key_chars;
    message_rows(&item.line, width, tab_width)
        .into_iter()
        .map(|text| {
            let key_chars = key_left.min(text.chars().count());
            key_left -= key_chars;
            let key: String = text.chars().take(key_chars).collect();
            let key_width = u16::try_from(text_width(&key)).unwrap_or(u16::MAX);
            DetailRow { text, key_width }
        })
        .collect()
}

/// The first `len` characters of the full id `id`: a parent's short id as long as its commit's
/// own (D076).
pub fn short_id(id: &str, len: usize) -> &str {
    id.char_indices().nth(len).map_or(id, |(end, _)| &id[..end])
}

/// `time` in `zone`, `2026-12-03 14:02` (D067); a time jiff cannot represent is shown as it is
/// in UTC seconds.
fn formatted_date(time: SystemTime, zone: &TimeZone) -> String {
    match Timestamp::try_from(time) {
        Ok(time) => zone.to_datetime(time).strftime(DATE_FORMAT).to_string(),
        Err(_) => "?".to_string(),
    }
}

/// The titles of the left and the right pane of a commit's file: `<short parent>:<left path>`
/// and `<short commit>:<right path>`, the left path being the old path of a rename or copy
/// (D020); `empty` on the left when the commit has no parent (D076).
pub fn pane_titles(
    parent: Option<&str>,
    commit: &str,
    left_path: &str,
    right_path: &str,
) -> (String, String) {
    let left = match parent {
        Some(parent) => format!("{parent}:{left_path}"),
        None => EMPTY.to_string(),
    };
    (left, format!("{commit}:{right_path}"))
}

/// The commit list's filter, its text folded to lower case once so that it matches many commits
/// without folding it again (S088; D059, D076).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFilter {
    /// The filter's text, each character folded to lower case.
    needle: Vec<char>,
}

impl CommitFilter {
    /// The filter of `text`.
    pub fn new(text: &str) -> CommitFilter {
        CommitFilter {
            needle: text.chars().flat_map(char::to_lowercase).collect(),
        }
    }

    /// Whether the filter shows `commit`: its subject, its author's name or its full hash
    /// contains the text, case ignored; the message body and the author's email are not searched
    /// (S088; D059, D076).
    pub fn matches(&self, commit: &Commit) -> bool {
        [&commit.subject, &commit.author_name, &commit.id]
            .iter()
            .any(|field| contains_folded(field, &self.needle))
    }
}

/// Whether `hay`, folded to lower case, contains `needle`, already folded; without allocating, as
/// the list is filtered on every frame.
fn contains_folded(hay: &str, needle: &[char]) -> bool {
    needle.is_empty()
        || hay.char_indices().any(|(start, _)| {
            let mut folded = hay[start..].chars().flat_map(char::to_lowercase);
            needle.iter().all(|&c| folded.next() == Some(c))
        })
}

/// The commit list's border title: none, or `/<filter>` while a filter is active, as the
/// sidebar's title shows its own (S088; D059, D063).
fn list_title(filter: &str) -> String {
    if filter.is_empty() {
        String::new()
    } else {
        format!("/{filter}")
    }
}

/// The commits the commit list shows and the filter that chose them (S088; D059, D076).
#[derive(Debug, Clone, Copy)]
pub struct ListRows<'a> {
    /// The indices among the walk's commits of those the list shows, in the walk's order.
    pub rows: &'a [usize],
    /// The filter's text; empty without a filter.
    pub filter: &'a str,
    /// More commits remain to load.
    pub more: bool,
    /// The walk was cut short by a failed page: the list ends with [`COMMITS_NOT_LOADED`].
    pub cut: bool,
}

/// The commit navigator: the commit list on the left, the message panel with the details
/// subpanel at its bottom on the right (D076).
pub struct Navigator<'a> {
    /// The commits loaded, in the walk's order.
    pub commits: &'a [Commit],
    /// The index of the selected commit.
    pub selected: usize,
    /// The zone the details' dates are shown in (D067).
    pub zone: &'a TimeZone,
    /// The columns a tab advances to (D057).
    pub tab_width: u8,
    /// The colours, for the borders.
    pub styles: &'a Styles,
}

/// How the navigator is drawn beyond its commits: where its list and its message are scrolled to,
/// whether the details are shown and which panel has the focus (S086; D076).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigatorView {
    /// The first of the list's rows shown: an index among the commits the list shows.
    pub list_top: usize,
    /// The first row of the message shown.
    pub message_scroll: usize,
    /// The details subpanel is shown.
    pub details: bool,
    /// The commit list has the focus.
    pub list_focused: bool,
    /// The message panel has the focus.
    pub message_focused: bool,
}

/// The areas of the commit list and of the message panel in a navigator drawn in `area`, borders
/// included (D076).
pub fn panels(area: Rect) -> (Rect, Rect) {
    let (list_width, message_width) = split_width(area.width);
    let list = Rect {
        width: list_width,
        ..area
    };
    let message = Rect {
        x: area.x + list_width,
        width: message_width,
        ..area
    };
    (list, message)
}

/// One row of the details subpanel: its text and the columns at its start that are a key,
/// drawn bold (D076, Q345).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailRow {
    /// The row's text.
    pub text: String,
    /// The columns at the start of `text` that belong to an item's key.
    pub key_width: u16,
}

/// One row of the message panel's inside as it is drawn: its text, its style and the columns
/// at its start drawn bold, a key's (D076, Q344, Q345).
struct PanelRow<'a> {
    text: &'a str,
    style: Style,
    key_width: u16,
}

impl<'a> PanelRow<'a> {
    /// A row of `text` in the plain style, with no key.
    fn plain(text: &'a str) -> PanelRow<'a> {
        PanelRow {
            text,
            style: Style::new(),
            key_width: 0,
        }
    }
}

/// The rows of the message panel's inside, `width` columns wide and `height` rows high, for
/// `commit`: its message's rows and, when `details`, a rule and the details' rows below them
/// (D076).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePanel {
    /// The message, wrapped.
    pub message: Vec<String>,
    /// The details, wrapped; empty while they are hidden.
    pub details: Vec<DetailRow>,
    /// A rule separates the message from the details: they are shown and leave it a row (Q344).
    pub rule: bool,
    /// How many rows the message has on screen: the rows the details and the rule leave.
    pub message_rows: usize,
}

impl MessagePanel {
    /// The panel of `commit` inside `width` by `height` cells, dates shown in `zone`; the details,
    /// when shown, win the rows when both do not fit, then the rule right above them (Q344).
    pub fn of(
        commit: &Commit,
        zone: &TimeZone,
        (width, height): (u16, u16),
        tab_width: u8,
        details: bool,
    ) -> MessagePanel {
        let height = usize::from(height);
        let details: Vec<DetailRow> = if details {
            details_items(commit, zone)
                .iter()
                .flat_map(|item| detail_rows(item, width, tab_width))
                .collect()
        } else {
            Vec::new()
        };
        let message = message_rows(commit.message.trim_end_matches('\n'), width, tab_width);
        let rule = !details.is_empty() && height > details.len();
        let message_rows = height - details.len().min(height) - usize::from(rule);
        MessagePanel {
            message,
            details,
            rule,
            message_rows,
        }
    }

    /// The furthest the message scrolls: its last row on the last of its rows on screen.
    pub fn max_scroll(&self) -> usize {
        self.message.len().saturating_sub(self.message_rows)
    }
}

/// The first commit a list `height` rows high shows, starting from `top`, so that `selected`
/// stays in view when `follow`: the list moves only as far as it must. The list never scrolls
/// past its last commit (D063, D076).
pub fn list_top(top: usize, selected: usize, len: usize, height: usize, follow: bool) -> usize {
    let mut top = top;
    if follow {
        if selected < top {
            top = selected;
        } else if height > 0 && selected >= top + height {
            top = selected + 1 - height;
        }
    }
    top.min(len.saturating_sub(height))
}

impl Widget for Navigator<'_> {
    /// Draws the navigator with the selection on the list's last row at most, the message from its
    /// top with the details, no focus, the list showing every commit.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (list, _) = panels(area.intersection(buf.area));
        let height = usize::from(Block::bordered().inner(list).height);
        let view = NavigatorView {
            list_top: list_top(0, self.selected, self.commits.len(), height, true),
            message_scroll: 0,
            details: true,
            list_focused: false,
            message_focused: false,
        };
        let rows: Vec<usize> = (0..self.commits.len()).collect();
        let list = ListRows {
            rows: &rows,
            filter: "",
            more: false,
            cut: false,
        };
        self.render_as(view, list, area, buf);
    }
}

impl Navigator<'_> {
    /// Draws the navigator in `area` as `view` gives it, the list showing the commits of `list`
    /// and titled by its filter (S086, S088).
    pub fn render_as(&self, view: NavigatorView, list: ListRows, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        Clear.render(area, buf);
        let (list_area, message) = panels(area);
        self.render_list(&view, list, list_area, buf);
        self.render_message(&view, message, buf);
    }

    /// The commit list: one subject per row from `view.list_top`, the selected row marked as the
    /// sidebar marks its selected row (D063, D076); when the filter shows none, `loading…` while
    /// more commits remain to load and `no matching commits` once the walk is read (S088). A walk
    /// cut short ends the list with [`COMMITS_NOT_LOADED`], drawn as `loading…` is, which a filter
    /// with no match shows alone (S091).
    fn render_list(&self, view: &NavigatorView, list: ListRows, area: Rect, buf: &mut Buffer) {
        let title = list_title(list.filter);
        let block = super::bordered(&title, view.list_focused, self.styles);
        let inner = block.inner(area);
        block.render(area, buf);
        if list.rows.is_empty() && !list.filter.is_empty() && !inner.is_empty() {
            let text = if list.cut {
                COMMITS_NOT_LOADED
            } else if list.more {
                LOADING_COMMITS
            } else {
                NO_MATCHING_COMMITS
            };
            buf.set_stringn(
                inner.x,
                inner.y,
                text,
                usize::from(inner.width),
                Style::new(),
            );
            return;
        }
        let shown = list
            .rows
            .iter()
            .skip(view.list_top)
            .filter_map(|&index| Some((index, self.commits.get(index)?)));
        for (y, (index, commit)) in (inner.y..inner.bottom()).zip(shown) {
            let row = Rect::new(inner.x, y, inner.width, 1);
            let text = subject_row(&commit.subject, inner.width, self.tab_width);
            buf.set_stringn(row.x, y, text, usize::from(row.width), Style::new());
            if index == self.selected {
                buf.set_style(row, selected_row_style(view.list_focused));
            }
        }
        if !list.cut {
            return;
        }
        // The row follows the last commit, when the list is scrolled to show it.
        let cut_row = list
            .rows
            .len()
            .checked_sub(view.list_top)
            .and_then(|offset| u16::try_from(offset).ok())
            .map(|offset| inner.y.saturating_add(offset));
        if let Some(y) = cut_row
            && y < inner.bottom()
        {
            buf.set_stringn(
                inner.x,
                y,
                COMMITS_NOT_LOADED,
                usize::from(inner.width),
                Style::new(),
            );
        }
    }

    /// The message panel: the selected commit's message from `view.message_scroll`, its details,
    /// when shown, at the bottom below a rule in the border's style, their keys bold (Q344, Q345).
    fn render_message(&self, view: &NavigatorView, area: Rect, buf: &mut Buffer) {
        let border = super::border_style(view.message_focused, self.styles);
        let block = super::bordered("", view.message_focused, self.styles);
        let inner = block.inner(area);
        block.render(area, buf);
        let Some(commit) = self.commits.get(self.selected) else {
            return;
        };
        let panel = MessagePanel::of(
            commit,
            self.zone,
            (inner.width, inner.height),
            self.tab_width,
            view.details,
        );
        let scroll = view.message_scroll.min(panel.max_scroll());
        // The message's rows, padded so that the rule and the details stay at the bottom.
        let message = panel
            .message
            .iter()
            .skip(scroll)
            .map(String::as_str)
            .chain(std::iter::repeat(""))
            .take(panel.message_rows)
            .map(PanelRow::plain);
        let rule = "\u{2500}".repeat(usize::from(inner.width));
        let rule = panel.rule.then_some(PanelRow {
            text: rule.as_str(),
            style: border,
            key_width: 0,
        });
        let details = panel.details.iter().map(|row| PanelRow {
            key_width: row.key_width,
            ..PanelRow::plain(&row.text)
        });
        let rows = message.chain(rule).chain(details);
        for (y, row) in (inner.y..inner.bottom()).zip(rows) {
            buf.set_stringn(inner.x, y, row.text, usize::from(inner.width), row.style);
            if row.key_width > 0 {
                let key_area = Rect::new(inner.x, y, row.key_width.min(inner.width), 1);
                buf.set_style(key_area, Style::new().add_modifier(Modifier::BOLD));
            }
        }
    }
}
