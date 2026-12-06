# @NAME@

Start in `src/lib.rs`. The counter lives in `Model`. Tapping **Increment** sends `Msg::Increment` to `update`, which returns the next model. The `view` function renders the count from that model.

The starter registers its `ErosionApp` with `erosion_app!`. Its constructor receives the app storage directory and optional saved snapshot. Add navigation, commands, or lifecycle hooks to the same trait implementation as the app grows. Keep the registration name `app-@PACKAGE@` aligned with both native projects.

Run commands from the repository root. The launch scripts find the pinned Erosion checkout through Cargo. Anyone cloning this app can use the scripts with the toolchains below. The generator is only needed when creating a new app.

| Task | Command |
|---|---|
| Rust tests | `cargo test --locked` |
| Android on macOS | `bash scripts/run-android.sh` |
| Select Android device on macOS | `bash scripts/run-android.sh --serial <serial>` |
| Build Android APK on macOS without a device | `bash scripts/run-android.sh --build-only` |
| Android on Windows | `./scripts/run-android.ps1` |
| Select Android device | `./scripts/run-android.ps1 -Serial <serial>` |
| Booted iPhone simulator | `bash scripts/run-ios.sh` |
| Specific simulator | `bash scripts/run-ios.sh <simulator-udid>` |
| Paired iPhone | `DEVELOPMENT_TEAM=<team-id> bash scripts/run-ios.sh --device <device-udid>` |

Install Git and rustup. On Windows use PowerShell 7.3+, Visual Studio C++ Build Tools, JDK 21 and Android SDK Platform 35, Build Tools 36.0.0, platform-tools and NDK 27.3.13750724. Set JAVA_HOME and ANDROID_HOME, then run `rustup target add aarch64-linux-android x86_64-linux-android`. Connect an authorized device or start an emulator.

For Android on macOS, install the same Android SDK packages and Rust Android targets as on Windows. Set `JAVA_HOME` to JDK 21 and `ANDROID_HOME` if your SDK is outside `$HOME/Library/Android/sdk`. The checked-in scripts build Rust for ARM64 and x86-64, then use Gradle to package the APK.

For iOS on an Apple Silicon Mac install Xcode with an iOS simulator runtime and XcodeGen. Run `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`. For a phone, configure development signing in Xcode and unlock the paired device.

The Android manifest and resources live in `android/app/src/main`. The iOS target and assets live in `ios`. Both use the identifier `@ID@`. To upgrade Erosion, update all Erosion Git revisions in Cargo.toml together, regenerate Cargo.lock, and rebuild on both platforms.
