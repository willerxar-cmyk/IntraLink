//! Safe JNI value conversion; never expose a private key or passphrase.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::Mutex,
};

use anyhow::{Result, bail, ensure};
use intralink_core::Role;
use intralink_vault::{Profile, Vault};
use jni::{
    JNIEnv,
    objects::{GlobalRef, JByteArray, JObject, JString},
    sys::{jboolean, jint, jlong, jstring},
};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::{
    enrollment,
    session::{self, Registry},
};

static SESSIONS: Registry = Registry::new();
static APPLICATION_CONTEXT: Mutex<Option<GlobalRef>> = Mutex::new(None);

fn role(value: jint) -> Result<Role> {
    match value {
        0 => Ok(Role::Controller),
        1 => Ok(Role::Host),
        _ => bail!("Choose BASE or CLIENT"),
    }
}

fn summary(profile: &Profile) -> Value {
    json!({
        "ok": true,
        "role": match profile.role() {
            Role::Controller => "BASE",
            Role::Host => "CLIENT",
            Role::Hybrid => "HYBRID",
        },
        "name": profile.device_name().unwrap_or("Local device"),
        "public_id": profile.public_id().to_string(),
        "peer_count": profile.peers().len(),
        "peers": profile.peers(),
    })
}

fn inputs(
    env: &mut JNIEnv,
    path: &JString,
    password: &JByteArray,
) -> Result<(String, Zeroizing<Vec<u8>>)> {
    let path: String = env.get_string(path)?.into();
    let len = env.get_array_length(password)?;
    ensure!(
        (12..=1024).contains(&len),
        "Use a passphrase of 12-1024 UTF-8 bytes"
    );
    Ok((path, Zeroizing::new(env.convert_byte_array(password)?)))
}

fn reply<'local>(
    env: &mut JNIEnv<'local>,
    operation: impl FnOnce(&mut JNIEnv<'local>) -> Result<Value>,
) -> jstring {
    let result = match catch_unwind(AssertUnwindSafe(|| operation(env))) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => json!({"ok": false, "error": error.to_string()}),
        Err(_) => json!({"ok": false, "error": "Local vault operation aborted"}),
    };
    env.new_string(result.to_string())
        .map(JString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_createProfile(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    selected: jint,
    name: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let name: String = env.get_string(&name)?.into();
        let profile = Profile::new_named(role(selected)?, &name)?;
        let vault = Vault::lock(Path::new(&path))?;
        vault.initialize(&profile, &password)?;
        Ok(summary(&profile))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_openProfile(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let vault = Vault::lock(Path::new(&path))?;
        Ok(summary(&vault.load(&password)?))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_changeRole(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    selected: jint,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let vault = Vault::lock(Path::new(&path))?;
        let profile = vault.load(&password)?;
        let impact = profile.role_change_impact(role(selected)?);
        vault.change_role(&password, impact)?;
        let mut result = summary(&vault.load(&password)?);
        result["revoked_grants"] = json!(impact.revoked_grants);
        Ok(result)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_renameDevice(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    name: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let name: String = env.get_string(&name)?.into();
        let vault = Vault::lock(Path::new(&path))?;
        vault.rename_device(&password, &name)?;
        Ok(summary(&vault.load(&password)?))
    })
}

// This is called with Android's applicationContext, not an Activity. The
// global reference keeps the object valid until the process exits. Serialize
// the one-time installation before any Iroh endpoint may be constructed.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_initializeNetwork(
    env: JNIEnv,
    _receiver: JObject,
    context: JObject,
) -> jboolean {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
        let mut stored = APPLICATION_CONTEXT
            .lock()
            .map_err(|_| anyhow::anyhow!("Network context unavailable"))?;
        if stored.is_none() {
            ensure!(!context.is_null(), "Missing Android application context");
            let vm = env.get_java_vm()?;
            let global = env.new_global_ref(context)?;
            // SAFETY: JavaVM is process-owned and the GlobalRef is retained in
            // this process-lifetime static. Installation is serialized once.
            unsafe {
                iroh::dns::install_android_jni_context(
                    vm.get_java_vm_pointer().cast(),
                    global.as_obj().as_raw().cast(),
                );
            }
            *stored = Some(global);
        }
        Ok(())
    }));
    u8::from(matches!(result, Ok(Ok(()))))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_pairDevice(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    request: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let request: String = env.get_string(&request)?.into();
        let profile = session::pair(Path::new(&path), &password, session::decode(&request)?)?;
        Ok(summary(&profile))
    })
}

