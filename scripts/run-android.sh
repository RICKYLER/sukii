#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ -z "${ANDROID_HOME:-}" ]]; then
    if [[ -d "$HOME/Library/Android/sdk" ]]; then
        ANDROID_HOME="$HOME/Library/Android/sdk"
    else
        ANDROID_HOME="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
    fi
fi
export ANDROID_HOME
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${NDK_HOME:-}}"
export PATH="$HOME/.cargo/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"

if [[ ! -d "$ANDROID_HOME" ]]; then
    echo "Android SDK not found. Set ANDROID_HOME to your SDK directory." >&2
    exit 1
fi

if [[ -z "${ANDROID_NDK_HOME:-${NDK_HOME:-}}" && -d "$ANDROID_HOME/ndk" ]]; then
    ANDROID_NDK_HOME="$(find "$ANDROID_HOME/ndk" -mindepth 1 -maxdepth 1 -type d | sort | tail -n 1)"
fi
if [[ -z "${ANDROID_NDK_HOME:-${NDK_HOME:-}}" ]]; then
    "$ROOT/scripts/setup-ndk.sh"
    ANDROID_NDK_HOME="$(find "$ANDROID_HOME/ndk" -mindepth 1 -maxdepth 1 -type d | sort | tail -n 1)"
fi
if [[ -z "$ANDROID_NDK_HOME" ]]; then
    echo "Android NDK was not found under $ANDROID_HOME/ndk." >&2
    exit 1
fi
export ANDROID_NDK_HOME
export NDK_HOME="$ANDROID_NDK_HOME"

if ! command -v adb >/dev/null 2>&1; then
    echo "adb is missing. Install Android platform-tools through sdkmanager." >&2
    exit 1
fi

DEVICE="$(adb devices | awk '$2 == "device" && $1 ~ /^emulator-/ { print $1; exit }')"
if [[ -z "$DEVICE" ]]; then
    if ! command -v emulator >/dev/null 2>&1; then
        echo "No running emulator and Android emulator is not installed." >&2
        exit 1
    fi
    AVD="$(emulator -list-avds | head -n 1)"
    if [[ -z "$AVD" ]]; then
        echo "No Android Virtual Device found. Create one with the Android SDK tools." >&2
        exit 1
    fi
    emulator -avd "$AVD" -no-snapshot-load &
    until [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == "1" ]]; do
        sleep 2
    done
fi

cd "$ROOT/crates/suki-mobile"
if ! command -v dx >/dev/null 2>&1; then
    echo "Dioxus CLI is missing. Install it with: cargo install dioxus-cli --version 0.7.10 --locked" >&2
    exit 1
fi

dx serve --platform android --features mobile
