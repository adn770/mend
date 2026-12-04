//! The PNG gallery (S073, D072): each screen snapshot drawn as a picture in the owner's terminal
//! font, with a metadata file beside it and an `index.html` listing them all.
//!
//! Suites take snapshots through [`snapshot!`](crate::snapshot): it asserts the styled snapshot
//! with insta and, with `MEND_E2E_GALLERY=1`, also draws it into [`default_folder`]. When the
//! stored snapshot differs from the new screen, the stored one is drawn too, and the cells that
//! changed are outlined in both pictures.

mod draw;
mod files;
mod host;

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ab_glyph::FontArc;

use crate::screen::Screen;
use crate::snapshot::Snapshot;

pub(crate) use draw::draw_screen;
pub use draw::{Picture, changed_cells, draw};
pub use files::{default_folder, snapshot_name, stored_body, stored_snapshot, test_name};
pub use host::{Host, VarFn, find_fonts, process_host};

/// The width in pixels of one cell of a picture.
pub const CELL_WIDTH: u32 = 10;
/// The height in pixels of one cell of a picture.
pub const CELL_HEIGHT: u32 = 24;

/// The file of the Regular font, as `scripts/gallery_fonts.py` keeps it.
pub const REGULAR_FONT: &str = "IosevkaTermNerdFontMono-Regular.ttf";
/// The file of the Bold font, as `scripts/gallery_fonts.py` keeps it.
pub const BOLD_FONT: &str = "IosevkaTermNerdFontMono-Bold.ttf";

/// The Regular and Bold fonts the pictures are drawn with.
#[derive(Clone)]
pub struct Fonts {
    regular: FontArc,
    bold: FontArc,
}

impl Fonts {
    /// Loads [`REGULAR_FONT`] and [`BOLD_FONT`] from `folder`; an error saying why when either
    /// is missing or is not a font.
    pub fn load(folder: &Path) -> Result<Fonts, String> {
        let one = |name: &str| {
            let path = folder.join(name);
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            FontArc::try_from_vec(bytes).map_err(|e| format!("{}: {e}", path.display()))
        };
        Ok(Fonts {
            regular: one(REGULAR_FONT)?,
            bold: one(BOLD_FONT)?,
        })
    }
}

/// Which snapshot a picture shows.
#[doc(hidden)]
pub struct Entry<'a> {
    /// The test file's module, as `module_path!` gives it.
    pub suite: &'a str,
    /// The test function.
    pub test: &'a str,
    /// The step.
    pub step: &'a str,
    /// The terminal profile.
    pub profile: &'a str,
}

/// The files `Gallery::add` wrote.
#[doc(hidden)]
pub struct Added {
    /// The new picture.
    pub picture: PathBuf,
    /// Its metadata file, in the same folder.
    pub metadata: PathBuf,
    /// The picture of the stored screen, when it differs from the new one.
    pub previous: Option<PathBuf>,
}

/// A gallery folder.
pub struct Gallery {
    folder: PathBuf,
    host: Host,
    /// The fonts, looked for at the first picture: `None` when they are unavailable.
    fonts: OnceCell<Option<Fonts>>,
}

impl Gallery {
    /// A gallery writing into `folder`, in `host`'s environment.
    pub fn open(folder: PathBuf, host: Host) -> Gallery {
        Gallery {
            folder,
            host,
            fonts: OnceCell::new(),
        }
    }

    /// A gallery whose fonts were already looked for, by the caller, which keeps them.
    fn with_fonts(folder: PathBuf, host: Host, fonts: Option<Fonts>) -> Gallery {
        Gallery {
            folder,
            host,
            fonts: OnceCell::from(fonts),
        }
    }

    /// Draws `screen` as `entry` and rebuilds the index. `stored` is the text of the stored
    /// snapshot, if any. Nothing happens, and `None` is given, without `MEND_E2E_GALLERY`, or
    /// when the fonts are unavailable (one line is said, once); a file that cannot be written
    /// is said too, and gives `None`.
    pub fn add(&self, entry: &Entry, screen: &Screen, stored: Option<&str>) -> Option<Added> {
        if !host::gallery_on(&*self.host.var) {
            return None;
        }
        let fonts = self
            .fonts
            .get_or_init(|| host::fonts_for(&self.host))
            .as_ref()?;
        match self.write(entry, screen, stored, fonts) {
            Ok(added) => Some(added),
            Err(why) => {
                (self.host.say)(&format!(
                    "mend-e2e: the gallery could not be written: {why}"
                ));
                None
            }
        }
    }

