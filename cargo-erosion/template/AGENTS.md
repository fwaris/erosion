# Working on this app

Find the nearest existing feature and follow its state, message, view, and test conventions.

Start with the counter in [src/lib.rs](src/lib.rs). To add Reset, give `Msg` a `Reset` variant. Add `button("reset", "Reset").on_press(Msg::Reset);` beside Increment in the view. Handle it in `update` by returning `Model::default()`. Test it by calling `update(&Model { count: 3 }, Msg::Reset)` and asserting that the returned count is zero. The adapter handles the native press on both phones.

Register the app once with `erosion_app!("app-@PACKAGE@", constructor)`. The constructor returns the app implementing `ErosionApp`. Use its directory and snapshot arguments when restoring state. Keep domain messages in this app. When native callbacks and user actions both affect a feature, feed them into the same update function. Keep clock reads and persistence at the app boundary. For multiple pages, keep `Routes<Page>` in the model, render `current()`, and return the stack’s `navigation()` from the adapter hook. Give a section its own page variants and message enum when it grows. Put a visit-local draft inside the page variant and borrow it with `current_mut()` in update. Popping the page drops the draft. Use `view.map_msg(Msg::Section)` to deliver section messages through the app. Keep asynchronous request IDs alongside their owning model data. Test a reply arriving after navigation and a reply arriving after the model has discarded or replaced its request.

For an app-owned background feed, clone the typed sender supplied by `ErosionApp::on_attach` into the worker. Use `try_send` to deliver messages to `update`. Handle a full queue according to the feature’s needs and stop on a closed sender. Keep the worker’s cancellation handle outside the domain model, and tag results with the run or request that owns them. Release attachment-owned work in `on_detach`.

Choose modules and persistence rules to fit the app. Keep platform configuration and identifiers consistent with [the app setup](README.md).

Run `cargo test --locked` from the app root. On Windows, run [the Android launcher](scripts/run-android.ps1) with `./scripts/run-android.ps1`. On macOS, use [the Android launcher](scripts/run-android.sh) with `bash scripts/run-android.sh`. On a Mac with a booted iPhone simulator, run [the iOS launcher](scripts/run-ios.sh) with `bash scripts/run-ios.sh`. Exercise the changed interaction on both platforms.
