//! The system clipboard, through `ClipboardManager`.

use jni::errors::Result;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

use crate::with_activity;

/// The clipboard's first item as text, if it has one.
pub(crate) fn get(app: &AndroidApp) -> Option<String> {
    with_activity(app, read)
        .inspect_err(|e| log::warn!("reading the clipboard failed: {e}"))
        .ok()
        .flatten()
}

/// Whether something is there, without reading it: Android 12 tells the user
/// each time an app does.
pub(crate) fn has_text(app: &AndroidApp) -> bool {
    with_activity(app, filled)
        .inspect_err(|e| log::warn!("asking the clipboard failed: {e}"))
        .unwrap_or(true)
}

fn filled(env: &mut Env, activity: &JObject) -> Result<bool> {
    let name = env.new_string("clipboard")?;
    let cm = env
        .call_method(
            activity,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    env.call_method(&cm, jni_str!("hasPrimaryClip"), jni_sig!("()Z"), &[])?
        .z()
}

pub(crate) fn set(app: &AndroidApp, text: &str) {
    if let Err(e) = with_activity(app, |env, activity| write(env, activity, text)) {
        log::warn!("writing the clipboard failed: {e}");
    }
}

fn read(env: &mut Env, activity: &JObject) -> Result<Option<String>> {
    let name = env.new_string("clipboard")?;
    let cm = env
        .call_method(
            activity,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    let clip = env
        .call_method(
            &cm,
            jni_str!("getPrimaryClip"),
            jni_sig!("()Landroid/content/ClipData;"),
            &[],
        )?
        .l()?;
    if clip.is_null() {
        return Ok(None);
    }
    let n = env
        .call_method(&clip, jni_str!("getItemCount"), jni_sig!("()I"), &[])?
        .i()?;
    if n == 0 {
        return Ok(None);
    }
    let item = env
        .call_method(
            &clip,
            jni_str!("getItemAt"),
            jni_sig!("(I)Landroid/content/ClipData$Item;"),
            &[JValue::Int(0)],
        )?
        .l()?;
    // Text as the user would paste it, also from a URI or an intent.
    let text = env
        .call_method(
            &item,
            jni_str!("coerceToText"),
            jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
            &[JValue::Object(activity)],
        )?
        .l()?;
    if text.is_null() {
        return Ok(None);
    }
    let s = env
        .call_method(
            &text,
            jni_str!("toString"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let s = env.cast_local::<JString>(s)?;
    Ok(Some(s.try_to_string(env)?))
}

fn write(env: &mut Env, activity: &JObject, text: &str) -> Result<()> {
    let name = env.new_string("clipboard")?;
    let cm = env
        .call_method(
            activity,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    let (label, s) = (env.new_string("text")?, env.new_string(text)?);
    let clip = env
        .call_static_method(
            jni_str!("android/content/ClipData"),
            jni_str!("newPlainText"),
            jni_sig!(
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
            ),
            &[JValue::Object(&label), JValue::Object(&s)],
        )?
        .l()?;
    env.call_method(
        &cm,
        jni_str!("setPrimaryClip"),
        jni_sig!("(Landroid/content/ClipData;)V"),
        &[JValue::Object(&clip)],
    )?;
    Ok(())
}