    fn write(
        &self,
        entry: &Entry,
        screen: &Screen,
        stored: Option<&str>,
        fonts: &Fonts,
    ) -> Result<Added, String> {
        let new = Snapshot::parse(&screen.styled()).map_err(|e| e.to_string())?;
        let old = stored
            .and_then(|text| Snapshot::parse(text).ok())
            .filter(|old| *old != new);
        let changed = old
            .as_ref()
            .map(|old| changed_cells(old, &new))
            .unwrap_or_default();
        std::fs::create_dir_all(&self.folder)
            .map_err(|e| format!("{}: {e}", self.folder.display()))?;
        let stem = files::stem(entry.suite, &snapshot_name(entry.test, entry.step));
        let picture = self.folder.join(format!("{stem}.png"));
        let metadata = self.folder.join(format!("{stem}.meta"));
        let previous_path = self.folder.join(format!("{stem}.old.png"));
        let previous = match &old {
            Some(old) => {
                files::write_png(&previous_path, &draw(old, fonts, entry.profile, &changed))?;
                Some(previous_path)
            }
            None => {
                files::remove_if_there(&previous_path)?;
                None
            }
        };
        files::write_png(&picture, &draw(&new, fonts, entry.profile, &changed))?;
        let (columns, rows) = new.size();
        let meta = files::Meta {
            suite: entry.suite.to_string(),
            test: entry.test.to_string(),
            step: entry.step.to_string(),
            size: format!("{columns}x{rows}"),
            profile: entry.profile.to_string(),
        };
        files::write_atomically(&metadata, meta.text().as_bytes())?;
        files::write_atomically(
            &self.folder.join("index.html"),
            files::index(&self.folder)?.as_bytes(),
        )?;
        Ok(Added {
            picture,
            metadata,
            previous,
        })
    }
}

/// What `snapshot!` does with a screen besides asserting it: with the gallery on, draws it into
/// [`default_folder`] (from `target_tmpdir`, cargo's `CARGO_TARGET_TMPDIR` of the test crate),
/// beside the stored snapshot `stored` when that differs. The fonts are looked for once per test
/// process.
#[doc(hidden)]
pub fn take(entry: &Entry, screen: &Screen, stored: Option<&str>, target_tmpdir: Option<&str>) {
    let host = host::process_host();
    if !host::gallery_on(&*host.var) {
        return;
    }
    static FONTS: OnceLock<Option<Fonts>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| host::fonts_for(&host)).clone();
    if fonts.is_none() {
        return;
    }
    match default_folder(target_tmpdir) {
        Ok(folder) => {
            Gallery::with_fonts(folder, host, fonts).add(entry, screen, stored);
        }
        Err(why) => (host.say)(&format!(
            "mend-e2e: the gallery could not be written: {why}"
        )),
    }
}

/// Takes a screen snapshot of `mend` named after the calling test and `step`: draws it into the
/// gallery (see [`take`]), then asserts its styled text with insta as `<test>__<step>`.
#[macro_export]
macro_rules! snapshot {
    ($mend:expr, $step:expr) => {{
        fn __here() {}
        let test = $crate::gallery::test_name(::std::any::type_name_of_val(&__here));
        let step: &str = $step;
        let mend = &$mend;
        let screen = mend.screen();
        let name = $crate::gallery::snapshot_name(&test, step);
        let stored = $crate::gallery::stored_snapshot(
            ::std::env!("CARGO_MANIFEST_DIR"),
            ::std::file!(),
            ::std::module_path!(),
            &name,
        );
        let entry = $crate::gallery::Entry {
            suite: ::std::module_path!(),
            test: &test,
            step,
            profile: &mend.profile(),
        };
        $crate::gallery::take(
            &entry,
            &screen,
            stored.as_deref(),
            ::std::option_env!("CARGO_TARGET_TMPDIR"),
        );
        $crate::insta::assert_snapshot!(name, screen.styled());
    }};
}