/// Verify the signed pairing data for local review without opening a vault.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_inspectEnrollment(
    mut env: JNIEnv,
    _receiver: JObject,
    request: JString,
) -> jstring {
    reply(&mut env, |env| {
        let request: String = env.get_string(&request)?.into();
        enrollment::inspect(&enrollment::decode(&request)?, enrollment::now()?)
    })
}

/// Called only after the foreground UI reviews and approves the immutable request.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_commitEnrollment(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    request: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, secret) = inputs(env, &path, &password)?;
        env.set_byte_array_region(&password, 0, &vec![0i8; secret.len()])?;
        let request: String = env.get_string(&request)?.into();
        let (profile, data) = enrollment::commit(
            Path::new(&path),
            &secret,
            enrollment::decode(&request)?,
            enrollment::now()?,
            enrollment::now,
        )?;
        let mut value = summary(&profile);
        value["enrollment"] = data;
        Ok(value)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_revokeDevice(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    name: JString,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let (path, password) = inputs(env, &path, &password)?;
        let name: String = env.get_string(&name)?.into();
        let profile = session::revoke(Path::new(&path), &password, &name)?;
        Ok(summary(&profile))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_reserveProbe(
    _env: JNIEnv,
    _receiver: JObject,
) -> jlong {
    SESSIONS.reserve().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_cancelProbe(
    _env: JNIEnv,
    _receiver: JObject,
    id: jlong,
) {
    SESSIONS.cancel(id);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_runProbe(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    request: JString,
    id: jlong,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let lease = SESSIONS.claim(id)?;
        ensure!(
            APPLICATION_CONTEXT
                .lock()
                .map_err(|_| anyhow::anyhow!("Network context unavailable"))?
                .is_some(),
            "Android network context was not initialized"
        );
        let (path, password) = inputs(env, &path, &password)?;
        let request: String = env.get_string(&request)?.into();
        let (profile, elapsed_ms) = session::run(
            lease,
            Path::new(&path),
            password,
            session::decode(&request)?,
        )?;
        let mut result = summary(&profile);
        result["probe_elapsed_ms"] = json!(elapsed_ms);
        Ok(result)
    })
}

/// Explicit opt-in instrumentation build only. This symbol is forbidden in
/// normal distribution candidates. No real screen or input is accessed.
#[cfg(feature = "lan-fixture")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeFixtureBridge_runMediaFixture(
    mut env: JNIEnv,
    _receiver: JObject,
    path: JString,
    request: JString,
    id: jlong,
    password: JByteArray,
) -> jstring {
    reply(&mut env, |env| {
        let lease = SESSIONS.claim(id)?;
        ensure!(
            APPLICATION_CONTEXT
                .lock()
                .map_err(|_| anyhow::anyhow!("Network context unavailable"))?
                .is_some(),
            "Android network context was not initialized"
        );
        let (path, password) = inputs(env, &path, &password)?;
        let request: String = env.get_string(&request)?.into();
        let (profile, elapsed_ms, stats) = session::run_media_fixture(
            lease,
            Path::new(&path),
            password,
            session::decode(&request)?,
        )?;
        let mut result = summary(&profile);
        result["probe_elapsed_ms"] = json!(elapsed_ms);
        result["frames"] = json!(stats.frames);
        result["media_bytes"] = json!(stats.media_bytes);
        Ok(result)
    })
}

