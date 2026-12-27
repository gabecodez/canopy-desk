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

# Keep speech recognition and synthesis offline, including on a fresh setup.
voice="$out/voice"
sherpa=https://github.com/k2-fsa/sherpa-onnx/releases/download
tts=vits-piper-en_GB-jenny_dioco-medium
asr=sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8
case "$RUNNER_OS" in
    Linux)
        platform=linux-x64-shared
        checksum=db01ace06659c1adb6706c8bf26d2e51d2af20b87a560d1368458bfdbe3989a9 ;;
    Windows)
        platform=win-x64-shared-MD-Release
        checksum=caefc298f42fc2c5c3ff4e41082ca18dcd10ed06a758ddf53bfa3253aebcd461 ;;
    macOS)
        platform=osx-universal2-shared
        checksum=396be5ea5bfd22c37f939f94bf3dbfcb5a953aa1cd13b4453c4f799eb128578d ;;
    *) exit 1 ;;
esac
runtime=sherpa-onnx-v1.12.23-$platform
fetch "$sherpa/v1.12.23/$runtime.tar.bz2" "$checksum" runtime.tar.bz2
fetch "$sherpa/tts-models/$tts.tar.bz2" a0888024569bafbefc05a4b48ddf8419d8dbbf3205f4af37cf7c6f1a87cc20c5 tts.tar.bz2
fetch "$sherpa/asr-models/$asr.tar.bz2" 17f945007b52ccd8b7200ffc7c5652e9e8e961dfdf479cefcabd06cf5703630b asr.tar.bz2
for part in runtime tts asr; do
    if [[ "$RUNNER_OS" == Windows ]]; then
        7z x -so "$stage/$part.tar.bz2" | 7z x -si -ttar -y "-o$stage"
    else
        tar -xjf "$stage/$part.tar.bz2" -C "$stage"
    fi
done
mv "$stage/$tts" "$voice"
mv "$stage/$asr/model.int8.onnx" "$voice/parakeet.int8.onnx"
mv "$stage/$asr/tokens.txt" "$voice/parakeet-tokens.txt"
lib="$stage/$runtime/lib"
case "$RUNNER_OS" in
    Linux) cp -L "$lib/"{libonnxruntime.so,libsherpa-onnx-c-api.so} "$voice/" ;;
    Windows) cp "$lib/"{onnxruntime.dll,onnxruntime_providers_shared.dll,sherpa-onnx-c-api.dll} "$voice/" ;;
    macOS)
        cp "$lib/"{libonnxruntime.1.23.2.dylib,libsherpa-onnx-c-api.dylib} "$voice/"
        for library in "$voice/"*.dylib; do codesign --force --sign - "$library"; done
        ln -s libonnxruntime.1.23.2.dylib "$voice/libonnxruntime.dylib" ;;
esac
prepare_voice() {
    if [[ "$RUNNER_OS" == Windows ]]; then
        (cd "$out" && powershell.exe -NoProfile -Command 'foreach ($mode in "--verify-voice","--prepare-lesson") { $p = Start-Process -FilePath .\Canopy.exe -ArgumentList $mode,"--ci" -Wait -PassThru; if ($p.ExitCode) { if (Test-Path verification-error.txt) { Get-Content verification-error.txt }; exit $p.ExitCode } }')
    else
        "$1" --verify-voice
        "$1" --prepare-lesson
    fi
    for i in {0..13}; do test -s "$voice/guide-$i.wav"; done
}

# Use only the native shared libraries from upstream binary distributions.
case "$RUNNER_OS" in
    Linux)
        source ./bundle-ocr.sh
        fetch "https://files.pythonhosted.org/packages/fc/ca/83398cfcd557360a3d7b2d732aee1c5f6999f68618d1645f38d53e14c9ff/vosk-0.3.45-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.whl" 25e025093c4399d7278f543568ed8cc5460ac3a4bf48c23673ace1e25d26619f vosk.zip
        unzip -qj "$stage/vosk.zip" 'vosk/libvosk.so' -d "$out"
        cp -L /usr/lib/x86_64-linux-gnu/lib{portaudio.so.2,flite.so.1,flite_usenglish.so.1,flite_cmulex.so.1,flite_cmu_us_slt.so.1} "$out/"
        cp /usr/share/doc/libflite1/copyright "$out/licenses/Flite.txt"
        cp assets/canopy.png add-to-menu.sh "$out/"
        cp target/release/canopy-desk "$out/Canopy"
        prepare_voice "$out/Canopy"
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
        prepare_voice "$out/Canopy.exe"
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
        prepare_voice "$app/Contents/MacOS/Canopy"
        codesign --force --deep --sign - "$app"
        codesign --verify --deep "$app"
        "$app/Contents/MacOS/Canopy" --verify
        ditto -c -k --keepParent "$app" dist/Canopy-Mac-ARM64.zip
        ;;
    *) exit 1 ;;
esac
