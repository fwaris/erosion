# Getting started

For existing apps, see the [0.2.0 migration guide](release-0.2.0.md).

## Create a standalone app

Your first app is a counter with one button. You can run its Rust test as soon as you have Git and Rust installed. To see the button on a phone, you’ll also need the tools for that platform.

Run the commands below from the directory where you keep your projects. The first command installs the generator from Erosion’s main branch. The second creates a Git repository named `hello-mobile`. Choose your own identifier if you intend to distribute the app. Erosion uses it for both the Android application ID and the iOS bundle identifier.

```sh
cargo install --git https://github.com/fwaris/erosion.git --tag v0.2.0 --locked cargo-erosion
cargo erosion new hello-mobile --id com.example.hellomobile --name "Hello Mobile"
cd hello-mobile
cargo test --locked
```

With an Android device connected, run `./scripts/run-android.ps1` in PowerShell on Windows or `bash scripts/run-android.sh` on a Mac. With an iPhone simulator booted, run `bash scripts/run-ios.sh` on your Mac. Tap **Increment** and the count changes from 0 to 1.

Open `src/lib.rs` to change the counter. Add a variant to `Msg`, handle it in `update`, and bind a control to it in `view`. The generated `AGENTS.md` describes this pattern for contributors and coding agents. Share the repository with its lockfile. Teammates can use its local scripts directly. [Screens and state](screens.md)

### Add a Decrement button

