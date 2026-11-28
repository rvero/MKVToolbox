# Third-Party Licenses

MKVToolbox is released under the [MIT License](LICENSE). It also uses, and may distribute alongside it, software written by other people. Each of those components keeps its own license, listed below.

MKVToolbox is an independent project. It is **not affiliated with or endorsed by** the authors of any component listed here.

> The licenses are summarized as published by each project. They can change between versions, so the license file shipped with the exact version you use is the authoritative text.

## Components distributed with MKVToolbox

These components are part of the application or are bundled with its installer or AppImage.

| Component | What it is used for | License | Source code |
| --------- | ------------------- | ------- | ----------- |
| [MKVToolNix](https://mkvtoolnix.download/) | Identifying, extracting, muxing, and editing Matroska files (`mkvmerge`, `mkvextract`, `mkvinfo`, `mkvpropedit`). | GPL-2.0 | <https://codeberg.org/mbunkus/mkvtoolnix> |
| [mpv / libmpv](https://mpv.io/) | Video playback and preview. | GPL-2.0-or-later by default, or LGPL-2.1-or-later when built with the LGPL option | <https://github.com/mpv-player/mpv> |
| [egui and eframe](https://github.com/emilk/egui) | Graphical interface and application window. | MIT OR Apache-2.0 | <https://github.com/emilk/egui> |
| [Lucide](https://lucide.dev/) | Interface icons. | ISC (parts derived from Feather are MIT) | <https://github.com/lucide-icons/lucide> |
| [Rust](https://www.rust-lang.org/) standard library | Runtime and standard library compiled into the executable. | MIT OR Apache-2.0 | <https://github.com/rust-lang/rust> |
| Other Rust crates | Libraries compiled into the executable. | Varies by crate | See `Cargo.lock` for the exact list and versions |

### About MKVToolNix and mpv

- **MKVToolNix** is licensed under the GNU General Public License, version 2. MKVToolbox runs its command-line tools to read and write Matroska files. When a release bundles these tools, the corresponding source code is available from the project's website and repository linked above.
- **mpv / libmpv** is licensed under the GPL version 2 or later by default, and under the LGPL version 2.1 or later when it is built with the LGPL option. Which one applies depends on how the copy bundled with a given release was built. The source code is available from the repository linked above.

### About the Rust crates

The Rust libraries compiled into the executable are pinned in `Cargo.lock`. Their names, versions, and licenses can be listed with tools such as [`cargo-about`](https://github.com/EmbarkStudios/cargo-about) or [`cargo-license`](https://github.com/onur/cargo-license).

## Tools used to build and publish MKVToolbox

These tools are used to produce the releases. Apart from what their own installers or runtimes place inside the packages, they are not part of the application.

| Tool | What it is used for | License |
| ---- | ------------------- | ------- |
| [Inno Setup](https://jrsoftware.org/isinfo.php) | Creating the Windows installer. | Inno Setup License |
| [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy) | Creating the Linux AppImage. | MIT |
| [GitHub Actions](https://github.com/features/actions) | Building and publishing releases. | Service (not distributed) |

## License texts

The full text of each license is available from the official sources:

- GNU General Public License, version 2: <https://www.gnu.org/licenses/old-licenses/gpl-2.0.html>
- GNU Lesser General Public License, version 2.1: <https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html>
- MIT License: <https://opensource.org/license/mit>
- Apache License, version 2.0: <https://www.apache.org/licenses/LICENSE-2.0>
- ISC License: <https://opensource.org/license/isc-license-txt>
- Inno Setup License: <https://jrsoftware.org/files/is/license.txt>

## Corresponding source code

For the GPL and LGPL components listed above, you can get the source code from the repositories linked in the table. If you cannot find the source for a component bundled in a release, please [open an issue](https://github.com/rvero/MKVToolbox/issues) and we will point you to it.
