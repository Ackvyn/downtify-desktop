#!/usr/bin/env bash
# Builds a self-contained Linux AppImage after `cargo build --release`.
# Uses linuxdeploy with the GTK plugin and bundles WebKitGTK helper processes.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="${VERSION:-$(sed -nE 's/^version = "([^"]+)".*/\1/p' Cargo.toml | head -1)}"
TAG="${TAG:-v$VERSION}"
OUTPUT_DIR="${OUTPUT_DIR:-$ROOT_DIR/dist}"
BIN="$ROOT_DIR/target/release/downtify-desktop"
APPDIR="$ROOT_DIR/AppDir"
TOOLS_DIR="${APPIMAGE_TOOLS_DIR:-${TMPDIR:-/tmp}/downtify-appimage-tools}"
OUT="$OUTPUT_DIR/downtify-desktop-${TAG}-x86_64.AppImage"

if [ ! -x "$BIN" ]; then
  echo "ERROR: $BIN is missing. Run: cargo build --release" >&2
  exit 1
fi

rm -rf "$APPDIR"
mkdir -p \
  "$OUTPUT_DIR" \
  "$TOOLS_DIR" \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/512x512/apps"
trap 'rm -rf "$APPDIR"' EXIT

cp "$BIN" "$APPDIR/usr/bin/downtify-desktop"
cp packaging/linux/downtify-desktop.desktop "$APPDIR/usr/share/applications/downtify-desktop.desktop"
cp packaging/linux/downtify-desktop.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/downtify-desktop.png"
cp packaging/linux/downtify-desktop.png "$APPDIR/downtify-desktop.png"
cp packaging/linux/downtify-desktop.png "$APPDIR/.DirIcon"

ensure_tool() {
  local name="$1"
  local url="$2"
  if command -v "$name" >/dev/null 2>&1; then
    command -v "$name"
    return
  fi
  local dest="${TOOLS_DIR}/${name}"
  if [ ! -x "$dest" ]; then
    curl -fsSL -o "$dest" "$url"
    chmod +x "$dest"
  fi
  echo "$dest"
}

LINUXDEPLOY="$(ensure_tool "linuxdeploy" \
  "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage")"
ensure_tool "linuxdeploy-plugin-gtk.sh" \
  "https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/7a3fbc31a9e5075073ff8790f26effbac5f84453/linuxdeploy-plugin-gtk.sh" >/dev/null
APPIMAGETOOL="$(ensure_tool "appimagetool" \
  "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage")"

# Bundle static FFmpeg tools so audio, YouTube preload and downloads work on
# systems that do not have ffplay or ffmpeg installed.
FFMPEG_DIR="${TOOLS_DIR}/ffmpeg"
FFMPEG_ARCHIVE="${TOOLS_DIR}/ffmpeg-linux64-gpl.tar.xz"
FFMPEG_URL="${FFMPEG_URL:-https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz}"
if [ ! -x "${FFMPEG_DIR}/bin/ffplay" ] || [ ! -x "${FFMPEG_DIR}/bin/ffmpeg" ]; then
  mkdir -p "$FFMPEG_DIR"
  if [ ! -f "$FFMPEG_ARCHIVE" ]; then
    curl -fsSL -o "$FFMPEG_ARCHIVE" "$FFMPEG_URL"
  fi
  tar -xJf "$FFMPEG_ARCHIVE" -C "$FFMPEG_DIR" --strip-components=1
fi
cp "${FFMPEG_DIR}/bin/ffmpeg" "$APPDIR/usr/bin/ffmpeg"
cp "${FFMPEG_DIR}/bin/ffplay" "$APPDIR/usr/bin/ffplay"
cp "${FFMPEG_DIR}/bin/ffprobe" "$APPDIR/usr/bin/ffprobe"
chmod +x "$APPDIR/usr/bin/ffmpeg" "$APPDIR/usr/bin/ffplay" "$APPDIR/usr/bin/ffprobe"
export APPIMAGE_EXTRACT_AND_RUN=1
export DEPLOY_GTK_VERSION=3
export NO_STRIP="${NO_STRIP:-1}"

WEBKIT_HELPER_DIR=""
for candidate in \
  /usr/lib/x86_64-linux-gnu/webkit2gtk-4.1 \
  /usr/lib64/webkit2gtk-4.1 \
  /usr/lib/webkit2gtk-4.1 \
  /usr/libexec/webkit2gtk-4.1; do
  if [ -d "$candidate" ] && [ -x "$candidate/WebKitWebProcess" ]; then
    WEBKIT_HELPER_DIR="$candidate"
    break
  fi
