#!/usr/bin/env bash
# Linux x64. Extract verified Ubuntu Noble packages without installing them.
# Sourced from package.sh, which provides fetch, stage and out.
mkdir -p "$stage/ocr" "$out/ocr"
while read -r path digest; do
    fetch "https://archive.ubuntu.com/ubuntu/pool/universe/$path" "$digest" ocr.deb
    dpkg-deb -x "$stage/ocr.deb" "$stage/ocr"
done <<'PACKAGES'
t/tesseract/tesseract-ocr_5.3.4-1build5_amd64.deb 2dfac382d77215aee0c3de4a2a2205505d5f2195e72e79b54ad32154fc08da77
t/tesseract-lang/tesseract-ocr-eng_4.1.0-2_all.deb b1996b3113c78663f4dd16cf18aa1f288b07e9624f8d4a0ddbd7d9b52a234ba7
t/tesseract/libtesseract5_5.3.4-1build5_amd64.deb a38438115dc203b5abc1e6a6b24eb5273ba82161a11faa2f619bf5f7622efb14
l/leptonlib/liblept5_1.82.0-3build4_amd64.deb c2bb81d58f032b09917c0d50994cce905287a1596304a4e99681a03601456ea8
PACKAGES
ocr="$stage/ocr/usr"
cp -L "$ocr/bin/tesseract" "$ocr/lib/x86_64-linux-gnu/"{libtesseract.so.5,liblept.so.5} \
    "$ocr/share/tesseract-ocr/5/tessdata/eng.traineddata" "$out/ocr/"
for package in tesseract-ocr tesseract-ocr-eng libtesseract5 liblept5; do
    cp "$ocr/share/doc/$package/copyright" "$out/licenses/$package.txt"
done
