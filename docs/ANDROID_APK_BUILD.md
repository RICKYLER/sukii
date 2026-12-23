# Building the Suki Android APK

This guide describes how to build and install the native Android application from this repository. It is based on the current `main` branch configuration.

## 1. What is being built?

Suki's Android app is the Dioxus/Rust application in `crates/suki-mobile`. It is not a React Native or web-wrapper project.

Relevant repository configuration:

- Dioxus CLI: **0.7.10** (pinned by the CI workflow).
- Android application ID: `ph.sukidavao.mobile`.
- Minimum Android SDK: **28** (Android 9).
- Compile/target SDK: **35**.
- Android NDK: **27.2.12479018** in the CI workflow.
- Java: **17** in the CI workflow.
- Rust toolchain: **1.99.1** (pinned in the root `rust-toolchain.toml`).
- Native build target: `aarch64-linux-android`.
- API endpoint: compiled into the native app through `SUKI_API_URL`.

The app needs the Suki Axum API to be running and reachable. The APK does not contain the backend or MariaDB.

## 2. Build machine requirements

Use a Linux or macOS computer for the Android build. Install:

1. Git.
2. Rust via rustup (run `cargo --version` or `rustc --version` from the repository to automatically install and select the pinned **1.99.1** toolchain from `rust-toolchain.toml`, then verify with `rustup show`).
3. JDK 17.
4. Android SDK Platform 35 and Android Build Tools 35.0.0.
5. Android NDK 27.2.12479018.
6. Android platform tools (for `adb`).
7. Dioxus CLI 0.7.10.

Set the Android SDK environment variables. Example for Linux (adjust the SDK path if yours differs):

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
```

Confirm the tools are available:

```sh
java -version
rustc --version
cargo --version
sdkmanager --list
adb version
```

Install the Dioxus CLI version used by this repository:

```sh
cargo install dioxus-cli --version 0.7.10 --locked
dx --version
```

Install the Android SDK components if they are not already installed:

```sh
sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
```

Accept the Android SDK licenses when prompted:

```sh
sdkmanager --licenses
```

Add the Rust Android target:

```sh
rustup target add aarch64-linux-android
```

## 3. Get the source code

```sh
git clone https://github.com/rjaysolamo/suki.git
cd suki
```

The root toolchain file asks rustup to select the pinned Rust version automatically. Check it:

```sh
rustup show
```

## 4. Configure the production API URL

The native app reads `SUKI_API_URL` at compile time. It must be the public HTTPS **origin** of the deployed Suki API, with no path.

Example:

```sh
export SUKI_API_URL="https://api.your-domain.com"
```

Do not use `http://localhost:8080` for a release APK. On a physical Android device, localhost points to the device itself, not your development computer. For local device testing, use your computer's LAN IP (setting `BIND_ADDR=<lan-ip>:8080` and `ALLOW_NON_LOOPBACK_BIND=true` on the local dev API) and ensure the API is reachable from the phone; the app enforces HTTPS except for localhost/loopback, so use a trusted HTTPS development endpoint for a real device.

Before building, verify the API health endpoint from a device-accessible network:

```sh
curl --fail "$SUKI_API_URL/api/health"
```

The API server must also have its production secrets, database, media storage, and allowed origins configured. See [backend setup](../crates/suki-backend/README.md) and [production deployment](PRODUCTION_DEPLOYMENT.md).

## 5. Validate the Rust mobile crate

From the repository root:

```sh
cargo fmt --all -- --check
cargo check --locked -p suki-mobile --target aarch64-linux-android --features mobile
```

If this fails, fix the Rust or Android toolchain error before attempting to package the APK.

## 6. Build the Android application

Run the commands from the mobile crate directory:

```sh
cd crates/suki-mobile
dx build --platform android --target aarch64-linux-android --features mobile --locked
```

This is the native Android build command used by the repository's GitHub Actions workflow. It is useful as a compile/build validation step. To create a distributable Android package, run the Dioxus bundle command as well:

```sh
dx bundle --platform android --release --features mobile --locked
```

If the installed CLI reports an unsupported option, run `dx bundle --help` for the exact flags supported by the installed 0.7.10 binary and keep the CLI version pinned; do not silently switch to a different Dioxus version.

