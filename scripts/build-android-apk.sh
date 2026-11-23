#!/usr/bin/env bash
set -euo pipefail

# 构建 Lanpath Android arm64-v8a APK（libbox AAR + Rust libnsh.so + Gradle :app）
# 用法：bash scripts/build-android-apk.sh [debug|release]

MODE="${1:-debug}"
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

if [[ ! -f mobile/android/vpn/libs/lanpathcore.aar ]]; then
  echo "==> 未检测到 lanpathcore.aar，先构建 Go/libbox 绑定…"
  GOTOOLCHAIN=local bash mobile/lanpath-core/build-android.sh
fi

if [[ "$MODE" == "release" ]]; then
  CARGO_FLAGS=(--release --locked)
  PROFILE_DIR="release"
  GRADLE_TASK=":app:assembleRelease"
  APK_OUT="mobile/android/app/build/outputs/apk/release/app-release-unsigned.apk"
else
  CARGO_FLAGS=(--locked)
  PROFILE_DIR="debug"
  GRADLE_TASK=":app:assembleDebug"
  APK_OUT="mobile/android/app/build/outputs/apk/debug/app-debug.apk"
fi

echo "==> 交叉编译 apps/mobile ($PROFILE_DIR, aarch64-linux-android)…"
cargo build --manifest-path apps/mobile/Cargo.toml --target aarch64-linux-android "${CARGO_FLAGS[@]}"

TARGET_DIR="$(python3 -c 'import json, subprocess; print(json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", "apps/mobile/Cargo.toml"]))["target_directory"])')"
SO_PATH="$TARGET_DIR/aarch64-linux-android/$PROFILE_DIR/libnsh.so"

mkdir -p mobile/android/app/src/main/jniLibs/arm64-v8a
cp "$SO_PATH" mobile/android/app/src/main/jniLibs/arm64-v8a/libnsh.so

echo "==> 执行 Gradle $GRADLE_TASK…"
(cd mobile/android && ./gradlew "$GRADLE_TASK")

echo "==> APK 构建完成：$APK_OUT"
ls -lh "$APK_OUT"
