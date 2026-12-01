//! Android: the launcher's home (the app's external files folder, where the game reads its data) and starting the
//! game's activity (`GameActivity.kt`, in the same app), both through Java.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use jni::objects::{JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};

/// Runs `f` with the app's Context on this thread
fn with_context<R>(
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>,
) -> Result<R, String> {
    let ctx = ndk_context::android_context();
    // SAFETY: Tauri (tao) sets the Android context to the app's JavaVM and Context, which live as long as the app
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };
    let result = f(&mut env, &context);
    if result.is_err() {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(|e| e.to_string())
}

/// The game's process (`:game`, see `AndroidManifest.xml`) is alive, in front or in the background: it would write
/// its own save back over a restored or imported one. It ends with the game (Exit, or Android closing it).
pub fn game_running() -> bool {
    with_context(|env, context| {
        let service = env.new_string("activity")?;
        let manager = env
            .call_method(
                context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&service)],
            )?
            .l()?;
        // only this app's own processes are listed
        let processes = env
            .call_method(
                &manager,
                "getRunningAppProcesses",
                "()Ljava/util/List;",
                &[],
            )?
            .l()?;
        if processes.is_null() {
            return Ok(false);
        }
        let count = env.call_method(&processes, "size", "()I", &[])?.i()?;
        for i in 0..count {
            let info = env
                .call_method(
                    &processes,
                    "get",
                    "(I)Ljava/lang/Object;",
                    &[JValue::Int(i)],
                )?
                .l()?;
            let name = JString::from(
                env.get_field(&info, "processName", "Ljava/lang/String;")?
                    .l()?,
            );
            let name: String = env.get_string(&name)?.into();
            if name.ends_with(":game") {
                return Ok(true);
            }
        }
        Ok(false)
    })
    .unwrap_or(false)
}

/// `getExternalFilesDir(null)`: `/sdcard/Android/data/<package>/files` (for the phone's main user)
pub fn files_dir() -> PathBuf {
    with_context(|env, context| {
        let dir = env
            .call_method(
                context,
                "getExternalFilesDir",
                "(Ljava/lang/String;)Ljava/io/File;",
                &[JValue::Object(&JObject::null())],
            )?
            .l()?;
        let path = env
            .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(String::from(env.get_string(&path.into())?))
    })
    .map(PathBuf::from)
    .expect("Android gave no external files folder")
}

/// Opens a file the player picked (a `content://` link from Android's file picker) and gives a path to it, which the
/// setup, the save manager and the mods read or write as any file: a link named as the file (mods take their name
/// from it), in the app's cache, to the open file (`/proc/self/fd/<n>`). `write` opens it to be replaced.
// shortcut: the file stays open until the launcher closes (a few per session); close them when a command is done
// with its file if a session ever opens many
pub fn content_path(uri: &str, write: bool) -> Result<PathBuf, String> {
    let (fd, name, cache) = with_context(|env, context| {
        let resolver = env
            .call_method(
                context,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let uri = env.new_string(uri)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&uri)],
            )?
            .l()?;
        let mode = env.new_string(if write { "rwt" } else { "r" })?;
        let pfd = env
            .call_method(
                &resolver,
                "openFileDescriptor",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;",
                &[JValue::Object(&uri), JValue::Object(&mode)],
            )?
            .l()?;
        let fd = env.call_method(&pfd, "detachFd", "()I", &[])?.i()?;

        // the file's name, as the picker showed it (OpenableColumns.DISPLAY_NAME)
        let cursor = env
            .call_method(
                &resolver,
                "query",
                "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                &[
                    JValue::Object(&uri),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                ],
            )?
            .l()?;
        let mut name = None;
        if !cursor.is_null() {
            if env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()? {
                let column = env.new_string("_display_name")?;
                let index = env
                    .call_method(
                        &cursor,
                        "getColumnIndex",
                        "(Ljava/lang/String;)I",
                        &[JValue::Object(&column)],
                    )?
                    .i()?;
                if index >= 0 {
                    let value = env
                        .call_method(
                            &cursor,
                            "getString",
                            "(I)Ljava/lang/String;",
                            &[JValue::Int(index)],
                        )?
                        .l()?;
                    if !value.is_null() {
                        name = Some(String::from(env.get_string(&value.into())?));
                    }
                }
            }
            env.call_method(&cursor, "close", "()V", &[])?;
        }

        let cache = env
            .call_method(context, "getCacheDir", "()Ljava/io/File;", &[])?
            .l()?;
        let cache = env
            .call_method(&cache, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        let cache = String::from(env.get_string(&cache.into())?);
        Ok((fd, name, cache))
    })?;

    // SAFETY: detachFd hands this process the descriptor to own
    let file = unsafe { OwnedFd::from_raw_fd(fd) };
    let target = format!("/proc/self/fd/{fd}");
    let name = name
        .filter(|n| !n.is_empty() && !n.contains('/'))
        .unwrap_or_else(|| "file".into());
    let dir = PathBuf::from(cache).join("picked").join(fd.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let link = dir.join(name);
    std::os::unix::fs::symlink(&target, &link).map_err(|e| e.to_string())?;
    PICKED
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(link.clone(), file);
    Ok(link)
}

