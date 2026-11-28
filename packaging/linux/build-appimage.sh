#!/usr/bin/env bash
set -euo pipefail

# Execute no Linux com Rust, MKVToolNix, libmpv, fontconfig e linuxdeploy instalados.
project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
build_root="${MKVTB_BUILD_DIR:-$project_dir/target/appimage}"
appdir="$build_root/MKVToolbox.AppDir"
linuxdeploy="${LINUXDEPLOY:-linuxdeploy}"
if [[ "$(uname -m)" != x86_64 ]]; then
    printf 'Este script prepara apenas AppImage para x86_64.\n' >&2
    exit 1
fi
for tool in cargo mkvmerge mkvextract mkvpropedit fc-list "$linuxdeploy"; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Ferramenta ausente: %s\n' "$tool" >&2
        exit 1
    fi
done
mpv_library="$(ldconfig -p | awk '/libmpv\.so\.2 / && !found { print $NF; found=1 }')"
if [[ -z "$mpv_library" || ! -f "$mpv_library" ]]; then
    printf 'Biblioteca libmpv.so.2 não encontrada. Instale libmpv.\n' >&2
    exit 1
fi

cargo build --manifest-path "$project_dir/Cargo.toml" --release --locked
target_dir="${CARGO_TARGET_DIR:-$project_dir/target}"
binary="$target_dir/release/mkvtoolbox-prototipo"
mkdir -p "$appdir/usr/bin" "$build_root"
install -m 755 "$binary" "$appdir/usr/bin/mkvtoolbox-prototipo"
export OUTPUT="$build_root/MKVToolbox-x86_64.AppImage"
"$linuxdeploy" --appdir "$appdir" \
    --desktop-file "$project_dir/packaging/linux/mkvtoolbox.desktop" \
    --icon-file "$project_dir/packaging/linux/app-icon.png" \
    --executable "$binary" \
    --executable "$(command -v mkvmerge)" \
    --executable "$(command -v mkvextract)" \
    --executable "$(command -v mkvpropedit)" \
    --executable "$(command -v fc-list)" \
    --library "$mpv_library" --output appimage
printf 'AppImage criado: %s\n' "$OUTPUT"
