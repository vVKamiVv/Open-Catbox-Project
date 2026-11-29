//! The game as an Android native library: Android's NativeActivity loads `libshin_android.so` and calls
//! `android_main`, which starts the game (`shin::android`). Empty on other systems. Built with
//! `android/build-apk.ps1`.

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    shin::android::main(app);
}
