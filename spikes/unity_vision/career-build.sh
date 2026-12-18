#!/bin/bash
set -eu
cd "$(dirname "$0")"
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
case "$1" in
 Emulator) target=x86_64-linux-android; folder=Android/libs/x86_64
 export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang";;
 Android) target=aarch64-linux-android; folder=Android/libs/arm64-v8a
 export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang";;
 iOS) target=aarch64-apple-ios; folder=iOS;;
 *) target=x86_64-unknown-linux-gnu; folder=x86_64;;
esac
mkdir -p Assets/Plugins/$folder
cargo build --locked --release --manifest-path Career/Cargo.toml --target "$target"
base=Career/target/$target/release
if [[ $1 == iOS ]];then
 cp "$base/libcareer.a" Assets/Plugins/iOS/
else
 cp "$base/libcareer.so" Assets/Plugins/$folder/
fi
