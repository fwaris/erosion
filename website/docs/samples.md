# Sample applications

[Build and launch the samples](getting-started.md) from the workspace. Each sample has a Rust crate, an Android application ID, and an Xcode scheme.

| Sample | Rust crate directory | Android application ID | iOS scheme |
| --- | --- | --- | --- |
| Controls Gallery | `samples/gallery` | `study.samples.gallery` | `Gallery` |
| Falling Blocks | `samples/falling-blocks` | `study.samples.blocks` | `FallingBlocks` |
| Field Catch | `samples/field-catch` | `com.erosion.fieldcatch` | `FieldCatch` |

## Controls Gallery

<div class="gallery-exhibits">
  <figure><a href="assets/gallery-layout.webp"><img src="assets/gallery-layout.webp" loading="lazy" alt="Open full-size Layout screenshot"></a><figcaption>Layout</figcaption></figure>
  <figure><a href="assets/gallery-inputs.webp"><img src="assets/gallery-inputs.webp" loading="lazy" alt="Open full-size Inputs &amp; form state screenshot"></a><figcaption>Inputs &amp; form state</figcaption></figure>
  <figure><a href="assets/gallery-collections.webp"><img src="assets/gallery-collections.webp" loading="lazy" alt="Open full-size Keyed collections screenshot"></a><figcaption>Keyed collections</figcaption></figure>
  <figure><a href="assets/gallery-motion.webp"><img src="assets/gallery-motion.webp" loading="lazy" alt="Open full-size Motion &amp; navigation screenshot"></a><figcaption>Motion &amp; navigation</figcaption></figure>
  <figure><a href="assets/gallery-drawing.webp"><img src="assets/gallery-drawing.webp" loading="lazy" alt="Open full-size Drawing surface screenshot"></a><figcaption>Drawing surface</figcaption></figure>
  <figure><a href="assets/gallery-video.webp"><img src="assets/gallery-video.webp" loading="lazy" alt="Open full-size Video surface screenshot"></a><figcaption>Video surface</figcaption></figure>
  <figure><a href="assets/gallery-utilities.webp"><img src="assets/gallery-utilities.webp" loading="lazy" alt="Open full-size Device utilities screenshot"></a><figcaption>Device utilities</figcaption></figure>
</div>

Open **Inputs** to exercise native editing, switches, sliders, and date selection. Search by control name, such as **slider**, **canvas**, or **clipboard**. **Layout** demonstrates rows, columns, wrapping, overlays and adaptive panels. **Device utilities** gives clipboard, haptics, authentication and secure storage their own instructions and results.

### Explore the Gallery

Open **Plugin controls** and swipe the carousel from the boots card to the sizing guide. Try the arrows, then reorder the slides and watch which item stays selected. Both the carousel and the embedded WebView come from plugins. [Explore the two control implementations](plugin-controls.md)

Open **Projects**, type “garden” in the filter, and select **Community garden**. Choose **Edit task**, change the title, and go back without saving. The detail screen shows the original task. Try again and choose **Save**. This time the detail screen shows your edit, and going back once more brings you to the filtered list. The filter, the draft, and the saved record each live as long as the part of the app that owns them. [How Projects divides its state](navigation.md#give-each-section-its-own-model)

Open **Static charts** to see the same week of weather as columns, bars, a scatter plot and more. Each chart has its own Rust example. [Draw a chart with Plotters](charts.md)

Open **Live monitor** and put the phone down for a few seconds. The batch count increases as a worker sends new simulated quotes. The chart keeps the latest 60 ALDR samples. Tap a point or use **Previous** and **Next** to read a price and its sample time. Tap **Pause feed** and switch to another app. When you return, the display is still paused at the same prices. Tap **Resume feed** to continue, or go back to the catalog and reopen the exhibit to start over. [How a worker wakes the screen](navigation.md#receive-messages-from-background-work)

## Falling Blocks

<img src="assets/blocks-game.webp" width="210" loading="lazy" alt="Falling Blocks board with movement and rotation controls">

Start the game, move or rotate the piece, and drop it. The Rust model owns timing, board state, and collision detection. The drawing surface receives the updated board. Pause and return to the game to exercise lifecycle behavior.

[Model, message, and update](screens.md#model-message-and-update) explains how the buttons and swipes reach the same game rules.

## Field Catch

Two players share a field code and take turns kicking and catching over six turns. Before the partner joins, the creator chooses a maximum kick distance of 30, 60, or 100 metres and wind from calm to strong. Selecting 100 metres shows a warning about the distance.

<div class="gallery-exhibits">
  <figure><a href="assets/field-catch-aim.webp"><img src="assets/field-catch-aim.webp" loading="lazy" alt="Aiming puck and kick guide beside the ball on the map"></a><figcaption>Aim a kick</figcaption></figure>
  <figure><a href="assets/field-catch-flight.webp"><img src="assets/field-catch-flight.webp" loading="lazy" alt="Ball in flight with height and distance from the catcher"></a><figcaption>Track the flight</figcaption></figure>
  <figure><a href="assets/field-catch-catch.webp"><img src="assets/field-catch-catch.webp" loading="lazy" alt="Landing flag, catch timer and speed bonus on the catcher’s map"></a><figcaption>Reach the landing flag</figcaption></figure>
  <figure><a href="assets/field-catch-field-settings.webp"><img src="assets/field-catch-field-settings.webp" loading="lazy" alt="Field invitation with maximum kick distance and wind menus"></a><figcaption>Choose field conditions</figcaption></figure>
  <figure><a href="assets/field-catch-lobby.webp"><img src="assets/field-catch-lobby.webp" loading="lazy" alt="Create a Field and Join a Field actions below the map"></a><figcaption>Play with a partner</figcaption></figure>
  <figure><a href="assets/field-catch-rules.webp"><img src="assets/field-catch-rules.webp" loading="lazy" alt="Game rules sheet describing both roles and the speed bonus"></a><figcaption>Learn the rules</figcaption></figure>
</div>

The kicker drags the puck to set direction and power, then taps the **Kick** icon. The guide stays aligned with the target when the map rotates. During flight, the map reports the ball’s height and distance from the catcher. At touchdown, the catcher has 60 seconds to reach the flag. Two consecutive accurate GPS readings within 12 metres register the catch. A catch earns one point. During the first 30 seconds after touchdown, it also earns a bonus that starts at five points and drops by one every six seconds.

Once the catcher has a fresh location fix, **View in AR** opens the rear camera. **Back to map** returns to the same turn. **Share AR** lets the kicker see the camera view and landing overlay. On Android, ARCore detects the ground while Field Catch draws the ball, flag, and catch ring. Players can also unmute their microphones or invite each other to a video call. The match continues while they talk. Field Catch owns the scoring, peer messages, and choice of camera view. Erosion delivers the GPS fixes and maps touch input to the game’s messages. [Explore the Rust update loop](screens.md#model-message-and-update).

## Run regression checks

```sh
cargo test --workspace --release --locked -- --test-threads=1
```

On a dedicated Android test installation run `./scripts/test-samples-android.ps1 -Serial <serial>`. On the Mac run `bash scripts/test-samples-ios.sh "$SIMULATOR_UDID"`. The native tests create sample data. Physical camera capture, microphone quality, biometric success, and haptic feedback still need phone sign-off.
