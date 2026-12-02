# Manual checks: what is automated and what the owner checks

The record of D074. Every item of the owner checklists of S061, S066, S067, S068, S073 and S074
is listed once. An **automated** item names the story whose end-to-end tests cover it; the test
names are added here when that story is committed. A **manual** item is what the harness cannot
see; the owner ticks it once, and again only when a later story changes what it checks.

## Manual: for the owner

| Source | Item | Done |
|---|---|---|
| S061 AC1 | README sections Installation, Use, Configuration, Terminal setup, in that order | [ ] |
| S061 AC1 | the Status section no longer says implementation has not started | [ ] |
| S061 AC7 | Configuration gives `~/.config/mend/config.toml` and `$XDG_CONFIG_HOME` | [ ] |
| S061 AC7 | Configuration shows a key override example in the S031 notation | [ ] |
| S061 AC7 | Configuration says that `"none"` removes a binding | [ ] |
| S061 AC8 | Use shows `mend .`, the comparison flags of §5 and `mend --no-index <old> <new>` | [ ] |
| S061 AC8 | Use shows the `git difftool` setup | [ ] |
| S061 AC14 | Installation: mend and the edtui fork side by side, the fork's `mend` branch, `cargo install --path mend`, the only route for now | [ ] |
| S061 AC9 | in iTerm2's own settings, Option is at its default and Option+arrows reach mend | [ ] |
| S066 AC11 | Terminal setup says the default band style needs the Unicode 13 block characters and that `band_style = "blocks"` is the fallback | [ ] |
| S068 AC4 | Terminal setup has the iTerm2 `⌘` mapping table (press, escape sequence, move; the eight rows) | [ ] |
| S068 AC4 | it warns that "Natural Text Editing" maps `⌘→` to `ctrl+e` | [ ] |
| S068 AC4 | it says Apple's Terminal scrolls on Home and End unless its profile sends them | [ ] |
| S068 AC5 | on the MacBook, iTerm2's profile has the eight `⌘` mappings, and pressing them moves as the table says | [ ] |
| S073 AC7 | the gallery's pictures look as in iTerm2: bands, sextants and wedges, Mac symbols, bold, cursor | [ ] |
| S074 AC1 | `AGENTS.md` "Always" has the end-to-end rule | [ ] |
| S074 AC2 | `AGENTS.md` lists the pytest, fixture and gallery commands | [ ] |
| S074 AC3 | the README's Development section: `python3`, `git`, making a fixture by hand | [ ] |
| D074 | `mend-e2e/tmux/readme.conf` holds the same lines as the README's tmux block | [ ] |

## Automated

| Source | Items | Covered by |
|---|---|---|
| S061 AC9 | 9.1 to 9.11: review keys, Option characters, kitty keys, wheel and click | S078 |
| S061 AC10 | 10.1 to 10.5: themes, truecolor, underlines, `NO_COLOR`, separators | S078 |
| S061 AC11 | 11.1 to 11.7: through tmux, focus refresh, OSC 52, colours, key fallbacks, theme fallback | S079 |
| S061 AC12 | 12.1 to 12.5: SSH simulated, OSC 52 up to 100 KB, hang-up, recovery, colours | S079 |
| S061 AC13 | 13.1 to 13.11: a full review in iTerm2, tmux and SSH | S080 |
| S061 AC16 | 16.1 to 16.3: the three setups covered | S080 |
| S066 AC12 | smooth and blocks bands in iTerm2, tmux and SSH | S081 |
| S067 AC13 | the overlay at 120, 200 and 60 × 20 columns; symbols; footer; hints; SSH `auto` and `plain` | S081 |
| S068 AC5 | the `⌘` mapping sequences and the `fn` keys, and their overlay forms | S081 |
| S073 AC7 | steps 2, 4, 5, 6: download once, files, index, old and new pictures, no gallery, offline skip | S073's suites |