/// A normal foreground-only screen worker, called after explicit local peer
/// review and the Android MediaProjection consent result. No input authority.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_runScreen<'local>(
    mut env: JNIEnv<'local>,
    _receiver: JObject<'local>,
    path: JString<'local>,
    request: JString<'local>,
    id: jlong,
    password: JByteArray<'local>,
    source: JObject<'local>,
) -> jstring {
    reply(&mut env, |env| {
        let lease = SESSIONS.claim(id)?;
        ensure!(
            APPLICATION_CONTEXT
                .lock()
                .map_err(|_| anyhow::anyhow!("Network context unavailable"))?
                .is_some(),
            "Android network context was not initialized"
        );
        let (path, secret) = inputs(env, &path, &password)?;
        env.set_byte_array_region(&password, 0, &vec![0i8; secret.len()])?;
        let password = secret;
        let request: String = env.get_string(&request)?.into();
        let mut source = crate::portable_bridge::Source::new(env, source);
        let (profile, elapsed_ms, stats) = session::run_screen(
            lease,
            Path::new(&path),
            password,
            session::decode(&request)?,
            |config, pressure, buffer| source.capture(config, pressure, buffer),
        )?;
        let mut result = summary(&profile);
        result["screen_elapsed_ms"] = json!(elapsed_ms);
        result["frames"] = json!(stats.frames);
        result["repeats"] = json!(stats.repeats);
        result["no_updates"] = json!(stats.no_updates);
        result["media_bytes"] = json!(stats.media_bytes);
        Ok(result)
    })
}

/// Local app canvas input only, after independent foreground approval.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_runInput<'local>(
    mut env: JNIEnv<'local>,
    _receiver: JObject<'local>,
    path: JString<'local>,
    request: JString<'local>,
    id: jlong,
    password: JByteArray<'local>,
    target: JObject<'local>,
) -> jstring {
    reply(&mut env, |env| {
        let lease = SESSIONS.claim(id)?;
        ensure!(
            APPLICATION_CONTEXT
                .lock()
                .map_err(|_| anyhow::anyhow!("Network context unavailable"))?
                .is_some(),
            "Android network context was not initialized"
        );
        let (path, secret) = inputs(env, &path, &password)?;
        env.set_byte_array_region(&password, 0, &vec![0i8; secret.len()])?;
        let request: String = env.get_string(&request)?.into();
        let count = session::run_input(
            lease,
            Path::new(&path),
            secret,
            session::decode(&request)?,
            |notice| input_notice(env, &target, notice),
        )?;
        Ok(json!({"ok": true, "input_records": count}))
    })
}

fn input_notice(
    env: &mut JNIEnv<'_>,
    target: &JObject<'_>,
    notice: session::InputNotice,
) -> Result<()> {
    use jni::objects::JValue;
    let result = (|| {
        let session::InputNotice::Record(record) = notice else {
            ensure!(
                env.call_method(target, "markListening", "()Z", &[])?.z()?,
                "Foreground input target canceled before listening"
            );
            return Ok(());
        };
        let bytes = record.encode()?;
        let accepted = env
            .call_method(
                target,
                "acceptRecord",
                "(IIIII)Z",
                &[
                    JValue::Int(record.sequence as i32),
                    JValue::Int(i32::from(bytes[4])),
                    JValue::Int(i32::from(bytes[5])),
                    JValue::Int(i32::from(u16::from_be_bytes([bytes[6], bytes[7]]))),
                    JValue::Int(i32::from(u16::from_be_bytes([bytes[8], bytes[9]]))),
                ],
            )?
            .z()?;
        ensure!(accepted, "Foreground input target rejected event");
        Ok(())
    })();
    if env.exception_check()? {
        env.exception_clear()?;
        bail!("Local input callback failed");
    }
    result
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_reserveSharedApp(
    _env: JNIEnv,
    _receiver: JObject,
) -> jlong {
    SESSIONS.reserve_shared().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_cancelSharedLane(
    _env: JNIEnv,
    _receiver: JObject,
    id: jlong,
    lane: jint,
) {
    match lane {
        1 => SESSIONS.cancel_lane(id, session::AppLane::Screen),
        2 => SESSIONS.cancel_lane(id, session::AppLane::Canvas),
        _ => {}
    }
}

/// A worker's normal lane failure is independent. Unexpected JNI setup,
/// cleanup or panic must revoke the whole group so the outer Java owner
/// can promptly release any resource whose callback could not run.
fn owned_shared_callback<T>(id: jlong, operation: impl FnOnce() -> Result<Result<T>>) -> Result<T> {
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            SESSIONS.cancel(id);
            Err(error)
        }
        Err(_) => {
            SESSIONS.cancel(id);
            bail!("Local shared app owner aborted")
        }
    }
}

