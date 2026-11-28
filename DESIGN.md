# MKVToolbox — DESIGN.md

Design system for **MKVToolbox**, a Rust desktop app (egui / eframe) for viewing, extracting, editing, and muxing Matroska (MKV) files.

> **Source of truth:** every color below comes from the two theme files in `themes/`: `Grafite.txt` (display name **Dark**) and `Claro.txt` (display name **White**). Layout, component, and typography notes come from the app's documented features. Anything the theme files do not define is listed under [Open items](#10-open-items) instead of being guessed.

---

## 1. Visual Theme & Atmosphere

- **Mood:** a quiet, utilitarian tool with **two sibling themes**: a dark graphite one and a light neutral one. Both are neutral greys with a single cool-blue accent and a single red for errors. No decorative color.
- **Density:** desktop-app density. Many controls, lists, and editors visible at once (track lists, chapter tables, header fields, a video preview, multiple file tabs).
- **Philosophy:**
  - The UI recedes so the media content (video, track and chapter data) stays the focus.
  - Surfaces are separated by small steps in grey and thin borders, not by shadows or color.
  - Color carries meaning only in two places: **blue = selection**, **red = error**.
- **Theming model:** the whole look is driven by plain-text theme files (`key=value`). Users can add or edit themes and reload them from the preferences. Components must read colors from theme tokens, never from hard-coded hex values, so both built-in themes and user-made ones keep working.
- **Icons:** [Lucide](https://lucide.dev/) line icons.

| Theme | File           | `nome` | `modo`   | Swatch (`color`) | Character                                   |
| ----- | -------------- | ------ | -------- | ---------------- | ------------------------------------------- |
| Dark  | `Grafite.txt`  | Dark   | `escuro` | `#303030`        | Graphite greys; panels lighter than the app background |
| Light | `Claro.txt`    | White  | `claro`  | `#E5E5E5`        | Soft greys; panels **whiter** than the app background  |

## 2. Color Palette & Roles

Tokens use the theme files' own key names (Portuguese) so that agents and theme authors speak the same language.

| Token (theme key) | Role                                                              | Dark (`Grafite`) | Light (`Claro`) |
| ----------------- | ----------------------------------------------------------------- | ---------------- | --------------- |
| `fundo`           | App background; the base layer (behind panels, video area)        | `#101010`        | `#F1F1F1`       |
| `painel`          | Panels, sidebars, grouped sections                                | `#171717`        | `#FFFFFF`       |
| `campo`           | Text inputs and editable fields                                   | `#101010`        | `#FAFAFA`       |
| `botao`           | Button and control resting surface                                | `#2B2B2B`        | `#E8E8E8`       |
| `hover`           | Hover state for buttons and interactive rows                      | `#3A3A3A`        | `#D8D8D8`       |
| `borda`           | Dividers and outlines of panels, fields, and controls             | `#383838`        | `#BDBDBD`       |
| `texto`           | Primary text and icons                                            | `#ECECEC`        | `#202020`       |
| `selecao`         | Selected item, active tab, focus and selection highlight          | `#3684B8`        | `#327BAA`       |
| `erro`            | Error text, error icons, validation messages                      | `#E77373`        | `#A62E35`       |

**Meta keys (not UI colors)**

| Key     | Meaning                                                                          |
| ------- | -------------------------------------------------------------------------------- |
| `nome`  | Name shown in the preferences theme list                                         |
| `color` | Color of the small swatch square shown next to the theme name in the preferences |
| `modo`  | Base mode of the theme: `escuro` (dark) or `claro` (light)                       |

### Differences worth knowing

- **Control states move in opposite directions.** In both themes `painel` is *lighter* than `fundo`. But from `botao` to `hover`, Dark gets *lighter* (`#2B2B2B` → `#3A3A3A`) while Light gets *darker* (`#E8E8E8` → `#D8D8D8`). Never assume "lighter = more active" or the reverse; use the tokens.
- **`campo` vs `fundo`.** In Dark they are identical (`#101010`), so the outline alone separates a field from its surroundings. In Light, `campo` (`#FAFAFA`) differs slightly from `fundo` and from `painel`. The outline stays on in both.
- **Accent stays in the same hue family** (`#3684B8` / `#327BAA`), only slightly shifted for the base mode.
- **Error red is lighter on Dark** (`#E77373`) and darker on Light (`#A62E35`) to keep readable contrast on each background.

### Contrast (WCAG 2.x, computed from the values above)

| Foreground | Background | Dark   | Light  | Use                                           |
| ---------- | ---------- | ------ | ------ | --------------------------------------------- |
| `texto`    | `fundo`    | 16.1:1 | 14.4:1 | Body text on the app background               |
| `texto`    | `painel`   | 15.2:1 | 16.3:1 | Body text on panels                           |
| `texto`    | `campo`    | 16.1:1 | 15.6:1 | Text typed into fields                        |
| `texto`    | `botao`    | 12.0:1 | 13.3:1 | Button labels                                 |
| `texto`    | `hover`    | 9.6:1  | 11.4:1 | Button labels while hovered                   |
| `texto`    | `selecao`  | 3.5:1  | 3.5:1  | Text on selected rows (see note)              |
| `erro`     | `fundo`    | 6.4:1  | 6.1:1  | Error text on the background                  |
| `erro`     | `painel`   | 6.1:1  | 6.9:1  | Error text on panels                          |
| `selecao`  | `fundo`    | 4.7:1  | 4.1:1  | Accent used as text or icon color on the background |
| `selecao`  | `painel`   | 4.4:1  | 4.6:1  | Accent used as text or icon color on panels   |
| `borda`    | `fundo`    | 1.6:1  | 1.7:1  | Decorative separators only                    |

**Notes**

- `texto` on `selecao` is about 3.5:1 in **both** themes: acceptable for large or bold text, below 4.5:1 for small text. In Light, white (`#FFFFFF`) on `selecao` would reach 4.6:1; whether the app uses `texto` or white there is not defined in the theme files.
- `borda` is around 1.6–1.7:1 in both themes, so it is not enough on its own as the only cue that something is interactive.

## 3. Typography Rules

The theme files do not define fonts. What is known:

- The **text font is user-selectable** in the preferences, independent of the theme.
- Text color is always `texto`; error text uses `erro`.
- Rely on the egui text styles (heading, body, button, monospace, small) rather than fixed pixel sizes, so a user's font choice keeps working.

| Role                                   | Style            | Color    |
| -------------------------------------- | ---------------- | -------- |
| Window and section headings            | Heading          | `texto`  |
| Labels, menu items, list rows          | Body             | `texto`  |
| Button labels                          | Button           | `texto`  |
| Timestamps, SHA-256, codec/ID values   | Monospace        | `texto`  |
| Hints and secondary info               | Small            | `texto`  |
| Validation and failure messages        | Body             | `erro`   |

See [Open items](#10-open-items) for the default font family and exact sizes.

## 4. Component Stylings

All states are expressed with theme tokens, so the same description applies to both themes.

### Buttons
- **Rest:** background `botao`, label `texto`, 1px outline `borda`.
- **Hover:** background `hover`.
- **Active / selected (toggles):** background `selecao`.
- **Destructive actions** (for example, deleting a track): same button style; the destructive nature is communicated by the label and confirmation. `erro` is reserved for messages, not for button fills.

### Text fields and numeric fields
- Background `campo`, text `texto`, 1px outline `borda`.
- Keep the outline on every field. In Dark it is the only thing separating a field from `fundo`.
- Focused or selected text uses `selecao`.
- Invalid value: message in `erro` next to or below the field.

### Tabs (one tab per open file)
- Tab strip sits on `fundo`; each tab is a `botao` surface.
- Hovered tab: `hover`. Active tab: `selecao` indicator or fill.
- Multiple files can be open at once, so tabs must stay usable with many entries.

### Lists and tables (tracks, chapters, attached fonts)
- Rows on `painel`; separators `borda`.
- Hovered row: `hover`. Selected row: `selecao`.
- Track rows cover video, audio, and subtitle tracks. Properties edited per track: name, language, flags.
- Chapter rows: name, language, time. Chapters can be imported and exported as XML.
- Attached fonts: show the name; show a **preview on hover**.

### Video preview (mpv / libmpv)
- The video surface sits on `fundo`.
- Controls: timeline (seek), audio-track switcher, subtitle-track switcher.
- Control chrome uses `botao` / `hover`; the playback position uses `selecao`.

### Menus
- Standard menu bar. Known entry: **Help → Check for updates**.

### Dialogs and prompts
- On `painel` with a `borda` outline.
- Update prompt: asks for confirmation before downloading a new version.
- Pending-edit warning before launching the Windows installer.

### Preferences: theme picker
- Lists every theme file by `nome`, each with a square swatch filled with its `color`.
- **Reload themes** (*Recarregar temas*) re-reads the files in `themes/` after editing.
- Built-in entries: **Dark** (`#303030` swatch) and **White** (`#E5E5E5` swatch).

### Icons
- Lucide line icons in `texto`. Use `erro` only for error icons and `selecao` only for active or selected icons.

## 5. Layout Principles

- **Structure:** window → tab strip (open files) → workspace. The workspace holds the editors (tracks, chapters, header, fonts) and the video preview.
- **Layering:** `fundo` is the base; `painel` groups related controls on top of it.
- **Grouping:** group by task (extract, multiplex, edit tracks, edit chapters, edit header) rather than by data type.
- **Consistency:** the same control looks and behaves the same across every editor and in every theme.
- **Keyboard:** `Ctrl+Z` undoes track removal. Keep undo available for destructive list actions.

See [Open items](#10-open-items) for spacing scale and grid.

## 6. Depth & Elevation

Depth is expressed by **color steps, not shadows**. The tokens, from the base layer upward:

| Level | Token     | Dark      | Light     | Used for                             |
| ----- | --------- | --------- | --------- | ------------------------------------ |
| 0     | `fundo`   | `#101010` | `#F1F1F1` | App background, video area           |
| 1     | `painel`  | `#171717` | `#FFFFFF` | Panels and grouped sections          |
| 1     | `campo`   | `#101010` | `#FAFAFA` | Input fields (sits with its panel)   |
| 2     | `botao`   | `#2B2B2B` | `#E8E8E8` | Controls at rest                     |
| 3     | `hover`   | `#3A3A3A` | `#D8D8D8` | Hovered controls                     |

- `borda` draws the edge between levels.
- Do not add drop shadows or glows; they are not part of either theme.

## 7. Do's and Don'ts

**Do**
- Read every color from a theme token so both themes (and user-made ones) work.
- Test every new screen in **both** Dark and White.
- Keep `selecao` (blue) exclusively for selected, active, or focused items.
- Keep `erro` (red) exclusively for errors and failed validation.
- Keep a visible `borda` outline on fields; in Dark, `campo` equals `fundo`.
- Use `hover` on every interactive element, including list rows and tabs.
- Use larger or bolder text on `selecao` surfaces, where contrast is about 3.5:1.
- Keep the layout tolerant of text length: the interface ships in Portuguese, English, and Spanish.

**Don't**
- Don't hard-code hex values in components.
- Don't introduce new accent colors, gradients, or shadows.
- Don't rely on `borda` alone to show that something is interactive (about 1.6:1 against `fundo`).
- Don't use `erro` as a decorative or brand color.
- Don't assume the app is dark, or that "lighter" always means "more elevated".
- Don't use white or black literals for text; use `texto`.

## 8. Responsive Behavior

MKVToolbox is a desktop app (Windows and Linux, x86_64), so there are no mobile breakpoints.

- The window is resizable; panels and the video preview should adapt to the available size.
- Multiple open files are handled by tabs, not by multiple windows.
- Respect the user's chosen text font and size: do not clip labels.

## 9. Agent Prompt Guide

### Quick color reference

```
token     Dark      Light     role
fundo     #101010   #F1F1F1   app background
painel    #171717   #FFFFFF   panels
campo     #101010   #FAFAFA   input fields
botao     #2B2B2B   #E8E8E8   controls (rest)
hover     #3A3A3A   #D8D8D8   controls (hover)
borda     #383838   #BDBDBD   outlines and dividers
texto     #ECECEC   #202020   text and icons
selecao   #3684B8   #327BAA   selected / active / focus
erro      #E77373   #A62E35   errors only
```

### Ready-to-use prompts

- *"Build the track list for MKVToolbox: rows on `painel`, `borda` separators, `hover` on hover, `selecao` for the selected row, name/language/flags columns. Read colors from theme tokens and make sure it works in both Dark and White."*
- *"Create a chapter editor table in the MKVToolbox style with name, language, and time columns, plus import and export XML buttons using `botao` / `hover`."*
- *"Design the update confirmation dialog: `painel` surface, `borda` outline, `texto` body, two buttons (`botao`), and a warning to finish pending edits on Windows."*
- *"Write a new MKVToolbox theme file in the same `key=value` format as Grafite and Claro. Keep `texto` on `fundo` above 7:1 and `erro` on `painel` above 4.5:1."*

## 10. Open items

These are **not defined by the theme files** and were left out on purpose. Fill them in from the code (`src/`) or the running app:

- Default font family and the exact type scale.
- Spacing scale, corner radius, and stroke width (egui defaults are not documented in the theme).
- Whether the active tab uses a fill or an underline in `selecao`.
- Exact colors of the video controls and timeline.
- Whether text on `selecao` uses `texto` or a dedicated color.
- Whether any theme key is required or optional, and what happens when one is missing (for example, `Claro.txt` has no header comment explaining `nome` and `color`, while `Grafite.txt` does).
- Whether `modo` accepts values other than `escuro` and `claro`.

---

## Appendix — Theme file format

Theme files are plain text in the `themes/` folder, one per theme. After editing, use **Reload themes** (*Recarregar temas*) in the preferences.

**`Grafite.txt` (Dark)**

```text
# Hex RGB colors: #RRGGBB. Edit the file and use "Reload themes" in the preferences.
# nome is shown in the preferences; color is the color of the swatch square.
nome=Dark
color=#303030
modo=escuro
fundo=#101010
painel=#171717
texto=#ECECEC
borda=#383838
botao=#2B2B2B
hover=#3A3A3A
selecao=#3684B8
campo=#101010
erro=#E77373
```

**`Claro.txt` (White)**

```text
# Hex RGB colors: #RRGGBB. Edit the file and use "Reload themes" in the preferences.
nome=White
color=#E5E5E5
modo=claro
fundo=#F1F1F1
painel=#FFFFFF
texto=#202020
borda=#BDBDBD
botao=#E8E8E8
hover=#D8D8D8
selecao=#327BAA
campo=#FAFAFA
erro=#A62E35
```

| Key       | Type                 | Meaning                                     |
| --------- | -------------------- | ------------------------------------------- |
| `nome`    | text                 | Display name in the preferences             |
| `color`   | `#RRGGBB`            | Swatch color in the preferences             |
| `modo`    | `escuro` or `claro`  | Base mode of the theme                      |
| `fundo`   | `#RRGGBB`            | App background                              |
| `painel`  | `#RRGGBB`            | Panels                                      |
| `texto`   | `#RRGGBB`            | Text                                        |
| `borda`   | `#RRGGBB`            | Borders                                     |
| `botao`   | `#RRGGBB`            | Buttons                                     |
| `hover`   | `#RRGGBB`            | Hover state                                 |
| `selecao` | `#RRGGBB`            | Selection                                   |
| `campo`   | `#RRGGBB`            | Input fields                                |
| `erro`    | `#RRGGBB`            | Errors                                      |
