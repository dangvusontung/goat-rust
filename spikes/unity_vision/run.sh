#!/bin/bash
set -eu
cd "$(dirname "$0")"
export TMPDIR="${TMPDIR:-$HOME/.cache/goat-unity}"
mkdir -p "$TMPDIR"
editor="$HOME/Unity/Hub/Editor/6000.3.31f1/Editor/Unity"
if [[ $1 == iOS ]]; then
  editor="${UNITY_EDITOR:-/Applications/Unity/Hub/Editor/6000.3.31f1/Unity.app/Contents/MacOS/Unity}"
  mkdir -p Build
  bash career-build.sh iOS
  exec "$editor" -batchmode -nographics -projectPath "$PWD" -buildTarget iOS -executeMethod DrillBuild.iOS -quit -logFile "$PWD/Build/iOS.log"
fi
mkdir -p Build Assets/Plugins/{x86_64,Android/libs/arm64-v8a}
rustc --edition 2021 --crate-type cdylib -O ../vision_drill/drill.rs -o Assets/Plugins/x86_64/libdrill.so
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
if [[ $1 == Emulator ]]; then
  mkdir -p Assets/Plugins/Android/libs/x86_64
  rustc --edition 2021 --crate-type cdylib -O --target x86_64-linux-android -C linker="$sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang" ../vision_drill/drill.rs -o Assets/Plugins/Android/libs/x86_64/libdrill.so
elif [[ $1 == Android ]]; then
  rustc --edition 2021 --crate-type cdylib -O --target aarch64-linux-android -C linker="$sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang" ../vision_drill/drill.rs -o Assets/Plugins/Android/libs/arm64-v8a/libdrill.so
fi
bash career-build.sh "$1"
args=()
if [[ $1 == Android || $1 == Emulator ]]; then args=(-buildTarget Android); fi
"$editor" -batchmode -force-vulkan -projectPath "$PWD" "${args[@]}" -executeMethod DrillBuild."$1" -quit -logFile "$PWD/Build/$1.log"
