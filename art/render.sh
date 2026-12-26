#!/usr/bin/env bash
# Run from the repository root. Requires Rust and FFmpeg with libwebp,
# libvpx-vp9 and libx264. The still and the two codecs share one render.
set -euo pipefail
build=$(mktemp -d)
trap 'rm -f "$build/meadow"; rmdir "$build"' EXIT
rustc -O art/meadow.rs -o "$build/meadow"
for theme in night day; do
    dest="docs/meadow-$theme"
    "$build/meadow" "$theme" 108 | "${FFMPEG:-ffmpeg}" -loglevel error -y \
        -f rawvideo -pixel_format rgb24 -video_size 1024x576 -framerate 24 -i - \
        -frames:v 1 -c:v libwebp -quality 92 "$dest.webp" \
        -an -pix_fmt yuv420p -c:v libvpx-vp9 -threads 2 -row-mt 1 -cpu-used 3 -crf 32 -b:v 0 "$dest.webm" \
        -an -pix_fmt yuv420p -c:v libx264 -threads 2 -crf 23 -movflags +faststart "$dest.mp4"
done
