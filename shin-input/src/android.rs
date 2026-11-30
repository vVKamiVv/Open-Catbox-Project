//! Android controllers: which maker's buttons they have, for the prompts, from Android's `InputDevice` (its name,
//! vendor and product ids), asked through Java once per device.

use std::collections::HashMap;

use jni::{JavaVM, objects::JValue};

use crate::inputs::GamepadFamily;

/// The family of the device with Android's id `id`
pub fn family(cache: &mut HashMap<i32, GamepadFamily>, id: i32) -> GamepadFamily {
    *cache.entry(id).or_insert_with(|| {
        let family = query(id).unwrap_or_default();
        tracing::info!("Controller {id}: {family:?} prompts");
        family
    })
}

fn query(id: i32) -> Option<GamepadFamily> {
    let ctx = ndk_context::android_context();
    // SAFETY: android-activity sets the context to the app's JavaVM, which lives as long as the app
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let result = (|| -> jni::errors::Result<Option<GamepadFamily>> {
        let device = env
            .call_static_method(
                "android/view/InputDevice",
                "getDevice",
                "(I)Landroid/view/InputDevice;",
                &[JValue::Int(id)],
            )?
            .l()?;
        if device.is_null() {
            return Ok(None);
        }
        let name = env
            .call_method(&device, "getName", "()Ljava/lang/String;", &[])?
            .l()?;
        let name = if name.is_null() {
            String::new()
        } else {
            env.get_string(&name.into())?.into()
        };
        let vendor = env.call_method(&device, "getVendorId", "()I", &[])?.i()?;
        let product = env.call_method(&device, "getProductId", "()I", &[])?.i()?;
        tracing::info!("Controller {id}: {name:?}, vendor {vendor:04x}, product {product:04x}");
        Ok(Some(GamepadFamily::detect(
            &name,
            Some(vendor as u16),
            Some(product as u16),
        )))
    })();
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.ok().flatten()
}
