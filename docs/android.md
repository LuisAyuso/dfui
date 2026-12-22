# Android

Apps and examples are NativeActivity apps built with `cargo-apk`, aarch64
only, min SDK 26, target SDK 35.

## Setup

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
# Android SDK with platform-tools, build-tools, platform android-35 and an NDK
export ANDROID_HOME=/opt/android-sdk
export NDK_HOME=$ANDROID_HOME/ndk/<version>
# Release builds need a keystore; the debug one is fine for development.
export CARGO_APK_RELEASE_KEYSTORE=$HOME/.android/debug.keystore
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android
```

`cargo-apk` is capped at platform 35, so `android-35` must be installed even
if newer platforms are present.

## The demo

Run on a device (USB debugging on, visible in `adb devices`):

```sh
cargo apk run -p dfui-demo --lib --release
adb logcat | grep -E 'dfui|fps'   # logs; frame stats every 2 s
```

`--lib` is needed because the demo crate also has a desktop binary, which
makes `cargo-apk` panic ("Bin is not compatible with Cdylib") after building.
The APK lands in `target/release/apk/dfui-demo.apk`; `cargo apk build`
instead of `run` only builds it. For real distribution, point the keystore
variables at a release keystore. Frame stats (`fps … cpu … gpu …`) are how the
baselines in `TODO.md` are measured; `scripts/android-bench.sh` runs the
benches on the phone.

On an x86_64 emulator, build for it rather than arm64, or the app crashes
when you type in a text field:

```sh
rustup target add x86_64-linux-android
cargo apk build -p dfui-demo --lib --release --target x86_64-linux-android
adb install -r target/release/apk/dfui-demo.apk
```

## The map and video examples

Each embeds its data at build time:

```sh
DFUI_MAP_OSM=/path/to/amsterdam.json cargo apk run -p dfui-map \
    --example osm_android --release
DFUI_MEDIA_CLIP=movie.mp4 cargo apk run -p dfui-media --example play_android
```

Map tiles stream in over the first frames rather than all in the first one.
The clip must be fragmented MP4, as dfui-media's README says.

## In an app

The app depends on `dfui-android-glue` for Android
(`[target.'cfg(target_os = "android")'.dependencies]`), and `android_main`
calls `dfui_android_glue::run`, which returns when the activity is destroyed. If the process lives on (a service, a download),
Android calls `android_main` again for the next activity, and it can run
again. `eprintln!` output is lost on Android, so log with `log` and
`android_logger` (see `android_main` in `demo/src/lib.rs`) and read the logs
with `adb logcat`. `dfui_android_glue::with_activity` runs JNI calls with the
activity from any thread.

An app that uses the network declares it in its `Cargo.toml`:

```toml
[[package.metadata.android.uses_permission]]
name = "android.permission.INTERNET"
```

A launcher icon is an adaptive icon in Android resources, which cargo-apk
packs with `resources = "res"` under `[package.metadata.android]` and
`icon = "@mipmap/ic_launcher"` under `[package.metadata.android.application]`:

- `res/mipmap-anydpi-v26/ic_launcher.xml`: an `<adaptive-icon>` with a
  `<background android:drawable="@color/ic_launcher_bg"/>` and a
  `<foreground android:drawable="@drawable/ic_launcher_fg"/>`.
- `res/values/colors.xml`: the `ic_launcher_bg` color.
- `res/drawable-xxxhdpi/ic_launcher_fg.png`: the foreground, 432×432 px for
  the 108 dp canvas, e.g. `rsvg-convert -w 432 -h 432 icon.svg`.

The launcher crops the icon to its own shape (a circle on Pixels), so keep
what matters inside the middle 66 dp. busapp and meteo ship one each.
