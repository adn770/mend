//! Validating the TOML document into [`Config`] (D028, D029, D030, D031, D035, D037, D053, D057,
//! D063), with the line of every setting so errors can name it.

use std::borrow::Cow;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use super::{
    BAND_STYLES, CLIPBOARD_MODES, ColorSetting, Config, ConfigError, GutterWidth, IndentSetting,
    KEY_SYMBOLS, KeyOverride, KeySection, KeymapName, ThemeName, UnderlineColor,
};
use crate::keymap::KeySequence;

type Key<'i> = Spanned<Cow<'i, str>>;
type Value<'i> = Spanned<DeValue<'i>>;

const KEYMAPS: [(&str, KeymapName); 2] = [("meld", KeymapName::Meld), ("vim", KeymapName::Vim)];

const UNDERLINE_COLORS: [(&str, UnderlineColor); 3] = [
    ("auto", UnderlineColor::Auto),
    ("on", UnderlineColor::On),
    ("off", UnderlineColor::Off),
];

const COLORS: [(&str, ColorSetting); 5] = [
    ("auto", ColorSetting::Auto),
    ("truecolor", ColorSetting::Truecolor),
    ("256", ColorSetting::Colors256),
    ("16", ColorSetting::Colors16),
    ("none", ColorSetting::None),
];

const INDENTS: [(&str, IndentSetting); 3] = [
    ("auto", IndentSetting::Auto),
    ("spaces", IndentSetting::Spaces),
    ("tabs", IndentSetting::Tabs),
];

/// Applies the settings of `text`, the file at `path`, over `config`; key overrides end up in the
/// order they were written.
pub(super) fn apply(path: &Path, text: &str, config: &mut Config) -> Result<(), ConfigError> {
    let parser = Parser { path, text };
    let table = DeTable::parse(text).map_err(|e| {
        let line = e.span().map(|span| parser.line_of(span.start));
        parser.error(line, e.message().trim_end().to_string())
    })?;
    for (key, value) in entries_in_order(table.into_inner()) {
        parser.setting(config, key, value)?;
    }
    config.key_overrides.sort_by_key(|o| o.line);
    Ok(())
}

/// A table's entries in the order they were written, so the first problem in the file is the
/// one reported.
fn entries_in_order(table: DeTable<'_>) -> Vec<(Key<'_>, Value<'_>)> {
    let mut entries: Vec<_> = table.into_iter().collect();
    entries.sort_by_key(|(key, _)| key.span().start);
    entries
}

/// Converts a TOML value through serde; `None` when it has another type or is out of range.
fn convert<'i, T: Deserialize<'i>>(value: Value<'i>) -> Option<T> {
    T::deserialize(ValueDeserializer::from(value)).ok()
}

/// Picks the variant named by a string value; `None` for any other string or type.
fn choice<T: Copy>(value: Value<'_>, options: &[(&str, T)]) -> Option<T> {
    let text: String = convert(value)?;
    options
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, variant)| *variant)
}

/// An integer within `min..=max`.
fn integer_in(value: Value<'_>, min: u8, max: u8) -> Option<u8> {
    convert::<u8>(value).filter(|n| (min..=max).contains(n))
}

/// Validation context: the file's path and text, for errors and line numbers.
struct Parser<'a> {
    path: &'a Path,
    text: &'a str,
}

