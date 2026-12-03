//! Switching between a review and the history with `toggle-history`: the view left is parked
//! whole, its files, place and unsaved edits kept, and the other view is read when first opened,
//! then kept likewise (S087; D017, D044, D076).

use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::PathBuf;

use mend_core::git::{CommitWalk, GitRunner};
use mend_core::keymap::{Focus, Interrupt};
use mend_core::review::{RecoveredFile, RecoveryStore, ReviewModel};

use super::file::FileView;
use super::history::History;
use super::rereads::Rereads;
use super::save::{Disk, DiskPrompts};
use super::{App, FileKey, HistoryRun, RecoveryCopies, SideNames};
use crate::app::loader::{Loader, Placeholder};
use crate::ui::screen::SidebarState;
use crate::ui::status::Message;

/// The message of `toggle-history` in a `--no-index` session (D076).
const NO_HISTORY: &str = "no history outside git";

/// A review read for `toggle-history`: the default one of a `--log` session (D076).
pub struct ReviewView {
    /// The files under review.
    pub model: ReviewModel,
    /// Where their contents come from.
    pub loader: Box<dyn Loader>,
    /// The panes' side names.
    pub sides: SideNames,
    /// The working tree, where files are checked and saved (S051).
    pub root: PathBuf,
    /// The repository's recovery store, the copies a previous run left in it and the copies the
    /// session's hook writes, unless the state folder is unknown (D044).
    pub recovery: Option<(RecoveryStore, Vec<RecoveredFile>, RecoveryCopies)>,
}

/// The history read for `toggle-history`: the walk from `HEAD` of a review's session (D076).
pub struct HistoryView {
    /// The first page of the walk.
    pub run: HistoryRun,
    /// The first commit's files.
    pub model: ReviewModel,
    /// Where their sides come from.
    pub loader: Box<dyn Loader>,
    /// The walk the first page came from, which reads on.
    pub walk: CommitWalk,
    /// The runner of the current directory, which reads the walk.
    pub runner: GitRunner,
    /// The runner of the repository's root, which reads a commit's files.
    pub root: GitRunner,
    /// The paths that limit the walk.
    pub paths: Vec<PathBuf>,
}

/// The other view a session opens with `toggle-history`.
pub enum OpenedView {
    /// A review of the working tree.
    Review(ReviewView),
    /// The history.
    History(HistoryView),
}

/// Reads the other view when `toggle-history` first opens it; an error is shown on the status
/// line and the next `toggle-history` tries again (D076).
pub type ViewOpener = Box<dyn FnMut() -> Result<OpenedView, String>>;

/// The view not shown.
#[derive(Default)]
pub(super) enum Other {
    /// None: a session that cannot switch, such as one outside git.
    #[default]
    None,
    /// Not read yet; read when first opened (S087 AC5).
    Unopened(ViewOpener),
    /// Read, and left as it was.
    Parked(Box<Parked>),
}

/// The state of a view while the other one is shown: the fields of [`App`] that belong to one
/// view, which [`App::swap_view`] exchanges and which must stay listed alike in both places.
pub(super) struct Parked {
    model: ReviewModel,
    loader: Box<dyn Loader>,
    sidebar: SidebarState,
    focus: Focus,
    open: Option<FileKey>,
    files: HashMap<FileKey, FileView>,
    requested: HashSet<PathBuf>,
    rereads: Rereads,
    placeholders: HashMap<FileKey, Placeholder>,
    sides: SideNames,
    staged: bool,
    root: Option<PathBuf>,
    disks: HashMap<FileKey, Result<Disk, String>>,
    disk_prompts: DiskPrompts,
    sidebar_scroll: Option<usize>,
    history: Option<History>,
}

impl Parked {
    /// A view at its start over `model` and `loader`, on a terminal `width` columns wide: nothing
    /// open yet and the right pane focused (D061).
    fn start(model: ReviewModel, loader: Box<dyn Loader>, sides: SideNames, width: u16) -> Self {
        Parked {
            model,
            loader,
            sidebar: SidebarState::new(width, true),
            focus: Focus::RightPane,
            open: None,
            files: HashMap::new(),
            requested: HashSet::new(),
            rereads: Rereads::default(),
            placeholders: HashMap::new(),
            sides,
            staged: false,
            root: None,
            disks: HashMap::new(),
            disk_prompts: DiskPrompts::default(),
            sidebar_scroll: None,
            history: None,
        }
    }

    /// How many of its files have unsaved edits.
    fn unsaved(&self) -> usize {
        self.files.values().filter(|view| view.unsaved).count()
    }
}

impl App {
    /// Gives the session the other view, which `toggle-history` reads with `opener` when it is
    /// first opened (S087 AC5; D076).
    pub fn set_other_view(&mut self, opener: ViewOpener) {
        self.other = Other::Unopened(opener);
    }

