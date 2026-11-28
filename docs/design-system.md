# Design system (version 1)

Browsable copy with component previews: https://claude.ai/artifact/2AeTunUs3uzAywbMQ3P3ij
Godot Theme: `godot/resources/ui/frontiers_theme.tres`. This file and the Theme hold the values; change them together.

## Rules
Version 1, approved 2026-11-28. Warm, chunky, plain-spoken UI for a 2D captain's-chair game. Source principles: `UI_DESIGN.md` in LoveStench/frontiers.

### Scope
Foundations plus Button, Panel, Chip, Attention card and Data table, tried on a sample pirate toll prompt. Anything else waits until a real screen needs it.

### Targets
Minimum 1920x1080, keyboard and mouse. The repo's screenshot tests still require the trade screen to fit 1280x720; that test is unchanged and needs a decision before the trade screen is restyled.

### Words
Plain language, sentence case. Buttons say what happens: "Pay toll", not "OK". Ages read "Seen 4 d ago". No jokes in labels: the game is earnest.

### Colour
Few colours with fixed meanings. `accent` means "you can act on this" and nothing else. Status colours never decorate. Every status also carries a word, so it survives colour blindness.

### Belief and truth
Live: filled `live` dot and "Live", values in `ink`. Remembered: hollow ring and an age, values in `ink-muted`. The shape differs, not only the colour. Fading by age is not designed yet.

### Attention levels
Critical, Warning, Notice and Log follow `UI_DESIGN.md`, where they are still PROPOSED. If they change there, change them here.

### Density
- **Chunky** (default): ship, alerts, prompts. `body` 20px, controls `control-chunky`, padding `space-24`.
- **Compact**: market, contract board and other tables. `table` 16px, rows `control-compact`, padding `space-8`.

One screen may use both: a compact table inside a chunky frame.

### Shape and Godot
This has to become one Godot Theme. Use only flat fills, solid borders and rounded corners, which StyleBoxFlat draws. No gradients, blur or dashed borders. Nothing here is decorative captain's-chair chrome.

### Type
Nunito (Google Fonts) is a proposal. Before adopting it, add the font files to the repo and check that number columns align in Godot.

### Icons
None yet. The triangle, dot and ring are simple shapes standing in. All shipped art is human-made, per the art bible.

## Colours
| Name | Value | Use |
|---|---|---|
| `bg` | `#1b1613` | Screen background behind panels. |
| `panel` | `#2a221d` | Default panel and card fill. Text: ink, ink-muted. |
| `panel-raised` | `#382e27` | Raised areas: table header, hovered row, secondary button. |
| `line` | `#54463a` | Decorative dividers only. Not enough contrast for control edges. |
| `line-strong` | `#9c8873` | Control borders on panel and panel-raised. |
| `ink` | `#f6ecda` | Main text. |
| `ink-muted` | `#cbbba5` | Secondary text and remembered (not live) values. |
| `accent` | `#ee9f3d` | Actions, selection and focus ring. Never a status. |
| `on-accent` | `#1b1613` | Text on accent. |
| `critical` | `#ff8874` | Attention: Critical (proposed level). Always with the word and the triangle. |
| `warning` | `#f5da6a` | Attention: Warning (proposed level). Always with the word. |
| `notice` | `#93c6ee` | Attention: Notice (proposed level). |
| `live` | `#82d6b4` | Observed now. Always with a filled dot and the word Live. |
| `on-signal` | `#1b1613` | Text on critical, warning, notice or live fills. |

## Sizes
- Text (px): display 40, title 28, heading 22, body 20, label 18, caption and table 16, table head 14.
- Spacing (px): 4, 8, 12, 16, 24, 32.
- Corner radius (px): chips and tables 6, buttons 10, panels 16.
- Borders 2px (Critical 4px). Control height: 48 chunky, 32 compact.

## Using the Theme
Set it on a screen's root Control, then pick a `theme_type_variation`:

| Control | Variations |
|---|---|
| Button | (none), `ButtonPrimary`, `ButtonCompact` |
| PanelContainer | (none), `AlertCritical`, `AlertWarning`, `AlertNotice`, `AlertLog` |
| Label | (none), `LabelTitle`, `LabelHeading`, `LabelMuted`, `LabelCompact`, `Chip`, `ChipMuted`, `ChipCritical`, `ChipWarning`, `ChipNotice` |
| Tree | styled compact by default |

Spacing between controls is set on containers, not by the Theme.

## Not done yet
- The Theme has not been opened or imported in Godot, and no scene uses it.
- `project.godot` has a 1280x720 base viewport with `canvas_items` stretch. At 1920x1080 that scales these sizes by 1.5. The base viewport needs to become 1920x1080 before a screen uses the Theme, which affects the existing screens.
- The screenshot tests still require the trade screen to fit 1280x720.
- No Nunito font files: the Theme uses Godot's default font, so headings are not bold.
- The live dot, remembered ring and Critical triangle need small icons or custom drawing.
