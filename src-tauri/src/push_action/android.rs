//! The JNI entry `com.atai.arlesh.PushNative.act` calls. It runs on a worker's thread, in a
//! process that may hold no activity.

use std::path::Path;

use jni::{
    objects::{JObject, JString},
    sys::jstring,
    JNIEnv,
};

use super::{send_blocking, Limits};

/// `PushNative.act(dataDir, press)`: sends the press and returns the answer as JSON, or null when
/// the strings could not cross.
#[no_mangle]
pub extern "system" fn Java_com_atai_arlesh_PushNative_act<'local>(
    mut env: JNIEnv<'local>,
    _object: JObject<'local>,
    data_dir: JString<'local>,
    press: JString<'local>,
) -> jstring {
    let Ok(data_dir) = env.get_string(&data_dir).map(String::from) else {
        return std::ptr::null_mut();
    };
    let Ok(press) = env.get_string(&press).map(String::from) else {
        return std::ptr::null_mut();
    };
    let answer = send_blocking(Path::new(&data_dir), &press, Limits::default());
    env.new_string(answer)
        .map(|answer| answer.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}
