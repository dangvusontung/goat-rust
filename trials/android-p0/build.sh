#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
tools="$ANDROID_HOME/build-tools/35.0.0"
jar="$ANDROID_HOME/platforms/android-34/android.jar"
dest=../../target/p0
mkdir -p "$dest"
cargo build --locked --offline --release --target wasm32-unknown-unknown --target-dir "$dest"
build=$(mktemp -d "$dest/apk.XXXXXX")
mkdir "$build/assets"
python3 - "$dest/wasm32-unknown-unknown/release/goat_p0.wasm" "$build/assets/trial.html" <<'PY'
from pathlib import Path
import base64,sys
Path(sys.argv[2]).write_bytes(Path('trial.html').read_bytes().replace(b'__WASM__',base64.b64encode(Path(sys.argv[1]).read_bytes())))
PY
javac -encoding UTF-8 --release 8 -classpath "$jar" -d "$build" Trial.java
"$tools/d8" --release --min-api 26 --lib "$jar" --output "$build" "$build"/vn/goat/p0trial/*.class
"$tools/aapt" package -f -M AndroidManifest.xml -I "$jar" -A "$build/assets" -F "$build/base.apk"
(cd "$build"; "$tools/aapt" add base.apk classes.dex)
"$tools/zipalign" -f 4 "$build/base.apk" "$build/aligned.apk"
"$tools/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-key-alias androiddebugkey --ks-pass pass:android --v4-signing-enabled false --out "$dest/GOAT-P0.apk" "$build/aligned.apk"
"$tools/apksigner" verify --verbose "$dest/GOAT-P0.apk"
