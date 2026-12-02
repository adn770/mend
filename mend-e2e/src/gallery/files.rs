//! The gallery's files: where they go, their names, the pictures, the metadata and the index.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Picture;

/// The name a snapshot is stored under: `<test>__<step>`.
#[doc(hidden)]
pub fn snapshot_name(test: &str, step: &str) -> String {
    format!("{test}__{step}")
}

/// The test function out of the type name of a function item declared inside it
/// (`suite::my_test::__here` gives `my_test`); closures around the item are skipped.
#[doc(hidden)]
pub fn test_name(type_name: &str) -> String {
    type_name
        .rsplit("::")
        .skip(1)
        .find(|part| *part != "{{closure}}")
        .unwrap_or(type_name)
        .to_string()
}

/// The file stem of snapshot `name` of the test file's module `suite`, as insta names a `.snap`
/// file: the module path with `__` for `::`, then the name, without path separators. The
/// gallery's files take the same stem, so that two suites never share a picture.
pub(super) fn stem(suite: &str, name: &str) -> String {
    format!(
        "{}__{}",
        suite.replace("::", "__"),
        name.replace(['/', '\\'], "__")
    )
}

/// The snapshot text inside the contents of an `insta` `.snap` file, without its front matter.
#[doc(hidden)]
pub fn stored_body(contents: &str) -> Option<String> {
    let rest = contents.strip_prefix("---\n")?;
    let (_, body) = rest.split_once("\n---\n")?;
    Some(body.strip_suffix('\n').unwrap_or(body).to_string())
}

/// The text of the stored snapshot `name` that insta keeps for the test file `file` (as `file!`
/// gives it, from the workspace root) of module `module`, the crate's manifest folder being
/// `manifest_dir`; `None` when there is none.
///
/// This follows insta's default layout, `snapshots/<module>__<name>.snap` beside the test file,
/// which is the only one the suites use (no `insta::with_settings!` moves it): insta offers no
/// public function that reads a stored snapshot by name, and the gallery must read it before the
/// assertion, which fails on a differing screen.
#[doc(hidden)]
pub fn stored_snapshot(manifest_dir: &str, file: &str, module: &str, name: &str) -> Option<String> {
    let source = Path::new(manifest_dir)
        .ancestors()
        .map(|root| root.join(file))
        .find(|path| path.is_file())?;
    let snap = source
        .parent()?
        .join("snapshots")
        .join(format!("{}.snap", stem(module, name)));
    stored_body(&std::fs::read_to_string(snap).ok()?)
}

/// `target/e2e-gallery`, where `snapshot!` gathers the pictures: beside cargo's
/// `CARGO_TARGET_TMPDIR` (`<target>/tmp`, whatever `--target` is given) when the test crate was
/// built with it, otherwise in the nearest folder above the test executable holding cargo's
/// `CACHEDIR.TAG`, the target folder; an error when there is none.
pub fn default_folder(target_tmpdir: Option<&str>) -> Result<PathBuf, String> {
    let target = match target_tmpdir {
        Some(tmpdir) => Path::new(tmpdir)
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("{tmpdir} has no parent folder"))?,
        None => {
            let exe = std::env::current_exe()
                .map_err(|e| format!("cannot find the test executable: {e}"))?;
            exe.ancestors()
                .find(|dir| dir.join("CACHEDIR.TAG").is_file())
                .map(Path::to_path_buf)
                .ok_or_else(|| format!("no cargo target folder above {}", exe.display()))?
        }
    };
    Ok(target.join("e2e-gallery"))
}

/// What a metadata file says of its picture.
#[derive(Default)]
pub(super) struct Meta {
    pub suite: String,
    pub test: String,
    pub step: String,
    /// `COLUMNSxROWS`.
    pub size: String,
    pub profile: String,
}

impl Meta {
    /// The file's text: one `key = value` line per field.
    pub fn text(&self) -> String {
        format!(
            "suite = {}\ntest = {}\nstep = {}\nsize = {}\nprofile = {}\n",
            one_line(&self.suite),
            one_line(&self.test),
            one_line(&self.step),
            one_line(&self.size),
            one_line(&self.profile)
        )
    }

    /// Reads a file's text; a missing field is empty.
    pub fn parse(text: &str) -> Meta {
        let mut meta = Meta::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once(" = ")) {
            let field = match key {
                "suite" => &mut meta.suite,
                "test" => &mut meta.test,
                "step" => &mut meta.step,
                "size" => &mut meta.size,
                "profile" => &mut meta.profile,
                _ => continue,
            };
            *field = value.to_string();
        }
        meta
    }
}

/// A metadata value on one line.
fn one_line(value: &str) -> String {
    value.replace(['\n', '\r'], " ")
}

pub(super) fn remove_if_there(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Writes `bytes` to `path` through a temporary file beside it, so that other test processes
/// sharing the folder never read half a file.
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = path.with_file_name(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::write(&temporary, bytes).map_err(failed)?;
    std::fs::rename(&temporary, path).map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        failed(e)
    })
}

pub(super) fn write_png(path: &Path, picture: &Picture) -> Result<(), String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&picture.rgba()))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    write_atomically(path, &bytes)
}

/// The index of every metadata file in `folder`, by file name.
pub(super) fn index(folder: &Path) -> Result<String, String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut metas: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "meta"))
        .collect();
    metas.sort();
    let mut html = String::from(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>mend e2e gallery</title>\n\
         <style>\nbody { font-family: sans-serif; background: #111; color: #ddd; }\n\
         .pictures { display: flex; gap: 1em; align-items: flex-start; }\n\
         figure { margin: 0; }\nimg { image-rendering: pixelated; }\n</style>\n</head>\n<body>\n\
         <h1>mend e2e gallery</h1>\n",
    );
    for path in metas {
        // Another process may be replacing it; a file that cannot be read is left out.
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let meta = Meta::parse(&text);
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let _ = write!(
            html,
            "<section>\n<h2>{} · {}</h2>\n<p>{} · size {} · profile {}</p>\n\
             <div class=\"pictures\">\n",
            escape(&meta.test),
            escape(&meta.step),
            escape(&meta.suite),
            escape(&meta.size),
            escape(&meta.profile)
        );
        let old = format!("{stem}.old.png");
        if folder.join(&old).is_file() {
            let _ = writeln!(
                html,
                "<figure><img src=\"{}\" alt=\"stored\"><figcaption>stored</figcaption></figure>",
                escape(&old)
            );
        }
        let _ = write!(
            html,
            "<figure><img src=\"{}\" alt=\"new\"><figcaption>new</figcaption></figure>\n</div>\n</section>\n",
            escape(&format!("{stem}.png"))
        );
    }
    html.push_str("</body>\n</html>\n");
    Ok(html)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