Give the counter a signed integer so it can go below zero. Add a `Decrement` message, subtract one in `update`, and put both buttons in a `row` beneath the count. Tap **Decrement** and then **Increment** to go from 0 to −1 and back. [Complete counter example in the README](https://github.com/fwaris/erosion#example-build-a-counter)

| iOS | Android |
| --- | --- |
| <img src="assets/counter-ios.webp" width="320" alt="Counter on iOS with Increment and Decrement side by side"> | <img src="assets/counter-android.webp" width="320" alt="Counter on Android with Increment and Decrement side by side"> |

### What lives in the new repository?

Edit `src/lib.rs` for behavior, `android/app` for the Android manifest and resources, and `ios/project.yml` for the iOS target and signing settings. The launch scripts run a small Rust helper from the framework revision in your lockfile to locate its checkout. That checkout supplies the shared build helpers, Rust bridge, and native renderers. A teammate can clone your app and run either script with the platform tools installed.

## Platform setup

**Android on Windows or macOS.** Install JDK 21, then use PowerShell 7 on Windows or Bash on macOS. Set `JAVA_HOME` to your JDK. The Mac launcher defaults to the SDK in `$HOME/Library/Android/sdk`; set `ANDROID_HOME` to override it. In the Android SDK Manager, install SDK Platform 35, Build Tools 36.0.0, and NDK r27d. If you also want to build the Field Catch sample, install SDK Platform 36. Add the Rust targets for an ARM phone and an x86-64 emulator:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
```

**iOS on an Apple Silicon Mac.** Install Xcode, an iOS simulator runtime, and XcodeGen. Add the two Rust targets below. The launcher uses XcodeGen to turn the app’s `ios/project.yml` into an Xcode project and uses Xcode to build and install the app.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

## Run one sample

To explore the three framework examples, clone the Erosion repository and run these commands from its root. Each command builds, installs, and opens the selected application.

| Sample | Android on Windows (PowerShell 7) | Android on macOS (Bash) | iOS on a Mac (Bash) |
|---|---|---|---|
| Controls Gallery | `./scripts/run-android.ps1 gallery` | `bash scripts/run-android.sh gallery` | `bash scripts/run-ios.sh gallery` |
| Falling Blocks | `./scripts/run-android.ps1 falling-blocks` | `bash scripts/run-android.sh falling-blocks` | `bash scripts/run-ios.sh falling-blocks` |
| Field Catch | `./scripts/run-android.ps1 field-catch` | `bash scripts/run-android.sh field-catch` | `bash scripts/run-ios.sh field-catch` |

**Android.** Start an emulator or connect a phone with USB or wireless debugging enabled. With multiple devices connected, use `adb devices -l` and append `-Serial <serial>` on Windows or `--serial <serial>` on macOS.

**iOS.** Start an iPhone simulator, or pass its UDID to boot it, for example `bash scripts/run-ios.sh gallery "$SIMULATOR_UDID"`. List simulators with `xcrun simctl list devices available`. For a paired physical iPhone, set `DEVELOPMENT_TEAM` to your Apple team ID and run `bash scripts/run-ios.sh gallery --device "$IPHONE_UDID"` with the phone unlocked. Find the device with `xcrun devicectl list devices`.

**Field Catch multiplayer.** Field Catch uses Firebase when the build account has `~/.config/erosion/field-catch-firebase.json`. For local play, start `cargo run --locked -p field-catch-broker` in a separate terminal. Android forwards port 8787 automatically in local mode. An iOS simulator can use the broker on its Mac. For a physical iPhone or players on separate computers, follow the Field Catch network setup in the repository’s sample guide.

## Upgrade a generated app

1. In the app's Cargo.toml, pin `erosion-ui`, `erosion-native-host`, and `erosion-build` to the same new commit. Run `cargo update -p erosion-ui -p erosion-native-host -p erosion-build` and commit Cargo.lock. Preserve the Rust package name, Android application ID, iOS bundle ID, and app data keys so the installed app upgrades in place.
2. Replace `study.mobile.StudyActivity` with `dev.erosion.host.ErosionActivity` in the Android manifest and in the component launched by `scripts/run-android.ps1`. When upgrading across the native host directory move, set the Java source directory in `android/app/build.gradle` to `framework/android/src` relative to the Erosion checkout. In both Android launch scripts, use the wrapper under `framework/android/` in that checkout. Keep the existing `rust.app` metadata. For custom JNI callers, the bridge class is `dev.erosion.host.ErosionBridge` and its shared library is `liberosion.so`.
3. In the XcodeGen project, replace the individual framework Swift source entries with one source directory, `generated/framework/framework/ios/Host`. Set the bridging header to `generated/framework/native-host/ErosionBridge.h`. Keep the existing `RustApp` value and scene declaration. Custom C callers now use `erosion_exchange` and `erosion_release`.
4. Change Rust imports and matches from `erosion_ui::Event` to `erosion_ui::HostEvent`. Existing `Application` implementations and native factories continue to work. A single-screen counter can replace its adapter and export with `erosion_ui::erosion_app!(Model::default, update, view);` and remove the old adapter imports. The starter and all three samples use the named form, `erosion_app!(name, constructor)`. Its constructor takes the storage directory and optional saved snapshot and returns an `ErosionApp`. Use the app name from the Android `rust.app` and iOS `RustApp` metadata. The macro supplies the adapter and native entry points.
5. Remove the numeric first argument from `screen` and `widgets::screen`. For a page stack, replace the old route and presentation hooks with `fn navigation(&self) -> Navigation { self.nav.navigation() }`. Render `self.nav.current()` and use `push_with_transition` for an explicit transition. Store pending request IDs in the model and decide which operations continue when a page closes.
6. For low-level controls, wrap canvas and map data in `Control::Canvas(canvas::Canvas { ... })` and `Control::Map(map::Map { ... })`. Move glyphs onto `MapPin` and circles into `Map::overlays`. In Erosion 0.2, migrate `Control::NativeSurface` renderers to a keyed [native plugin control](plugin-controls.md) with typed props, a factory, and a disposable mount. Field Catch keeps its AR plugin inside the app. Set button icons on the button builder. Direct node readers can use `key()`, `control()`, and `style()`.
7. Run `cargo test --locked`, then run the app's Android and iOS scripts. Install over the existing app and check a previously saved setting on both platforms.