## 7. Find and verify the APK

Dioxus/Gradle output directories can vary by CLI and build mode. Do not assume a fixed path; search the generated build tree:

```sh
cd ../..
find target -type f -name '*.apk' -print
```

A release APK is normally named something like `app-release.apk`; a debug build may be named `app-debug.apk`. Use the actual path printed by `find`.

Check the APK package metadata (if Android Build Tools are installed):

```sh
"$ANDROID_HOME/build-tools/35.0.0/aapt" dump badging /path/to/app-release.apk
```

Confirm that the package name is `ph.sukidavao.mobile` and that the minimum SDK is 28.

## 8. Install on an Android phone

Enable Developer options and USB debugging on the Android phone. Connect it to the build machine and confirm it is detected:

```sh
adb devices
```

Install the APK (replace the path with the one found above):

```sh
adb install -r /path/to/app-release.apk
```

Launch Suki from the phone. Check that it can reach the configured API, load the catalog, sign in, and complete the relevant customer/vendor/rider flows. Also test location permission and biometric/session behavior on a physical device; an emulator is not a substitute for device testing.

For a direct install without USB, copy the APK to the phone and open it. Android may ask you to allow installation from that file manager/browser. Only install APKs from a trusted build source.

## 9. APK signing and distribution

A locally generated release APK is not automatically a Play Store-ready release. Before distributing it:

- Sign the release with the project's protected Android release key.
- Keep the keystore and passwords out of Git, source code, logs, and CI artifacts.
- Back up the signing key securely. Losing it can prevent updates to an app already distributed under that signing identity.
- Verify the final APK signature with `apksigner verify --verbose --print-certs /path/to/app-release.apk`.
- Test the signed artifact on supported Android devices.
- For Google Play distribution, check the current Play Console requirements; Play distribution commonly uses an Android App Bundle (`.aab`) rather than a directly uploaded APK.

The current repository CI workflow builds the Android target with `dx build`; it does **not** currently create, sign, or publish an APK artifact. The backend release workflow publishes a Docker image only. Therefore, a successful GitHub Actions Android build is not proof that a signed installable APK has been produced.

## 10. Common problems

| Problem | What to check |
| --- | --- |
| `dx: command not found` | Install Dioxus CLI 0.7.10 and ensure Cargo's bin directory is on `PATH`. |
| Android SDK not found | Set `ANDROID_HOME` and `ANDROID_SDK_ROOT`; verify SDK Platform 35 is installed. |
| NDK not found | Set `NDK_HOME` to the installed `ndk/27.2.12479018` directory. |
| Java/Gradle failure | Use JDK 17 and check `java -version`. |
| Rust target missing | Run `rustup target add aarch64-linux-android`. |
| App opens but API calls fail | Rebuild with the correct HTTPS `SUKI_API_URL`; check DNS, TLS certificate, firewall, and API health from the phone's network. |
| App tries to connect to localhost | The native default is `http://localhost:8080`; set `SUKI_API_URL` before compiling the app. |
| Android install says incompatible | Check Android version (API 28+) and APK manifest metadata. |
| APK cannot update an installed copy | The APK may be signed with a different key; Android requires updates to use the same signing identity. |

## 11. What the current CI does

The workflow `.github/workflows/rust.yml` has an Android native job that:

1. Installs Java 17.
2. Installs Android command-line tools, SDK 35, Build Tools 35.0.0, and NDK 27.2.12479018.
3. Adds the `aarch64-linux-android` Rust target.
4. Installs Dioxus CLI 0.7.10.
5. Runs `dx build --platform android --target aarch64-linux-android --features mobile --locked`.

It currently validates that the native app builds, but does not upload an APK. A future CI enhancement can run the bundle command, verify the APK, and upload it as a workflow artifact. Signing and store publishing should be a separate protected release process.

---

**Quick command summary** (after installing the prerequisites and setting `SUKI_API_URL`):

```sh
rustup target add aarch64-linux-android
cargo install dioxus-cli --version 0.7.10 --locked
cd crates/suki-mobile
dx build --platform android --target aarch64-linux-android --features mobile --locked
dx bundle --platform android --release --features mobile --locked
cd ../..
find target -type f -name '*.apk' -print
adb install -r /path/to/the-found-app.apk
```
