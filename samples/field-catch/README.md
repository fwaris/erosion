# Field Catch

Choose **Create a Field** to get a shareable code immediately, or **Join a Field** to enter your partner’s code in a sheet.

While waiting for a partner, the field creator can set **Maximum kick distance** to 30, 60,
or 100 metres and **Wind gusts** to None, Light, Moderate, or Strong. The defaults are
30 metres and Moderate. Selecting 100 metres shows a warning to choose a shorter distance or skip a catch if it would require running. Distance is measured from the kick, including sideways drift.
Both phones use these settings for every turn and rematch. An active game keeps the
display awake while Field Catch is in the foreground.

## A turn on iPhone

| Aim | Flight | Catch |
| --- | --- | --- |
| <img src="../../website/docs/assets/field-catch-aim.webp" width="215" alt="Aiming puck and kick guide beside the ball on the map"> | <img src="../../website/docs/assets/field-catch-flight.webp" width="215" alt="Ball in flight with height and distance from the catcher"> | <img src="../../website/docs/assets/field-catch-catch.webp" width="215" alt="Landing flag, catch timer and speed bonus on the catcher’s map"> |
| Drag the puck farther for more power. The line ends at the projected aim point. | Follow the ball’s height and distance from the catcher as the kick unfolds. | Move toward the flag. The countdown shows the catch window and the bonus still available. |