/// Explicit dual local approval only. Both callbacks have their own
/// attached JNI thread and exclusive local lane ownership.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_intralink_android_NativeBridge_runSharedApp<'local>(
    mut env: JNIEnv<'local>,
    _receiver: JObject<'local>,
    path: JString<'local>,
    request: JString<'local>,
    id: jlong,
    password: JByteArray<'local>,
    source: JObject<'local>,
    target: JObject<'local>,
) -> jstring {
    use jni::objects::JValue;
    use std::sync::Arc;
    reply(&mut env, |env| {
        let lease = SESSIONS.claim_shared(id)?;
        ensure!(
            APPLICATION_CONTEXT
                .lock()
                .map_err(|_| anyhow::anyhow!("Network context unavailable"))?
                .is_some(),
            "Android network context was not initialized"
        );
        let (path, secret) = inputs(env, &path, &password)?;
        env.set_byte_array_region(&password, 0, &vec![0i8; secret.len()])?;
        let request: String = env.get_string(&request)?.into();
        let vm = Arc::new(env.get_java_vm()?);
        let screen_vm = vm.clone();
        let source = env.new_global_ref(source)?;
        let target = env.new_global_ref(target)?;
        let outcome = session::run_shared(
            lease,
            Path::new(&path),
            secret,
            session::decode(&request)?,
            move |lane| {
                owned_shared_callback(id, || {
                    let mut env = screen_vm.attach_current_thread()?;
                    let object = env.new_local_ref(source.as_obj())?;
                    let result = {
                        let mut adapter = crate::portable_bridge::Source::new(&mut env, object);
                        lane.run(|config, pressure, buffer| {
                            adapter.capture(config, pressure, buffer)
                        })
                    };
                    let stats = result.as_ref().ok();
                    let finish = env.call_method(
                        source.as_obj(),
                        "finishSharedScreen",
                        "(ZJJ)Z",
                        &[
                            JValue::Bool(u8::from(result.is_ok())),
                            JValue::Long(stats.map_or(0, |s| s.frames as i64)),
                            JValue::Long(stats.map_or(0, |s| s.media_bytes as i64)),
                        ],
                    );
                    if env.exception_check()? {
                        env.exception_clear()?;
                        bail!("Local screen cleanup failed");
                    }
                    ensure!(finish?.z()?, "Local screen resource cleanup failed");
                    Ok(result)
                })
            },
            move |lane| {
                owned_shared_callback(id, || {
                    let mut env = vm.attach_current_thread()?;
                    let result = lane.run(|notice| input_notice(&mut env, target.as_obj(), notice));
                    let finish = env.call_method(
                        target.as_obj(),
                        "finishSharedCanvas",
                        "(Z)V",
                        &[JValue::Bool(u8::from(result.is_ok()))],
                    );
                    if env.exception_check()? {
                        env.exception_clear()?;
                        bail!("Local canvas cleanup failed");
                    }
                    finish?;
                    Ok(result)
                })
            },
        )?;
        Ok(json!({
            "ok": outcome.screen.is_ok() && outcome.canvas.is_ok(),
            "screen_ok": outcome.screen.is_ok(),
            "canvas_ok": outcome.canvas.is_ok(),
            "frames": outcome.screen.as_ref().map_or(0, |s| s.frames),
            "media_bytes": outcome.screen.as_ref().map_or(0, |s| s.media_bytes),
            "input_records": outcome.canvas.unwrap_or(0),
        }))
    })
}