done

if [ -z "$WEBKIT_HELPER_DIR" ]; then
  echo "ERROR: Could not locate webkit2gtk-4.1 helper processes (WebKitWebProcess)." >&2
  exit 1
fi

mkdir -p "${APPDIR}${WEBKIT_HELPER_DIR}"
cp -a "${WEBKIT_HELPER_DIR}/." "${APPDIR}${WEBKIT_HELPER_DIR}/"

DEPLOY_ARGS=(
  --appdir "$APPDIR"
  --executable "$APPDIR/usr/bin/downtify-desktop"
  --desktop-file "$APPDIR/usr/share/applications/downtify-desktop.desktop"
  --icon-file packaging/linux/downtify-desktop.png
  --icon-filename downtify-desktop
  --plugin gtk
)

for helper in WebKitWebProcess WebKitNetworkProcess WebKitGPUProcess; do
  if [ -x "${APPDIR}${WEBKIT_HELPER_DIR}/${helper}" ]; then
    DEPLOY_ARGS+=(--deploy-deps-only "${APPDIR}${WEBKIT_HELPER_DIR}/${helper}")
  fi
done

INJECTED_BUNDLE="${APPDIR}${WEBKIT_HELPER_DIR}/injected-bundle/libwebkit2gtkinjectedbundle.so"
if [ -f "$INJECTED_BUNDLE" ]; then
  DEPLOY_ARGS+=(--deploy-deps-only "$INJECTED_BUNDLE")
fi

"$LINUXDEPLOY" "${DEPLOY_ARGS[@]}"

# Rewrite compile-time /usr/lib prefixes in bundled libwebkit2gtk so WebKit
# resolves its helper processes inside the AppDir. The replacement keeps the
# byte length equal (patchelf is not needed for this edit).
for webkit_lib in "$APPDIR"/usr/lib/libwebkit2gtk-4.1.so*; do
  [ -f "$webkit_lib" ] && [ ! -L "$webkit_lib" ] || continue
  orig_size="$(stat -c%s "$webkit_lib")"
  if [[ "$WEBKIT_HELPER_DIR" == /usr/libexec/* ]]; then
    LC_ALL=C sed -i 's|/usr/libexec|././/libexec|g' "$webkit_lib"
  else
    LC_ALL=C sed -i 's|/usr/lib|././/lib|g' "$webkit_lib"
  fi
  new_size="$(stat -c%s "$webkit_lib")"
  if [ "$orig_size" != "$new_size" ]; then
    echo "ERROR: Binary patch changed size of ${webkit_lib} (${orig_size} -> ${new_size})." >&2
    exit 1
  fi
done

rm -f "$APPDIR/AppRun" "$APPDIR/AppRun.wrapped"
cat > "$APPDIR/AppRun" <<'RUNEOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "${0}")")"
export APPDIR="${HERE}"
export PATH="${HERE}/usr/bin:${PATH}"
export LD_LIBRARY_PATH="${HERE}/usr/lib${LD_LIBRARY_PATH:+:${LD_LIBRARY_PATH}}"
if [ -d "${HERE}/apprun-hooks" ]; then
  for hook in "${HERE}/apprun-hooks/"*.sh; do
    if [ -f "$hook" ]; then
      . "$hook"
    fi
  done
fi
cd "${HERE}/usr" || exit 1
exec "${HERE}/usr/bin/downtify-desktop" "$@"
RUNEOF
chmod +x "$APPDIR/AppRun"

if ! ls "$APPDIR"/usr/lib/libwebkit2gtk-4.1.so* >/dev/null 2>&1; then
  echo "ERROR: libwebkit2gtk-4.1 was not bundled into AppDir/usr/lib." >&2
  exit 1
fi
if [ ! -x "${APPDIR}${WEBKIT_HELPER_DIR}/WebKitWebProcess" ] \
  || [ ! -x "${APPDIR}${WEBKIT_HELPER_DIR}/WebKitNetworkProcess" ]; then
  echo "ERROR: WebKitWebProcess or WebKitNetworkProcess missing from AppDir." >&2
  exit 1
fi

ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$OUT"
chmod +x "$OUT"
echo "Created: $OUT"
