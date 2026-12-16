#!/usr/bin/env bash
set -euo pipefail

if [[ -z "${ANDROID_HOME:-}" ]]; then
    if [[ -d "$HOME/Library/Android/sdk" ]]; then
        ANDROID_HOME="$HOME/Library/Android/sdk"
    else
        ANDROID_HOME="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
    fi
fi
export ANDROID_HOME
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"

NDK_VERSION="${ANDROID_NDK_VERSION:-27.2.12479018}"
SDKMANAGER="${ANDROID_SDKMANAGER:-$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager}"

if [[ ! -x "$SDKMANAGER" ]]; then
    if command -v sdkmanager >/dev/null 2>&1; then
        SDKMANAGER="$(command -v sdkmanager)"
    else
        echo "sdkmanager not found. Install Android command-line tools and set ANDROID_HOME." >&2
        exit 1
    fi
fi

echo "Installing Android NDK $NDK_VERSION into $ANDROID_HOME"
"$SDKMANAGER" --sdk_root="$ANDROID_HOME" "ndk;$NDK_VERSION"