See the [sample gallery](../../website/docs/samples.md#field-catch) for the field settings, lobby, and rules screens.

## Android map provider

To build with Google Maps, save your Android Maps API key as one plain-text line in
`~/.config/erosion/android_map_key.txt` on the build machine and run the usual Android launch script.
Restrict the key to Maps SDK for Android, package `com.erosion.fieldcatch`, and the SHA-1
of the certificate signing your APK. The build embeds the key in the Android manifest.
Keep the key file outside Git. The standard Google map uses no map ID or Street View.

Without that file, the build uses MapLibre with bundled map data. An empty or malformed
file fails the Field Catch build. Rebuild after adding, removing, or rotating the key.
Map selection is independent of the Firebase configuration. iOS uses MapKit.

## Play

Install the same build on both phones. In an open space, create a Field, share its code, and have the other player tap **Ready to catch**. The first accepted fix frames the map and places the ball five metres north of the catcher.

1. Drag the puck or calibrate tilt to aim, then tap the **Kick** icon. Dragging up aims toward the top of the map. Rotating the map keeps the target in place and turns the puck to match the on-screen guide. The orange ball stays airborne for 8–10 seconds and can drift sideways when gusts are enabled. Both phones use the host’s wind seed and flight clock.
2. Follow the ball. At touchdown, the map shows a flag, and the AR ball grows into a beacon. Two qualifying fixes within 12 metres score a catch. The speed bonus starts at **5** on touchdown and drops by one point every six seconds, reaching zero after **30 seconds**. The catcher earns one point plus the remaining bonus during the existing 60-second window.
3. Tap **View in AR** to see the ball through the rear camera. **Share AR** starts an opt-in live view on the kicker’s screen when frames are available. **Stop sharing**, leaving AR, ending the attempt, and backgrounding end the share. Accepting a video call also closes AR.

The Rust app owns the game, screen, consent and scoring. The native hosts own WebRTC media, sensors and foreground location. Field services exchange SDP and ICE candidates. Game messages and coordinates travel over the WebRTC data channel. Microphone and camera are optional. Leaving ends the session. Backgrounding pauses location, camera, microphone and the turn. A live peer connection can resume for 30 seconds. After timeout, create a new Field.

## Foreground video calls

Tap **Video call** while both players have the Field open. Your partner has 30 seconds to accept. Pickup opens both front cameras, subject to permission. Use **Switch camera** to show your surroundings. Closing the sheet ends video for both players. The Field microphone starts muted and shares its setting with the call. The match clock continues. Accepting in AR returns you to the map, where you can reopen AR after the call.

## Read the state machine

Start in [game.rs](src/game.rs). `Match::Playing` holds a validated turn number, both players’ scores, an attempt ID, and exactly one turn state. The Field creator throws on odd turns. Both phones use protocol v7 and must be upgraded together.

```mermaid
stateDiagram-v2
    Preparing --> Aiming: catcher taps Ready to catch and supplies an accurate fix
    Aiming --> InFlight: kicker commits bearing and power
    InFlight --> CatchWindow: first ground contact
    CatchWindow --> Preparing: caught or missed before turn six
    CatchWindow --> Complete: final turn caught or missed
    Aiming --> Preparing: cancel catch
    InFlight --> Preparing: cancel catch
    CatchWindow --> Preparing: cancel catch or no usable GPS
```

**A successful catch.** The host accepts the catcher's starting fix, publishes the launch, and opens the catch window at the simulated touchdown time. Inside the 60-second catch window, the first accurate reading inside 12 metres records `OneInside`; a second consecutive, distinct inside reading finishes the turn. Guests render the host's decision.

**Turn six.** If the catcher presses **Skip unsafe catch** during play, the host retries turn six with the same score and roles. A fresh attempt ID excludes delayed fixes and duplicate cancellation messages. If the timer expires after a usable fix without a catch, that is a miss and the match is complete. With no usable post-landing fix, the host retries the same turn. Interruption has its own retry reason.

**Native effects.** The pure app update takes an event and explicit clock readings and returns a model and commands. Switching to AR requests a WebRTC camera release; only the acknowledgment mounts the AR surface. Accepting a call closes AR before enabling WebRTC video. Ending a call leaves the map visible. The screen and the native camera have no scoring operation. See [the UI projection](src/view.rs) and [two-peer replay tests](src/replay_tests.rs).

## Follow a message through the Rust app

The reducer accepts `AppInput`. Pattern matching separates a local UI intent (`Ui(Msg)`), a native WebRTC callback (`Rtc { generation, event }`), and other framework events (`Platform(HostEvent)`). The generation identifies the connection that produced the callback. A callback from a previous Field cannot change the current game.

For example, when the native peer connection produces an offer, the bridge decodes its JSON into `RtcEvent::Local { signal: Signal::Offer(sdp) }`. The reducer matches `Local` and issues a `BrokerRequest::Signal` with the current Field code. The native host receives that request as an HTTP command. On the other phone, a typed poll result delivers the offer to WebRTC. Rust can distinguish an offer, answer, ICE candidate, and departure while leaving the media library’s SDP and candidate text intact.

Game messages travel over the established data channel. A kick starts as `Msg::Kick`, becomes `Action::ThrowBall`, and, for a guest, travels inside `PeerMessage::Action`. The host validates that action before publishing `PeerMessage::State`. Read the [wire types](src/protocol.rs), [reducer and session check](src/lib.rs), and [two-peer replay](src/replay_tests.rs) together.

## Run a simulator pair with the local broker

If either build account has a Firebase configuration, set `FIELD_CATCH_BROKER=local` on that machine before building for this test.

1. From the repository root run `cargo run --locked -p field-catch-broker`. Leave it running for both players. Fields expire after an hour.
2. Run `adb -s <android-serial> reverse tcp:8787 tcp:8787`. When the iPhone simulator is on another Mac, run `ssh -NT -R 127.0.0.1:8787:127.0.0.1:8787 <mac-user>@<mac-host>` on the signaling computer. An iPhone simulator on the signaling computer can reach the service directly.
3. Build Android with `./scripts/build-samples-android.ps1`. Install the signed Field Catch APK for the emulator, or use the Field Catch Gradle debug variant. Launch `com.erosion.fieldcatch/.FieldCatchActivity`.
4. On the Mac run `./scripts/build-ios.sh` and run the **FieldCatch** scheme in Xcode. Create a Field on one device and join with its two short words and one digit (for example, `oak leaf 7`) on the other.
5. For simulated movement, set the catcher's location in the emulator or simulator. Supply successive timestamped fixes as the catcher moves. On Android use `adb emu geo fix LONGITUDE LATITUDE`. Fresh fixes require full precision and accuracy of 10 metres or better.

The default local endpoint supplies STUN only. Port forwarding carries signaling traffic. WebRTC still needs a viable network path between the peers.

## Use a physical iPhone on the development LAN

Set the FieldCatch Xcode build setting `FIELD_CATCH_DEVICE_BROKER` to the reachable HTTP endpoint for the test broker, such as `http://your-mac.local:8788`, and rebuild. The URL overrides the bundled endpoint for this build. Put the phone and the broker host on the same private LAN and allow Local Network access on the iPhone. Both players must reach the same broker process. The local Rust service listens on loopback; for LAN testing, forward a private LAN port to that listener and restrict access to the test subnet. A loopback address in the physical iPhone app points to the phone itself. Leave the override empty for the Firebase configuration below.

## Choose a signaling broker

Android and iOS automatically select Firebase when the build account has `~/.config/erosion/field-catch-firebase.json`. Without that file, they select the local broker. A present but invalid configuration fails the build. For local signaling, start the server with `cargo run --locked -p field-catch-broker` and follow the simulator instructions above. Use the same broker process for both players.

Copy the [Firebase configuration template](service/field-catch-firebase.example.json) to `~/.config/erosion/field-catch-firebase.json` on each build machine (under `%USERPROFILE%\.config\erosion\` on Windows). Fill in the three project values at the top of the private copy. If you already have this file, open it directly.

| Firebase console value | Config field |
| --- | --- |
| Project ID | `projectId` |
| Web app `apiKey` | `webApiKey` |
| Realtime Database `databaseURL` | `databaseUrl` |

The [database rule set](service/database.rules.json) is ready to paste into **Realtime Database → Rules** for the instance named in `databaseUrl`. It uses each player's authenticated Firebase UID to determine room access.

To override automatic selection, set `$env:FIELD_CATCH_BROKER` in PowerShell, pass `FIELD_CATCH_BROKER` to the Mac scripts, or set it in Xcode. The supported overrides are `local` and `firebase`. Clear the override to resume automatic selection. Regenerate the project with XcodeGen after updating the checkout. Rebuild and reinstall both apps after switching modes. The iPhone's `FIELD_CATCH_DEVICE_BROKER` override applies in local mode.

## Use Firebase Spark for phones on separate networks

1. In the Firebase console, create a dedicated project and leave it on **Spark**. In **Authentication → Sign-in method**, enable **Anonymous**. In **Realtime Database**, create an instance in **Locked mode** and copy its HTTPS URL. Register a web app in **Project settings** to copy the Firebase web API key.
2. In Realtime Database’s **Rules** tab, paste and publish [database.rules.json](service/database.rules.json). If you prefer the Firebase CLI, run `firebase deploy --project YOUR_PROJECT_ID --only database` from `samples/field-catch/service`.
3. Save the instance URL, project ID, and Firebase web API key in the private home-directory file above. Use the same Firebase project on both build machines, then rebuild and install both apps.
4. Disconnect the Pixel from USB, disable its Wi-Fi, and leave the iPhone on a separate network. Create a fresh Field on one phone, copy the code, and join from the other. If Field creation and joining work but the app stays on Connecting, check whether the networks permit a direct WebRTC path.

Spark uses anonymous Firebase IDs and Realtime Database for signaling. Only the host and the first guest to claim the slot can read signals. Each role has its own bounded mailbox, and Fields expire after about an hour. New Spark Fields use two short words and one digit. If the code is already in use, the app tries another code. Existing longer invites still work. Expired records are inaccessible to players and remain in storage until an administrator removes them in the database console. Gameplay and media use direct WebRTC with STUN.

Run `python samples/field-catch/service/test_spark.py` against a local Realtime Database emulator listening on port 9198. Start the downloaded emulator JAR with `java -jar /path/to/firebase-database-emulator.jar --host 127.0.0.1 --port 9198`. The test writes rules and resets data in its local `demo-field-catch` namespace. To use the Firebase CLI, start `firebase emulators:start --only database --project demo-field-catch` from `samples/field-catch/service` and set `FIELD_CATCH_DATABASE_TEST_PORT=9000` for the test.

## Optional Cloud Functions broker on Blaze

Create a Firebase project with Firestore, anonymous authentication and billing for Functions. From `service/functions` install the pinned dependencies with `npm ci`. From `service`, run `firebase deploy --project YOUR_PROJECT_ID --only functions,firestore:rules`.

For the Functions broker, use the same home-directory config and Firebase build mode. Set the Firebase project ID, web API key and function region, and omit `databaseUrl`. Rebuild both apps. The broker supplies a public STUN server for direct WebRTC connections. Networks that block all direct paths cannot connect. After creating a Field, tap the **Field:** row, paste it into a message, and return to Field Catch. The other player can paste the code into the join field or type it using spaces or hyphens. Updated apps also accept original eight-character codes. Existing three-word invites still work. New compact invites require the updated broker; it allocates an unused eight-character ID from the compact range.

## Checks

Run `cargo test --locked -p sample-field-catch` for scoring and GPS rules. The FieldCatch Xcode scheme includes a lobby test and an opt-in cross-device join test. Start an Android Field and run the scheme tests with `TEST_RUNNER_FIELD_CATCH_ROOM` set to its code. For a full simulated throw, run `xcrun simctl privacy <simulator-id> grant location com.erosion.fieldcatch` and `xcrun simctl location <simulator-id> set 37.77490,-122.41940`. Set `TEST_RUNNER_FIELD_CATCH_PLAY=1` alongside the Field code. When the Android host displays the aiming controls, tap the **Kick** icon at the default north bearing and minimum power. The test moves the iPhone, checks the score and role swap, backgrounds the game and verifies that the same score returns. Run `cargo test --locked -p field-catch-broker` to check signaling membership and message delivery separately.

On November 21, 2026 the Android API 35 emulator and iOS 26.5 simulator passed that round-trip test over direct WebRTC using local signaling. The workspace Rust tests and local signaling test also passed.

To exercise AR mount disposal on an iPhone in a paired Field, run the cross-device join test with `TEST_RUNNER_FIELD_CATCH_PLAY=1` and `TEST_RUNNER_FIELD_CATCH_AR_REENTRY=1`. Leave the Android kicker on the aiming screen. The test uses a simulated location, opens AR twice, toggles sharing, backgrounds the second visit, and returns to the map. Visible alignment and distance still require moving a physical camera in a well-lit space.

For hardware acceptance, check two-way audio/video, tilt calibration, denial and withdrawal of location permission, outdoor catch detection and a full six-turn match across Wi-Fi and cellular using a direct connection.

## AR during the checkpoint

After **Ready to catch**, tap **View in AR**. Hold the phone upright and turn toward the edge arrow to find the resting ball. As your partner kicks, follow the ball with the camera. A flag and catch ring appear at touchdown. **Back to map** keeps the current turn. AR placement requires a fresh precise location, a reliable heading and camera tracking.

To check Android camera teardown on an ARCore phone, build the debug and test APKs with the Gradle tasks `:app:assembleDebug` and `:app:assembleDebugAndroidTest` and the flag `-ParCameraTest`. Install both APKs and allow camera access in Field Catch. Run `adb shell am instrument -w com.erosion.fieldcatch.test/com.erosion.fieldcatch.ArCameraProbe`. The check opens the rear camera three times, draws and clears a projected landing flag, and verifies that each exit releases the Filament camera renderable. The check also verifies horizontal plane detection is enabled and the Sceneform plane mesh renderer is disabled. It runs locally without a peer.

### Earlier two-ball checkpoint verification

A physical Pixel kicked to an iPhone simulator with injected GPS. Two separate rounds used the soccer ball and beach ball at minimum power. In each round, the simulator checked that distance was hidden before kickoff, observed touchdown, walked into the zone, and retained the new score after backgrounding. The Pixel showed turn two with one catch. Rust replay tests also alternate roles through all six turns and verify that a pre-landing packet contains no landing coordinate. Outdoor tuning with two physical players is still open.

### Historical verification on main (protocol v2)

The deterministic two-peer replay covers all six turns, including cancellation and a final miss. In the cross-platform app test, an Android emulator hosted the Field and threw. The iPhone simulator joined, entered the AR fallback, returned to the map, and scored with injected GPS. Both peers reached `Turn 2 of 6 · 1 caught`; the simulator kept the score after backgrounding. A separate simulator run received video frames from the Android emulator. The updated physical Pixel 10 Pro and iPhone also joined the same Field and started turn one.

### Historical AR branch verification

On November 22, 2026 all five Android release APKs and all five iOS simulator apps built. APK contents and linked iOS frameworks confirmed that Field Catch alone includes ARCore libraries or links ARKit. Rust tests cover east/north displacement, antimeridian crossing, the arc at launch, apex and landing, late entry, GPS scoring, and camera restoration with the original turn preserved.

The Android API 35 emulator threw to the iOS 26.5 simulator over WebRTC using local signaling and injected GPS. The catcher opened AR, returned to the map and scored. The simulator suite checked both unsupported tracking and explicitly denied camera access in separate rounds. Backgrounding and reopening preserved the score. To repeat the denial case, run `xcrun simctl privacy <simulator-id> revoke camera com.erosion.fieldcatch` and add `TEST_RUNNER_FIELD_CATCH_DENIED=1` to the cross-device test command. For the unsupported-tracking case reset camera privacy and omit that variable.

A second cross-device test swapped roles. The Android catcher opened AR before the return throw, saw the unsupported-device message and returned to the map. The iPhone threw, Android scored using a simulated GPS provider, and the iPhone verified turn three with two catches before and after backgrounding. To repeat, set `TEST_RUNNER_FIELD_CATCH_RETURN_THROW=1` alongside the play and Field variables. On turn two, give Android a precise fix at 37.77490, -122.41940 and ready up. The iOS test allows 25 seconds for the Android player to open AR and return. After landing, send successive fixes at latitudes 37.775035 and 37.775060 at the same longitude, more than one second apart. Their separation exceeds the Android location listener’s two-metre movement threshold.

**Physical acceptance remains open.** Use an ARKit iPhone and an ARCore Android phone in an open area. Alternate catcher roles. Check pre-throw entry, mid-flight entry, ball direction after turning away and back, decreasing walking distance, ground-ring placement, and matching scores after a catch. Repeat with an incoming call during AR. Verify that declining keeps AR open and accepting releases the rear camera for the call. End video and reopen AR. Interrupt tracking and leave or background the catcher while AR is active. Check that the rear camera is released and the next player can enter AR.