impl Parser<'_> {
    /// An error about the contents of the file, at `line` when it is known.
    fn error(&self, line: Option<usize>, message: String) -> ConfigError {
        ConfigError::invalid(self.path, line, message)
    }

    /// The 1-based line holding byte `offset` of the text.
    fn line_of(&self, offset: usize) -> usize {
        let before = self.text.get(..offset).unwrap_or(self.text);
        before.matches('\n').count() + 1
    }

    /// The 1-based line `key` was written on.
    fn key_line(&self, key: &Key<'_>) -> usize {
        self.line_of(key.span().start)
    }

    /// An error reported on the line of `key`.
    fn at(&self, key: &Key<'_>, message: String) -> ConfigError {
        self.error(Some(self.key_line(key)), message)
    }

    /// The error for setting `key` with a value outside `rule`.
    fn invalid(&self, key: &Key<'_>, rule: &str) -> ConfigError {
        self.at(key, format!("{} must be {rule}", key.get_ref()))
    }

    /// Applies one top-level setting to `config`.
    fn setting<'i>(
        &self,
        config: &mut Config,
        key: Key<'i>,
        value: Value<'i>,
    ) -> Result<(), ConfigError> {
        let key = &key;
        match key.get_ref().as_ref() {
            "keymap" => config.keymap = self.choice(key, value, &KEYMAPS)?,
            "theme_dark" => config.theme_dark = self.theme(key, value)?,
            "theme_light" => config.theme_light = self.theme(key, value)?,
            "theme" => config.theme = Some(self.theme(key, value)?),
            "underline_color" => {
                config.underline_color = self.choice(key, value, &UNDERLINE_COLORS)?;
            }
            "gutter_width" => config.gutter_width = self.gutter_width(key, value)?,
            "band_style" => config.band_style = self.choice(key, value, &BAND_STYLES)?,
            "clipboard" => config.clipboard = self.choice(key, value, &CLIPBOARD_MODES)?,
            "key_symbols" => config.key_symbols = self.choice(key, value, &KEY_SYMBOLS)?,
            "color" => config.color = self.choice(key, value, &COLORS)?,
            "indent" => config.indent = self.choice(key, value, &INDENTS)?,
            "indent_width" => config.indent_width = self.width(key, value)?,
            "tab_width" => config.tab_width = self.width(key, value)?,
            "navigator_height" => {
                config.navigator_height = integer_in(value, 20, 80)
                    .ok_or_else(|| self.invalid(key, "an integer from 20 to 80"))?;
            }
            "mouse" => {
                config.mouse = convert(value).ok_or_else(|| self.invalid(key, "true or false"))?;
            }
            "keys" => self.keys(config, key, value)?,
            name => return Err(self.at(key, format!("unknown setting '{name}'"))),
        }
        Ok(())
    }

    /// A string setting that must be one of `options`; the error lists them.
    fn choice<T: Copy>(
        &self,
        key: &Key<'_>,
        value: Value<'_>,
        options: &[(&str, T)],
    ) -> Result<T, ConfigError> {
        choice(value, options).ok_or_else(|| {
            let quoted: Vec<String> = options.iter().map(|(n, _)| format!("\"{n}\"")).collect();
            let rule = match quoted.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
                _ => quoted.join(""),
            };
            self.invalid(key, &rule)
        })
    }

    /// A theme name, kept as written with its line (D030, D063).
    fn theme(&self, key: &Key<'_>, value: Value<'_>) -> Result<ThemeName, ConfigError> {
        Ok(ThemeName {
            name: convert(value).ok_or_else(|| self.invalid(key, "a string"))?,
            line: Some(self.key_line(key)),
        })
    }

    /// `gutter_width`: `"auto"` or 3 to 9 columns (D035).
    fn gutter_width(&self, key: &Key<'_>, value: Value<'_>) -> Result<GutterWidth, ConfigError> {
        let rule = || self.invalid(key, "\"auto\" or an integer from 3 to 9");
        if value.get_ref().as_str() == Some("auto") {
            Ok(GutterWidth::Auto)
        } else if value.get_ref().is_integer() {
            Ok(GutterWidth::Columns(
                integer_in(value, 3, 9).ok_or_else(rule)?,
            ))
        } else {
            Err(rule())
        }
    }

    /// `indent_width` or `tab_width`: 1 to 16 (D057, D063).
    fn width(&self, key: &Key<'_>, value: Value<'_>) -> Result<u8, ConfigError> {
        integer_in(value, 1, 16).ok_or_else(|| self.invalid(key, "an integer from 1 to 16"))
    }

    /// The `[keys]` table: `meld` and `vim` with its modes (D031).
    fn keys(
        &self,
        config: &mut Config,
        key: &Key<'_>,
        value: Value<'_>,
    ) -> Result<(), ConfigError> {
        for (keymap, table) in self.table(key, value, "keys")? {
            match keymap.get_ref().as_ref() {
                "meld" => {
                    let overrides =
                        self.overrides(&keymap, table, KeySection::Meld, "keys.meld")?;
                    config.key_overrides.extend(overrides);
                }
                "vim" => self.vim_modes(config, &keymap, table)?,
                other => {
                    return Err(self.at(
                        &keymap,
                        format!("unknown keymap '{other}' in [keys.{other}]; use meld or vim"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The `[keys.vim]` table: one table of overrides per mode, normal, insert or visual (D031).
    fn vim_modes(
        &self,
        config: &mut Config,
        key: &Key<'_>,
        value: Value<'_>,
    ) -> Result<(), ConfigError> {
        for (mode, table) in self.table(key, value, "keys.vim")? {
            let name = mode.get_ref().as_ref();
            let section = match name {
                "normal" => KeySection::VimNormal,
                "insert" => KeySection::VimInsert,
                "visual" => KeySection::VimVisual,
                _ if !table.get_ref().is_table() => {
                    return Err(self.at(
                        &mode,
                        format!(
                            "key binding '{name}' directly in [keys.vim]: bindings belong in \
                             [keys.vim.normal], [keys.vim.insert] or [keys.vim.visual]"
                        ),
                    ));
                }
                _ => {
                    return Err(self.at(
                        &mode,
                        format!(
                            "the vim keymap has no mode '{name}' in [keys.vim.{name}]; \
                             its modes are normal, insert and visual"
                        ),
                    ));
                }
            };
            let section_name = format!("keys.vim.{name}");
            let overrides = self.overrides(&mode, table, section, &section_name)?;
            config.key_overrides.extend(overrides);
        }
        Ok(())
    }

    /// The entries of a value that must be a table named `name`.
    fn table<'i>(
        &self,
        key: &Key<'i>,
        value: Value<'i>,
        name: &str,
    ) -> Result<Vec<(Key<'i>, Value<'i>)>, ConfigError> {
        match value.into_inner() {
            DeValue::Table(table) => Ok(entries_in_order(table)),
            _ => Err(self.at(key, format!("[{name}] must be a table"))),
        }
    }

    /// The overrides of one key table: key sequences bound to action names, which are kept as
    /// text for S033 to validate (D031, D063).
    fn overrides(
        &self,
        key: &Key<'_>,
        value: Value<'_>,
        section: KeySection,
        name: &str,
    ) -> Result<Vec<KeyOverride>, ConfigError> {
        let mut overrides = Vec::new();
        for (keys, action) in self.table(key, value, name)? {
            let text = keys.get_ref().as_ref();
            if action.get_ref().is_table() {
                return Err(self.at(
                    &keys,
                    format!(
                        "unknown section [{name}.{text}]: [{name}] holds key bindings, not modes"
                    ),
                ));
            }
            let action: String = convert(action).ok_or_else(|| {
                self.at(
                    &keys,
                    format!("key '{text}' in [{name}] must be bound to an action name"),
                )
            })?;
            let sequence = KeySequence::parse(text)
                .map_err(|e| self.at(&keys, format!("invalid key sequence in [{name}]: {e}")))?;
            overrides.push(KeyOverride {
                section,
                keys: sequence,
                action,
                line: self.key_line(&keys),
            });
        }
        Ok(overrides)
    }
}
