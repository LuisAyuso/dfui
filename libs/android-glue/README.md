# dfui-android-glue

[![crates.io](https://img.shields.io/crates/v/dfui-android-glue.svg)](https://crates.io/crates/dfui-android-glue)
[![docs.rs](https://img.shields.io/docsrs/dfui-android-glue)](https://docs.rs/dfui-android-glue)
[![license](https://img.shields.io/crates/l/dfui-android-glue.svg)](https://github.com/LuisAyuso/dfui/blob/main/LICENSE)

Runs a [dfui](https://github.com/LuisAyuso/dfui) app as an Android
`NativeActivity`: the event loop, touch and keys, the soft keyboard through
a Java view with an `InputConnection` (embedded as dex, so apps need no Java
of their own), the system clipboard, system bar insets, and status bar
icons that follow the app's background. It drives dfui through `dfui::platform`.

```toml
[target.'cfg(target_os = "android")'.dependencies]
dfui-android-glue = "0.4"
```

```rust,ignore
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: dfui_android_glue::AndroidApp) {
    dfui_android_glue::run(MyApp::new(), app);
}
```

`run` returns when the activity is destroyed; if the process lives on,
Android calls `android_main` again for the next activity. `with_activity`
runs JNI calls with the activity from any thread, and `jni` is re-exported.
Building and running are in dfui's
[docs/android.md](https://github.com/LuisAyuso/dfui/blob/main/docs/android.md).

After changing `android/**/*.java`, rebuild `android/classes.dex` with
`./android-dex.sh`.
