#!/usr/bin/env bash
# Package the release binary and verified native speech assets on each host OS.
set -euo pipefail
mkdir -p dist
stage=$(mktemp -d dist/stage.XXXXXXXX)
out=$stage/Canopy
if [[ "$RUNNER_OS" == macOS ]]; then
    app=$stage/Canopy.app
    out=$app/Contents/Resources
    mkdir -p "$app/Contents/MacOS"
    cp Info.plist "$app/Contents/"
fi
mkdir -p "$out"
cp -R ../LICENSE NOTICE.txt licenses "$out/"
fetch() {
    curl -fsSL --max-time 180 --retry 2 "$1" -o "$stage/$3" || return 1
    local actual
    if command -v sha256sum >/dev/null; then
        actual=$(sha256sum "$stage/$3")
    else
        actual=$(shasum -a 256 "$stage/$3")
    fi
    [[ "${actual%% *}" == "$2" ]]
}
model=vosk-model-small-en-us-0.15
digest=30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498
fetch "https://alphacephei.com/vosk/models/$model.zip" "$digest" speech.zip ||
    fetch "https://huggingface.co/ambind/$model/resolve/main/${model}_c_.zip" "$digest" speech.zip
if [[ "$RUNNER_OS" == Windows ]]; then
    7z x -y "-o$stage" "$stage/speech.zip"
else
    unzip -q "$stage/speech.zip" -d "$stage"
fi
mv "$stage/$model" "$out/speech"
test -s "$out/speech/am/final.mdl"

# Use only the native shared libraries from upstream binary distributions.
case "$RUNNER_OS" in
    Linux)
        fetch "https://files.pythonhosted.org/packages/fc/ca/83398cfcd557360a3d7b2d732aee1c5f6999f68618d1645f38d53e14c9ff/vosk-0.3.45-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.whl" 25e025093c4399d7278f543568ed8cc5460ac3a4bf48c23673ace1e25d26619f vosk.zip
        unzip -qj "$stage/vosk.zip" 'vosk/libvosk.so' -d "$out"
        cp -L /usr/lib/x86_64-linux-gnu/lib{portaudio.so.2,flite.so.1,flite_usenglish.so.1,flite_cmulex.so.1,flite_cmu_us_slt.so.1} "$out/"
        cp /usr/share/doc/libflite1/copyright "$out/licenses/Flite.txt"
        cp assets/canopy.png add-to-menu.sh "$out/"
        cp target/release/canopy-desk "$out/Canopy"
        "$out/Canopy" --verify
        xvfb-run -a "$out/Canopy" --smoke
        tar -C "$stage" -czf dist/Canopy-Linux-x64.tar.gz Canopy
        ;;
    Windows)
        fetch "https://files.pythonhosted.org/packages/c0/4c/deb0861f7da9696f8a255f1731bb73e9412cca29c4b3888a3fcb2a930a59/vosk-0.3.45-py3-none-win_amd64.whl" 6994ddc68556c7e5730c3b6f6bad13320e3519b13ce3ed2aa25a86724e7c10ac vosk.zip
        fetch "https://files.pythonhosted.org/packages/66/c7/16123d054aef6d445176c9122bfbe73c11087589b2413cab22aff5a7839a/sounddevice-0.5.3-py3-none-win_amd64.whl" f55ad20082efc2bdec06928e974fbcae07bc6c405409ae1334cefe7d377eb687 audio.zip
        7z e -y "-o$out" "$stage/vosk.zip" 'vosk/*.dll'
        7z e -y "-o$out" "$stage/audio.zip" '_sounddevice_data/portaudio-binaries/libportaudio64bit.dll'
        test -s "$out/libvosk.dll"
        test -s "$out/libportaudio64bit.dll"
        cp target/release/canopy-desk.exe "$out/Canopy.exe"
        (cd "$out" && powershell.exe -NoProfile -Command '$p = Start-Process -FilePath .\Canopy.exe -ArgumentList "--verify","--ci" -Wait -PassThru; if (Test-Path verification-error.txt) { Get-Content verification-error.txt }; exit $p.ExitCode')
        (cd "$stage" && 7z a -tzip ../Canopy-Windows-x64.zip Canopy)
        ;;
    macOS)
        fetch "https://files.pythonhosted.org/packages/44/19/5e8299237bc2005c3d155d3b48adba6fd6484465ad5c970302fc1d37947d/vosk-0.3.44-py3-none-macosx_10_6_universal2.whl" 029d0b3d6a5cff874c575b8a5814a4cccfb37608cff52e846c02a8c67a882801 vosk.zip
        fetch "https://files.pythonhosted.org/packages/2f/39/714118f8413e0e353436914f2b976665161f1be2b6483ac15a8f61484c14/sounddevice-0.5.3-py3-none-macosx_10_6_x86_64.macosx_10_6_universal2.whl" 278dc4451fff70934a176df048b77d80d7ce1623a6ec9db8b34b806f3112f9c2 audio.zip
        unzip -qj "$stage/vosk.zip" 'vosk/libvosk.dyld' -d "$out"
        unzip -qj "$stage/audio.zip" '*/libportaudio.dylib' -d "$out"
        cp target/release/canopy-desk "$app/Contents/MacOS/Canopy"
        cp assets/canopy.icns "$out/"
        codesign --force --sign - "$out/libvosk.dyld"
        codesign --force --sign - "$out/libportaudio.dylib"
        codesign --force --deep --sign - "$app"
        codesign --verify --deep "$app"
        "$app/Contents/MacOS/Canopy" --verify
        ditto -c -k --keepParent "$app" dist/Canopy-Mac-ARM64.zip
        ;;
    *) exit 1 ;;
esac