/// The picked files, by the path `content_path` gave. The link only serves for the name and the size: opening it
/// again is refused (the file belongs to the system's storage service), so reads and writes go through the
/// descriptor the picker gave.
static PICKED: Mutex<Option<HashMap<PathBuf, OwnedFd>>> = Mutex::new(None);

/// A picked file, from its start, if `path` is one
///
/// `take`: the file itself rather than a copy, for a file picked to write to, which is written once: closing it when
/// the writing is done is what makes Android record its size (until then the Files app shows it as 0 bytes). Files
/// to read stay, as a retried setup reads them again.
pub fn picked_file(path: &Path, take: bool) -> Option<std::io::Result<File>> {
    let mut picked = PICKED.lock().unwrap();
    let picked = picked.as_mut()?;
    let fd = if take {
        Ok(picked.remove(path)?)
    } else {
        picked.get(path)?.try_clone()
    };
    Some(fd.map(File::from).and_then(|mut file| {
        file.seek(SeekFrom::Start(0))?;
        Ok(file)
    }))
}

/// Opens Android's share sheet for the PNG at `path`, handed over through the app's FileProvider (`file_paths.xml`)
pub fn share_image(path: &Path) -> Result<(), String> {
    with_context(|env, context| {
        let package = env
            .call_method(context, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let package: String = env.get_string(&JString::from(package))?.into();
        // androidx is the app's, which a native thread's class lookup cannot see: ask the app's class loader
        let loader = env
            .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string("androidx.core.content.FileProvider")?;
        let provider = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let authority = env.new_string(format!("{package}.fileprovider"))?;
        let file_path = env.new_string(path.to_string_lossy())?;
        let file = env.new_object("java/io/File", "(Ljava/lang/String;)V", &[JValue::Object(&file_path)])?;
        let uri = env
            .call_static_method(
                jni::objects::JClass::from(provider),
                "getUriForFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
                &[JValue::Object(context), JValue::Object(&authority), JValue::Object(&file)],
            )?
            .l()?;

        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&action)])?;
        let png = env.new_string("image/png")?;
        env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&png)])?;
        let stream = env.new_string("android.intent.extra.STREAM")?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
            &[JValue::Object(&stream), JValue::Object(&uri)],
        )?;
        // FLAG_GRANT_READ_URI_PERMISSION
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(1)])?;
        let title = env.new_string("Share screenshot")?;
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&intent), JValue::Object(&title)],
            )?
            .l()?;
        // FLAG_ACTIVITY_NEW_TASK and FLAG_GRANT_READ_URI_PERMISSION
        env.call_method(&chooser, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0001)])?;
        env.call_method(
            context,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&chooser)],
        )?;
        Ok(())
    })
}

/// Starts the game's activity, which reads its command line from `launch.txt` in the files folder
pub fn start_game() -> Result<(), String> {
    with_context(|env, context| {
        let package = env
            .call_method(context, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let class = env.new_string("io.github.vvkamivv.opencatbox.GameActivity")?;
        let intent = env.new_object("android/content/Intent", "()V", &[])?;
        env.call_method(
            &intent,
            "setClassName",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&package), JValue::Object(&class)],
        )?;
        // FLAG_ACTIVITY_NEW_TASK, in case the context is the application rather than the activity
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(0x1000_0000)],
        )?;
        env.call_method(
            context,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}