    /// `toggle-history`: shows the other view, reading it the first time, and parks this one as it
    /// is; outside git it says there is no history (D048, D076). The first read runs here, as the
    /// start-up read does, so a very large repository holds the screen while git lists it.
    pub(super) fn toggle_history(&mut self) {
        if self.no_index.is_some() {
            self.status.show(Message::Info(NO_HISTORY.to_string()));
            return;
        }
        match mem::take(&mut self.other) {
            Other::None => {}
            Other::Parked(mut parked) => {
                self.leave_view();
                self.swap_view(&mut parked);
                self.other = Other::Parked(parked);
                self.sidebar.resize(self.size.0);
                self.keep_focus_visible();
            }
            Other::Unopened(mut opener) => match opener() {
                Ok(view) => {
                    self.leave_view();
                    self.enter_view(view);
                }
                Err(error) => {
                    self.status.show(Message::Error(error));
                    self.other = Other::Unopened(opener);
                }
            },
        }
    }

    /// Ends what belongs to the view shown: the find bar searched its file and a drag selects
    /// from a press on its text (D037, D055).
    fn leave_view(&mut self) {
        self.close_find();
        self.drag = None;
        self.matcher.interrupt(Interrupt::FileSwitch);
    }

    /// Shows the view `view` read for the first time, the one shown until now parked.
    fn enter_view(&mut self, view: OpenedView) {
        match view {
            OpenedView::Review(review) => {
                self.show_new_view(review.model, review.loader, review.sides);
                self.set_root(review.root);
                self.open_first();
                if let Some((store, recovered, copies)) = review.recovery {
                    self.set_recovery(store, recovered, copies);
                }
            }
            OpenedView::History(history) => {
                // A commit's panes are titled by the commits' short ids (D076).
                let sides = SideNames {
                    left: String::new(),
                    right: String::new(),
                };
                self.show_new_view(history.model, history.loader, sides);
                self.set_history(history.run);
                self.open_first();
                self.set_walk(
                    history.walk,
                    history.runner,
                    history.root,
                    None,
                    history.paths,
                );
            }
        }
    }

    /// Shows a view at its start over `model` and `loader`, parking the one shown until now.
    fn show_new_view(&mut self, model: ReviewModel, loader: Box<dyn Loader>, sides: SideNames) {
        let mut parked = Box::new(Parked::start(model, loader, sides, self.size.0));
        self.swap_view(&mut parked);
        self.other = Other::Parked(parked);
    }

    /// Opens the shown view's first file, as a session opens it at start.
    fn open_first(&mut self) {
        self.model.select_first();
        self.open_selected();
    }

    /// Exchanges the view shown with `parked`. Every field of [`App`] that belongs to one view
    /// is listed here, in [`Parked`] and in [`Parked::start`]: a field missing from the three is
    /// shared by both views, so a field added to `App` for a view's own state is added to them.
    fn swap_view(&mut self, parked: &mut Parked) {
        mem::swap(&mut self.model, &mut parked.model);
        mem::swap(&mut self.loader, &mut parked.loader);
        mem::swap(&mut self.sidebar, &mut parked.sidebar);
        mem::swap(&mut self.focus, &mut parked.focus);
        mem::swap(&mut self.open, &mut parked.open);
        mem::swap(&mut self.files, &mut parked.files);
        mem::swap(&mut self.requested, &mut parked.requested);
        mem::swap(&mut self.rereads, &mut parked.rereads);
        mem::swap(&mut self.placeholders, &mut parked.placeholders);
        mem::swap(&mut self.sides, &mut parked.sides);
        mem::swap(&mut self.staged, &mut parked.staged);
        mem::swap(&mut self.root, &mut parked.root);
        mem::swap(&mut self.disks, &mut parked.disks);
        mem::swap(&mut self.disk_prompts, &mut parked.disk_prompts);
        mem::swap(&mut self.sidebar_scroll, &mut parked.sidebar_scroll);
        mem::swap(&mut self.history, &mut parked.history);
    }

    /// How many files have unsaved edits in the view not shown, which a quit asks about as about
    /// the shown view's (S087 AC3; D017).
    pub(super) fn parked_unsaved(&self) -> usize {
        match &self.other {
            Other::Parked(parked) => parked.unsaved(),
            Other::None | Other::Unopened(_) => 0,
        }
    }

    /// Before the quit prompt's save all from the history: the review, which holds the unsaved
    /// edits, is shown, so that they are saved and any prompt about them is asked there (D017).
    pub(super) fn show_unsaved_view(&mut self) {
        if self.history.is_some() && self.parked_unsaved() > 0 {
            self.toggle_history();
        }
    }
}
