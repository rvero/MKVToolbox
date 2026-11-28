<div align="center">

# MKVToolbox

**View, extract, edit, and mux Matroska files, with a built-in video preview.**

[![Latest release](https://img.shields.io/github/v/release/rvero/MKVToolbox?style=classic)](https://github.com/rvero/MKVToolbox/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/rvero/MKVToolbox/total?style=classic)](https://github.com/rvero/MKVToolbox/releases)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-blue?style=classic)](#download)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-orange?style=classic&logo=rust)](https://www.rust-lang.org/)
[![Languages](https://img.shields.io/badge/languages-PT%20%7C%20EN%20%7C%20ES-green?style=classic)](#languages)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow?style=classic)](LICENSE)

**English** · [Português (Brasil)](README.pt-BR.md) · [Español](README.es.md)

[Download](#download) · [Features](#features) · [Quick start](#quick-start) · [Updates](#updates) · [Custom themes](#custom-themes) · [Tech stack](#tech-stack) · [Development](#development) · [License](#license)

</div>

---

> [!IMPORTANT]
> **MKVToolbox is in early development** and may have bugs and unexpected behavior. Some advanced features are still incomplete and are marked throughout this document. Back up your files before editing them, and if you run into a problem, please [open an issue](https://github.com/rvero/MKVToolbox/issues).

## What is MKVToolbox?

MKVToolbox is a desktop application for working with Matroska files, such as MKV videos. It brings together tools to view, extract, and organize video, audio, and subtitle tracks, edit chapters, and create new files through muxing.

You can open several files at once in tabs and preview the video with the built-in player.

| You want to...                       | Use                                   |
| ------------------------------------ | ------------------------------------- |
| Pull tracks, chapters, or fonts out  | **Extract content**                   |
| Build a new MKV from selected parts  | **Multiplex**                         |
| Rename tracks or fix language/flags  | **Edit tracks** / **Edit header**     |
| Reorganize or import/export chapters | **Edit chapters**                     |
| Check the result before saving       | **Built-in video preview**            |

## Features

### Tracks and content

| Feature                    | What it does                                                                                                         |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| **Extract content**        | Extract all tracks, chapters, and fonts from a file, or choose a single item.                                        |
| **Multiplex**              | Combine the selected tracks and chapters into a new Matroska file, choosing the name and destination.                |
| **Edit tracks**            | Change properties such as name, language, and flags of video, audio, and subtitle tracks.                            |
| **Add and delete tracks**  | Add files to the project or remove the items you don't want in the result. Removal can be undone with `Ctrl+Z`.      |
| **View fonts**             | See the fonts attached to the file, with a preview when hovering over their names.                                   |

### Chapters and header

| Feature             | What it does                                                                                                           |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| **Edit chapters**   | Create and organize chapters, change names, languages, and timestamps, or import and export chapters as XML.           |
| **Edit header**     | Change file and track information on a copy of the MKV. *Advanced properties are still under development.*             |

### Preview and workspace

| Feature                       | What it does                                                                                           |
| ----------------------------- | ------------------------------------------------------------------------------------------------------ |
| **Video preview**             | Watch the preview with the built-in player, navigate the timeline, and switch audio and subtitle tracks. |
| **Tabs**                      | Open several files at once and switch between them in the workspace.                                   |
| **Themes and fonts**          | Choose from the available themes, change the text font in the preferences, or [create your own theme](#custom-themes). |
| **Multiple languages**        | Portuguese, English, and Spanish. See [Languages](#languages).                                         |

## Quick start

1. **Download** the file for your system from the [releases page](https://github.com/rvero/MKVToolbox/releases/latest). See [Download](#download).
2. **Install or run** it: the installer on Windows, the AppImage on Linux.
3. **Open one or more MKV files.** Each file opens in its own tab.
4. **Work on them:** edit tracks, chapters, or the header, preview the video, then extract or multiplex the result.

## Download

Go to the [MKVToolbox releases page](https://github.com/rvero/MKVToolbox/releases/latest) and download the file that matches your system.

| System  | File                                    | How to install                                          |
| ------- | --------------------------------------- | ------------------------------------------------------- |
| Windows | `MKVToolbox-Windows-x86_64-Setup.exe`   | Open the installer and follow the on-screen instructions. |
| Linux   | `MKVToolbox-x86_64.AppImage`            | Make it executable and run it (see below).              |

### Linux

> [!WARNING]
> **The Linux version is in testing** and is likely to have more issues than the Windows version. If you run into any, please [open an issue](https://github.com/rvero/MKVToolbox/issues) describing what happened and which distribution you use.

In the terminal, go to the folder where the file was saved and run:

```bash
chmod +x MKVToolbox-x86_64.AppImage
./MKVToolbox-x86_64.AppImage
```

### Requirements

- The available releases are for **x86_64** computers.
- Depending on your system, the AppImage may require **FUSE**.
- To update the AppImage, you need write permission for the folder where it is located.

## Updates

On startup, MKVToolbox checks for the latest stable version and **asks for confirmation before downloading** an update. You can also check manually with **Help → Check for updates**.

| Platform      | How the update is applied                                                                                   |
| ------------- | ----------------------------------------------------------------------------------------------------------- |
| Linux         | The AppImage is replaced and the new version takes effect after a restart.                                  |
| Windows       | The installer is opened after the download and the application is closed.                                   |

**Good to know**

- The downloaded file is verified against the **size and SHA-256** provided by the Release.
- Finish any pending edits before opening the installer on Windows.
- Automatic checking works in the AppImage and in the installed Windows application. Development builds do not update this way.
- If there is no connection, the application keeps working normally.
- Using this feature for the first time requires installing or downloading a version that already includes it.

## Languages

Choose **Portuguese**, **English**, or **Spanish** in the preferences, or use the system language. When the system language is not one of these, the application uses English.

## Custom themes

MKVToolbox ships with two themes, **Dark** and **White**, and you can add your own. A theme is just a small plain-text file in the `themes` folder, so no coding or rebuilding is needed.

### How a theme file works

Each line is `key=value`. Lines that start with `#` are comments. Colors are written in hexadecimal RGB, as `#RRGGBB`.

| Key       | What it controls                                                        |
| --------- | ----------------------------------------------------------------------- |
| `nome`    | The theme's name, as shown in the preferences.                          |
| `color`   | The color of the small square swatch next to the name in the preferences. |
| `modo`    | The base mode: `escuro` (dark) or `claro` (light).                      |
| `fundo`   | The window background.                                                  |
| `painel`  | Panels and grouped sections.                                            |
| `texto`   | Text and icons.                                                         |
| `borda`   | Borders and dividers.                                                   |
| `botao`   | Buttons and controls at rest.                                           |
| `hover`   | Buttons and rows when the mouse is over them.                           |
| `selecao` | The selected item, active tab, and highlights.                          |
| `campo`   | Text and number fields.                                                 |
| `erro`    | Error messages.                                                         |

The keys are written in Portuguese, exactly as shown above. Keep them unchanged and only edit the values.

### Create a theme in 5 steps

1. **Open the `themes` folder** and make a copy of an existing theme file (`Grafite.txt` for a dark base or `Claro.txt` for a light one). Give the copy a new name, such as `Midnight.txt`.
2. **Open your copy** in any text editor.
3. **Change `nome`** to the name you want to see in the preferences, **`color`** to a color that represents the theme, and set **`modo`** to `escuro` or `claro`.
4. **Change the colors.** Replace each `#RRGGBB` value with your own. Start with `fundo`, `painel`, and `texto`, then adjust the rest.
5. **Save the file**, open the preferences, and choose **Reload themes**. Your theme appears in the list, and you can select it right away.

To tweak your theme later, edit the file, save it, and use **Reload themes** again.

### Example

This is a complete dark theme with a blue-grey tone. Save it as `Midnight.txt` to try it:

```text
# Colors in hexadecimal RGB: #RRGGBB.
nome=Midnight
color=#1B2330
modo=escuro
fundo=#0E131B
painel=#151C27
texto=#E6EAF0
borda=#2C3646
botao=#222C3B
hover=#2F3B4F
selecao=#3A78B5
campo=#0E131B
erro=#F08A8A
```

### Tips for good-looking themes

- **Keep the text readable.** `texto` against `fundo` and `painel` should have strong contrast. A ratio of at least 7:1 is a comfortable target, and the built-in themes are above 14:1.
- **Make errors stand out.** `erro` should be easy to read on `fundo` and `painel`. Use a lighter red on dark themes and a darker red on light themes.
- **Step up in small increments.** A good pattern is `fundo` → `painel` → `botao` → `hover`, each one a little different from the last. On dark themes `hover` is lighter than `botao`; on light themes it is darker.
- **Keep a visible `borda`.** It separates fields and panels, and it matters most when `campo` and `fundo` are the same color, as in the Dark theme.
- **Use `selecao` only for selection.** Pick a color that stands out from the greys and keeps the `texto` readable on top of it.
- **Check the result in both modes if you share it.** If you build a pair of themes, make one `escuro` and one `claro`.

## Tech stack

| Technology | Role | License |
| ---------- | ---- | ------- |
| [Rust](https://www.rust-lang.org/) | The application's programming language. | MIT OR Apache-2.0 |
| [egui and eframe](https://github.com/emilk/egui) | Graphical interface and application window. | MIT OR Apache-2.0 |
| [MKVToolNix](https://mkvtoolnix.download/) | Identify, extract, mux, and edit Matroska files. | GPL-2.0 |
| [mpv / libmpv](https://mpv.io/) | Video playback and preview. | GPL-2.0-or-later, or LGPL-2.1-or-later depending on the build |
| [Lucide](https://lucide.dev/) | Interface icons. | ISC |
| [Inno Setup](https://jrsoftware.org/isinfo.php) and [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy) | Windows installer and Linux AppImage. | Inno Setup License; MIT |
| [GitHub Actions](https://github.com/features/actions) | Building and publishing releases. | n/a (service) |

Licenses are listed as published by each project. See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for details.

## Development

Instructions for building, testing, and publishing the project are in [DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md) (in Portuguese).

## Acknowledgments
 
MKVToolbox is an independent project and is **not affiliated with or endorsed by** [MKVToolNix](https://mkvtoolnix.download/), despite the similar name. It relies on MKVToolNix, created by Moritz Bunkus, to identify, extract, mux, and edit Matroska files.
 
Thanks to Moritz Bunkus and the MKVToolNix contributors, and to the authors of the other tools listed in the [Tech stack](#tech-stack).

## Star history

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date&theme=dark" />
  <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
  <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
</picture>

## License

MKVToolbox is released under the [MIT License](LICENSE).

Third-party software used by the project keeps its own licenses. See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
