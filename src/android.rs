//! JNI bridge to `dev.rustmarket.RingtoneBridge` (audio picker and ringtone preview).

#![allow(unsafe_code)]

use std::sync::OnceLock;

use cpui::AndroidApp;
use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

static APP: OnceLock<AndroidApp> = OnceLock::new();

pub(crate) fn init(app: AndroidApp) {
    let _ = APP.set(app);
}

fn with_activity<T>(
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let app = APP.get()?;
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

fn call_bridge(name: &str) -> bool {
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
    call_bridge("pickAudio")
}

/// Plays the currently configured alert ringtone once as a preview.
pub fn preview_ringtone() -> bool {
    call_bridge("preview")
}

/// Stops any ringtone or preview currently playing.
pub fn stop_ringtone() -> bool {
    call_bridge("stop")
}

/// Asks Java to decode waveform peaks for an already-attached track missing them.
pub fn ensure_waveform() -> bool {
    call_bridge("ensureWaveform")
}
