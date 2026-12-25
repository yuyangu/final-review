//! 本机凭据保险箱：
//! Windows 使用 DPAPI（当前用户）；Android 使用 Android Keystore（由 Kotlin SecretBox 提供）；
//! 其他平台使用独立随机密钥 + AES-256-GCM。密钥不进入源码与备份。
use std::fs;
use std::path::{Path, PathBuf};

use crate::storage::atomic_write_bytes;

fn safe_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
}

pub fn secret_path(data_dir: &Path, key: &str) -> PathBuf {
    data_dir
        .join("secrets")
        .join(format!("{}.bin", safe_key(key)))
}

pub fn secret_save(data_dir: &Path, key: &str, bytes: &[u8]) -> Result<(), String> {
    let path = secret_path(data_dir, key);
    let blob = protect(data_dir, &safe_key(key), bytes)?;
    atomic_write_bytes(&path, &blob)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn secret_load(data_dir: &Path, key: &str) -> Result<Option<Vec<u8>>, String> {
    let path = secret_path(data_dir, key);
    if !path.is_file() {
        return Ok(None);
    }
    let blob = fs::read(&path).map_err(|e| format!("读取本机凭据失败: {e}"))?;
    unprotect(data_dir, &safe_key(key), &blob).map(Some)
}

pub fn secret_delete(data_dir: &Path, key: &str) -> Result<(), String> {
    let path = secret_path(data_dir, key);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除本机凭据失败: {e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn dpapi_protect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows_sys::Win32::Foundation::LocalFree;
    let mut input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &mut input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    };
    if ok == 0 {
        return Err(format!(
            "DPAPI 加密失败: {}",
            std::io::Error::last_os_error()
        ));
    }
    let result = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe {
        LocalFree(out.pbData as _);
    }
    Ok(result)
}

#[cfg(windows)]
pub(crate) fn dpapi_unprotect(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows_sys::Win32::Foundation::LocalFree;
    let mut input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &mut input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    };
    if ok == 0 {
        return Err(format!(
            "DPAPI 解密失败: {}",
            std::io::Error::last_os_error()
        ));
    }
    let result = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe {
        LocalFree(out.pbData as _);
    }
    Ok(result)
}

#[cfg(windows)]
fn protect(_data_dir: &Path, _key: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    dpapi_protect(bytes)
}

#[cfg(windows)]
fn unprotect(_data_dir: &Path, _key: &str, blob: &[u8]) -> Result<Vec<u8>, String> {
    dpapi_unprotect(blob)
}

#[cfg(target_os = "android")]
fn protect(_data_dir: &Path, key: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    android_secret_box(key, bytes, true)
}

#[cfg(target_os = "android")]
fn unprotect(_data_dir: &Path, key: &str, blob: &[u8]) -> Result<Vec<u8>, String> {
    android_secret_box(key, blob, false)
}

#[cfg(target_os = "android")]
fn android_secret_box(key: &str, bytes: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use jni::objects::{JByteArray, JObject, JValue};
    use jni::JavaVM;
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("获取 Android JavaVM 失败: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("附加 Android 线程失败: {e}"))?;
    let class = env
        .find_class("com/xiaobu/finalreview/SecretBox")
        .map_err(|e| format!("查找 SecretBox 失败: {e}"))?;
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };
    let jkey = env
        .new_string(key)
        .map_err(|e| format!("创建 key 失败: {e}"))?;
    let jdata = env
        .byte_array_from_slice(bytes)
        .map_err(|e| format!("创建 byte array 失败: {e}"))?;
    let method = if encrypt { "encrypt" } else { "decrypt" };
    let sig = "(Landroid/content/Context;Ljava/lang/String;[B)[B";
    let res = env
        .call_static_method(
            class,
            method,
            sig,
            &[
                JValue::Object(&context),
                JValue::Object(&jkey),
                JValue::Object(&jdata),
            ],
        )
        .map_err(|e| format!("Android Keystore {method} 失败: {e}"))?;
    let obj = res
        .l()
        .map_err(|e| format!("Android Keystore 返回值错误: {e}"))?;
    let arr = JByteArray::from(obj);
    env.convert_byte_array(&arr)
        .map_err(|e| format!("Android Keystore 转换结果失败: {e}"))
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn protect(data_dir: &Path, _key: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    use rand::rngs::OsRng;
    use rand::RngCore;
    let key = local_master_key(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), bytes)
        .map_err(|e| format!("凭据加密失败: {e}"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&encrypted);
    Ok(out)
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn unprotect(data_dir: &Path, _key: &str, blob: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    if blob.len() < 13 {
        return Err("凭据文件损坏".into());
    }
    let key = local_master_key(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    cipher
        .decrypt(Nonce::from_slice(&blob[..12]), &blob[12..])
        .map_err(|_| "凭据解密失败".into())
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn local_master_key(data_dir: &Path) -> Result<[u8; 32], String> {
    use rand::rngs::OsRng;
    use rand::RngCore;
    let dir = data_dir.join("secrets");
    fs::create_dir_all(&dir).map_err(|e| format!("创建密钥目录失败: {e}"))?;
    let path = dir.join(".master.key");
    if let Ok(bytes) = fs::read(&path) {
        if bytes.len() == 32 {
            let mut k = [0u8; 32];
            k.copy_from_slice(&bytes);
            return Ok(k);
        }
    }
    let mut k = [0u8; 32];
    OsRng.fill_bytes(&mut k);
    fs::write(&path, k).map_err(|e| format!("写密钥失败: {e}"))?;
    Ok(k)
}

pub fn migrate_old_credentials(
    data_dir: &Path,
    old_credentials_path: &Path,
) -> Result<bool, String> {
    if !old_credentials_path.is_file() {
        return Ok(false);
    }
    if secret_load(data_dir, "shuyuan_credentials")?.is_some() {
        return Ok(false);
    }
    let text = fs::read_to_string(old_credentials_path)
        .map_err(|e| format!("读取旧凭据失败: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let scheme = v.get("scheme").and_then(|x| x.as_str()).unwrap_or("");
    let blob_b64 = v.get("blob").and_then(|x| x.as_str()).unwrap_or("");
    use base64::Engine;
    let blob = base64::engine::general_purpose::STANDARD
        .decode(blob_b64)
        .map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        if scheme == "dpapi" {
            let raw = dpapi_unprotect(&blob)?;
            let text = String::from_utf8(raw).map_err(|e| e.to_string())?;
            let cred: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if cred.get("userName").and_then(|x| x.as_str()).unwrap_or("").is_empty()
                || cred.get("password").and_then(|x| x.as_str()).unwrap_or("").is_empty()
            {
                return Ok(false);
            }
            secret_save(data_dir, "shuyuan_credentials", text.as_bytes())?;
            return Ok(true);
        }
    }
    Ok(false)
}
