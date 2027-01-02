//! JNI bridge to the Java helpers (`RingtoneBridge`, `PlatformBridge`):
//! audio picker/preview, backup file dialogs, Telegram test and widget refresh.

#![allow(unsafe_code)]

use std::sync::Mutex;

use cpui::AndroidApp;
use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

pub(crate) fn init(app: AndroidApp) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(app);
}

fn with_activity<T>(
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let app = APP.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    // SAFETY: the VM pointer is valid for the life of the process.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| {
        env.with_local_frame(8, |env| {
            // SAFETY: a global reference held by android-activity; `JObject` keeps it.
            let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
            f(env, &activity)
        })
    });
    result.ok()
}

fn call_ringtone(name: &str) -> bool {
    match name {
        "pickAudio" => with_activity(|env, activity| {
            env.call_static_method(
                jni_str!("dev/rustmarket/RingtoneBridge"),
                jni_str!("pickAudio"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
        .is_some(),
        "preview" => with_activity(|env, activity| {
            env.call_static_method(
                jni_str!("dev/rustmarket/RingtoneBridge"),
                jni_str!("preview"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
        .is_some(),
        "stop" => with_activity(|env, activity| {
            env.call_static_method(
                jni_str!("dev/rustmarket/RingtoneBridge"),
                jni_str!("stop"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
        .is_some(),
        "ensureWaveform" => with_activity(|env, activity| {
            env.call_static_method(
                jni_str!("dev/rustmarket/RingtoneBridge"),
                jni_str!("ensureWaveform"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
        .is_some(),
        _ => false,
    }
}

/// Opens the system audio picker; the result arrives in `MainActivity.onActivityResult`.
pub fn pick_audio() -> bool {
    call_ringtone("pickAudio")
}

/// Plays the currently configured alert ringtone once as a preview.
pub fn preview_ringtone() -> bool {
    call_ringtone("preview")
}

/// Stops any ringtone or preview currently playing.
pub fn stop_ringtone() -> bool {
    call_ringtone("stop")
}

/// Asks Java to decode waveform peaks for an already-attached track missing them.
pub fn ensure_waveform() -> bool {
    call_ringtone("ensureWaveform")
}

/// Opens the Android "create document" picker; Java holds `json` until a destination is chosen.
pub fn export_backup(json: &str) -> bool {
    with_activity(|env, activity| {
        let payload = env.new_string(json)?;
        env.call_static_method(
            jni_str!("dev/rustmarket/PlatformBridge"),
            jni_str!("exportBackup"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(activity), JValue::Object(&payload)],
        )?;
        Ok(())
    })
    .is_some()
}

/// Opens the Android "open document" picker; Java copies the chosen file to `import-pending.json`.
pub fn import_backup() -> bool {
    with_activity(|env, activity| {
        env.call_static_method(
            jni_str!("dev/rustmarket/PlatformBridge"),
            jni_str!("importBackup"),
            jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(activity)],
        )?;
        Ok(())
    })
    .is_some()
}

/// Asks Java to send a Telegram test message in the background; result lands in
/// `telegram-test.json`.
pub fn test_telegram(token: &str, chat_id: &str) -> bool {
    with_activity(|env, activity| {
        let token_ref = env.new_string(token)?;
        let chat_ref = env.new_string(chat_id)?;
        env.call_static_method(
            jni_str!("dev/rustmarket/PlatformBridge"),
            jni_str!("testTelegram"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;)V"),
            &[
                JValue::Object(activity),
                JValue::Object(&token_ref),
                JValue::Object(&chat_ref),
            ],
        )?;
        Ok(())
    })
    .is_some()
}

/// Re-renders every home-screen widget from `widget.json`.
pub fn refresh_widgets() -> bool {
    with_activity(|env, activity| {
        env.call_static_method(
            jni_str!("dev/rustmarket/PlatformBridge"),
            jni_str!("refreshWidgets"),
            jni_sig!("(Landroid/app/Activity;)V"),
            &[JValue::Object(activity)],
        )?;
        Ok(())
    })
    .is_some()
}
