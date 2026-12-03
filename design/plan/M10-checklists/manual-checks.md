# Manual checks: what is automated and what the owner checks

The record of D074. Every item of the owner checklists of S061, S066, S067, S068, S073 and S074 is
listed once, with the history mode items of S085 to S089 (M11). An **automated** item names the
end-to-end tests that cover it. A **manual** item is what the harness cannot see; the owner ticks it
once, and again only when a later story changes what it checks.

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
| S089 AC1 | Use shows `mend --log`, a range and paths, and a paragraph on history mode (commit list, message and details, read-only diffs against the first parent, `toggle-history`) | [ ] |
| S089 AC3 | the README's history paragraph reads well and matches what the owner sees in `mend --log` | [ ] |

## Automated

Each test's name starts with the criterion and the checklist item it covers, for example
`ac1_s061_9_1_alt_down_goes_to_the_next_change` for S061 item 9.1.

| Source | Items | Covered by (in `mend-e2e/tests/`) |
|---|---|---|
| S061 AC9 | 9.1 to 9.6: review keys | `s078_ac1_review_keys.rs` |
| S061 AC9 | 9.7: Option characters | `s078_ac2_option_characters.rs` |
| S061 AC9 | 9.8, 9.9: kitty keys | `s078_ac3_kitty_keys.rs` |
| S061 AC9 | 9.10, 9.11: wheel and click | `s078_ac4_mouse.rs` |
| S061 AC10 | 10.1, 10.2, 10.3, 10.5: themes, truecolor, underlines, separators | `s078_ac5_colours.rs` |
| S061 AC10 | 10.4: `NO_COLOR` | `s078_ac6_mono.rs` |
| S061 AC11 | 11.1: focus refresh through tmux | `s079_ac1_focus_through_tmux.rs` |
| S061 AC11 | 11.2: OSC 52 through tmux | `s079_ac2_copy_through_tmux.rs` |
| S061 AC11 | 11.3: true colour through tmux | `s079_ac3_colours_through_tmux.rs` |
| S061 AC11 | 11.4, 11.5: `ctrl+shift+l` and `ctrl+shift+o` through tmux | `s079_ac4_key_fallbacks_through_tmux.rs` |
| S061 AC11 | 11.6, 11.7: theme, `COLORFGBG`, dark; usable throughout | `s079_ac5_theme_fallback.rs` |
| S061 AC12 | 12.1, 12.2: OSC 52 over SSH, up to 100 KB | `s079_ac6_copy_over_ssh.rs` |
| S061 AC12 | 12.3, 12.4: hang-up, recovery copy | `s079_ac7_hangup_over_ssh.rs` |
| S061 AC12 | 12.5: colours over SSH | `s079_ac8_colours_over_ssh.rs` |
| S061 AC13, AC16 | 13.1 to 13.11 in iTerm2, tmux and SSH; 16.1 to 16.3 | `s080_ac1_full_review.rs` |
| S066 AC12 | smooth and blocks bands in iTerm2, tmux and SSH | `s081_ac1_bands.rs` |
| S067 AC13 | items 1, 2: overlay columns at 120 and 200 | `s081_ac2_overlay_columns.rs` |
| S067 AC13 | items 3, 4: symbols, footer, status line | `s081_ac3_symbols.rs` |
| S067 AC13 | items 5, 6: SSH with `auto` and `plain` | `s081_ac4_ssh_symbols.rs` |
| S067 AC13 | item 7: 60 × 20, scrolling | `s081_ac5_small_screen.rs` |
| S068 AC5 | items 1, 2: the `⌘` mapping sequences | `s081_ac6_command_arrows.rs` |
| S068 AC5 | item 3: the `fn` keys and their overlay forms | `s081_ac7_fn_keys.rs` |
| S073 AC7 | steps 2, 4, 5, 6: download once, files, index, old and new, no gallery, offline skip | `s073_*.rs`, and `scripts/tests/test_gallery_fonts.py` |
| S085 AC1 to AC10 | `--log` start, navigator, details, files, status, layout, control text, first screen | `s085_*.rs` |
| S086 AC1 to AC12 | focus, walking, commit keys, paging, hiding, review keys, mouse, overlay, refresh | `s086_*.rs` |
| S087 AC1 to AC6 | `toggle-history` both ways, kept edits, `--no-index`, reads on first open | `s087_*.rs` |
| S088 AC1 to AC5 | the commit filter: subject, author, hash, `esc`/`enter`, paging, no match | `s088_ac5_filter.rs` |

S081 found one defect, fixed there: the wheel over the open keys overlay also scrolled the panes
behind it.
