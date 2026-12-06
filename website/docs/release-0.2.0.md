# Erosion 0.2.0

Erosion 0.2.0 gives generated apps and the three samples a common registration API. It also moves the native hosts under `framework/` and replaces the `NativeSurface` extension point with typed plugin controls.

## Register an app

Implement `ErosionApp` for the type that owns your state, then register its constructor. Gallery uses this form:

```rust
erosion_ui::erosion_app!("gallery", Gallery::open);
```

The constructor receives a storage directory and an optional saved snapshot. The macro wraps the returned app in `AppAdapter` and exports the mobile entry points. Its first argument must match the Android `rust.app` and iOS `RustApp` settings. To grow a generated app, add navigation, commands, or lifecycle hooks to its existing trait implementation. The single-screen form, `erosion_app!(init, update, view)`, remains available. [Screens and state](screens.md)

## Upgrade an existing app

1. Pin all Erosion Git dependencies to the same revision for `v0.2.0` and update your lockfile. The generator install command in [Getting started](getting-started.md) selects this release.
2. In the Android launch scripts, use the wrapper at `framework/android/gradlew` or `framework/android/gradlew.bat` in the Erosion checkout. Point the app’s Java source set at `framework/android/src`. In the generated app’s XcodeGen spec, the host sources are at `generated/framework/framework/ios/Host`.
3. If you used `Control::NativeSurface`, move its renderer into a typed native control plugin. A plugin can live inside the app as a Cargo path dependency. Use the host’s `configureControlFactory` hook when a mounted control needs an app-owned service. [Plugin control guide](plugin-controls.md)

## Build the samples

Gallery, Falling Blocks, and Field Catch each own their Android and iOS projects. Run the launch scripts from the sample directory. Android release APKs land in `android/app/build/outputs/apk/release/`, and Xcode products land in `build/ios/Build/Products/`. Cargo shares the workspace `target/` cache. [Sample guide](https://github.com/fwaris/erosion/blob/v0.2.0/samples/README.md)

Field Catch’s AR plugin lives under `samples/field-catch/plugins/field-catch-ar/`. It owns ARKit and ARCore rendering, distance-based ball sizing, and the landing beacon. The game supplies the scene and owns the peer connection used for sharing. [Plugin source](https://github.com/fwaris/erosion/tree/v0.2.0/samples/field-catch/plugins/field-catch-ar)
