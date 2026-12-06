# Add a control to an Erosion app

Start with a Rust component when the pieces you need already exist. A function can return a button row, a card, or a whole screen. Its buttons emit the same messages as controls declared directly in the parent view. Reach for a native control plugin when the feature needs a platform view, native gestures, or rendering behavior that those components cannot provide.

## Try the controls in Gallery

Open **Plugin controls**. In **Carousel**, tap **Buy boots**, then swipe across the bordered slide to open the sizing guide. The next slide follows your finger into view. Release after a short, slow drag to return to the current slide, or swipe farther to change slides. The arrows beside the page count also change slides. Reordering the slides keeps the selected slide by its ID. Removing it selects the first remaining slide. The guide itself is an embedded WebView. The equipment manual under **WebView** lets you scroll a document and increment a Rust counter while the document stays open.

<img src="assets/gallery-carousel.webp" width="340" alt="Field boots slide in the Android dark theme, with a Buy boots button and page arrows">

The carousel reserves a fixed height as you swipe between text, buttons, and a WebView. Its viewport provides the gap between each slide and the rounded border. Inside the sizing guide, HTML padding controls the space around the words. For Erosion controls, use the Rust margin, padding, and border modifiers. [Style a control](screens.md#space-inside-and-around-a-control)

A standalone app adds `erosion-carousel` and `erosion-webview` as direct dependencies at its Erosion revision and lists their package names in `package.metadata.erosion.plugins`. Use the same list for operations, subscriptions, and controls. The app’s regular launch scripts generate the bindings and compile the plugin sources on each platform. [Plugin setup](native-plugins.md#use-a-library)

```rust
carousel("products")
    .selected(model.selected.clone())
    .on_selection_changed(Msg::Selected)
    .slide("boots", button("buy-boots", "Buy boots").on_press(Msg::Buy))
    .slide("gloves", text("gloves-label", "Field gloves", Role::Body))
```

Store the selected ID in the model when you receive `Msg::Selected(String)`. Swiping and the accessible Previous and Next buttons request the same change. Give each slide a stable ID and each interactive child a stable key. Slide contents stay mounted while you move between slides. A removed slide’s native resources are released.

## Write a plugin

The carousel manifest declares a versioned contract in TOML. Its props describe the selected slide, its event carries a slide ID, and `children = true` allows it to host Erosion subtrees. The WebView contract declares a leaf. A package can also include its existing one-shot or subscription entry alongside its control factories.

```toml
--8<-- "plugins/carousel/Cargo.toml:contract"
```

1. Declare your library ID and source directories under `package.metadata.erosion.plugin`. Add one `[[package.metadata.erosion.plugin.controls]]` entry per control. Give each control a name, positive version, child policy, Java factory class, and Swift factory type. Declare the `props` and `events` tables. Values can use `string`, `bool`, `i32`, `i64`, `f32`, `f64`, named records and enums, lists (`string[]`), or optional values (`string?`).
2. Add `erosion-build` as a build dependency. Call `erosion_build::generate_controls()` from the plugin’s `build.rs`. Include the resulting Rust file from `OUT_DIR` and wrap its props and event enum in a builder. Implement `Append<ViewNode<Msg>>` to use the builder inside `view!`. The generated contract determines the types accepted by `plugin_control` and whether `plugin_children` is available.
3. Implement a native factory for each platform. Implement the generated Java `TypedFactory` or Swift `…BindingsFactory`. Its `makeControl` method receives a typed event sender and creates one native view per mount. Implement the generated Java `TypedMount` and Swift `…BindingsMount` interfaces to receive decoded props. Use the generated event sender for callbacks. For a container, arrange the supplied keyed slot views. Erosion creates and updates the controls within each slot.
4. Keep view construction, prop updates, and disposal separate. Apply changed props without emitting user gestures. Release delegates, tasks, and listeners on disposal. A sink belongs to its specific mount. Callbacks queued by a removed view cannot target a replacement that happens to reuse its key.

## Connect a mount to an app-owned service

A path dependency inside your app can provide a control using the same plugin manifest and registration as a shared library. When a mount needs an app-owned service, override `configureControlFactory` in the Android activity or iOS host extension. Recognize your generated registry’s factory by its native type and return a factory configured with the service. Forward other factories to the default implementation. This hook runs for each new mount. Ordinary prop updates retain the existing mount. Field Catch uses it to send camera frames directly to its current RTC session and ignores stop requests from retired mounts.

## Embed a document

```rust
web_view("help", Page::html(include_str!("help.html")))
    .on_loaded(Msg::HelpLoaded)
    .on_load_failed(Msg::HelpFailed)
    .on_blocked(Msg::LinkBlocked)
```

Use `Page::https(url)` and `.allowed_origins(vec!["https://docs.example.com".into()])` for a remote document. Android apps that fetch remote pages must declare the Internet permission. The provider checks top-level destinations and redirects against the allowed HTTPS origins. JavaScript is disabled. Bundled HTML works offline.

The app chooses the requested document. The native instance retains its scroll position when an unrelated model value changes. Replacing the control’s key or removing it ends that lifetime. Use a native subscription for an observer whose lifetime the model should control independently of a mounted view. [Subscriptions and ownership](native-plugins.md#watch-a-native-source)
