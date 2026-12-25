#![cfg_attr(not(target_os = "android"), allow(dead_code))]
#[cfg(target_os = "android")]
use std::path::Path;

#[cfg(target_os = "android")]
fn call_platform(method: &str, arg: &str) -> Result<(), String> {
    use jni::objects::{JObject, JValue};
    use jni::JavaVM;
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("获取 Android JavaVM 失败: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("附加 Android 线程失败: {e}"))?;
    let class = env
        .find_class("com/xiaobu/finalreview/Platform")
        .map_err(|e| format!("查找 Platform 失败: {e}"))?;
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };
    let jarg = env
        .new_string(arg)
        .map_err(|e| format!("创建字符串失败: {e}"))?;
    env.call_static_method(
        class,
        method,
        "(Landroid/content/Context;Ljava/lang/String;)V",
        &[JValue::Object(&context), JValue::Object(&jarg)],
    )
    .map_err(|e| format!("调用 Android {method} 失败: {e}"))?;
    Ok(())
}

#[cfg(target_os = "android")]
pub fn android_open_url(url: &str) -> Result<(), String> {
    call_platform("openUrl", url)
}

#[cfg(target_os = "android")]
pub fn android_open_file(path: &Path) -> Result<(), String> {
    call_platform("installApk", &path.display().to_string())
}
