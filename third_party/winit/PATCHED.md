# winit 0.30.9, patched

The crates.io release of winit 0.30.9 (Apache-2.0, `LICENSE`), used through `[patch.crates-io]` in the workspace's
`Cargo.toml`. Only `src/`, `build.rs`, the licence and the readme are kept; the examples and tests are left out (and
their targets removed from `Cargo.toml`).

The changes, for Android (`research/docs/android-port.md`, step 5, and `android-fixes.md`), marked "Open Catbox patch" in
the code:

- `src/platform_impl/android/mod.rs`: a motion event from a joystick-class source (sticks, triggers, a D-pad reported
  as hat axes) goes out as `DeviceEvent::Motion`, one per axis, numbered as Android numbers them (`AXIS_X` 0, `Y` 1,
  `Z` 11, `RZ` 14, `HAT_X` 15, `HAT_Y` 16, `LTRIGGER` 17, `RTRIGGER` 18, `GAS` 22, `BRAKE` 23). Unpatched, winit
  passes it on as a touch with the left stick as the position, and the rest is lost.
- `src/platform_impl/android/mod.rs`: `MainEvent::Destroy` ends the event loop. Unpatched it was ignored, the loop
  ran on without an activity, and when Android created the activity again in the same process it waited on the old
  one and the app stopped responding.
- `src/lib.rs`, `build.rs`: `#![allow(warnings)]`, as Cargo shows the warnings of a local copy.
- `src/platform/android.rs`: `DeviceIdExtAndroid::android_device_id`, Android's id of the device an event came from,
  so the game can ask `InputDevice` for the controller's name and maker (its button prompts).

And for iOS (`research/docs/ios-port.md`):

- `src/platform_impl/ios/app_delegate.rs`, `src/platform_impl/ios/mod.rs`, `src/platform/ios.rs`: the app delegate answers
  `application:openURL:options:`, `mod.rs` re-exports `OPENED_FILES`, and `take_opened_files` gives the game the files
  opened in the app from another (its access to each started, as they are opened in place). `Cargo.toml`: Foundation's
  `NSURL`.

To move to a newer winit: take its release, keep the same files, and carry these changes over.
