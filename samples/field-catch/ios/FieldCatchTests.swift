import XCTest
import CoreLocation

final class FieldCatchTests: XCTestCase {
  @MainActor private func acceptTermsIfShown(_ app: XCUIApplication) {
    let agree = app.buttons["button/accept-terms"]
    if agree.waitForExistence(timeout:1) { agree.tap() }
  }

  @MainActor func testCreateRoomWithConfiguredBroker() throws {
    guard ProcessInfo.processInfo.environment["FIELD_CATCH_CREATE_ROOM"] == "1" else {
      throw XCTSkip("Requires a running signaling broker.")
    }
    let app = XCUIApplication()
    app.launch()
    let allowNetwork = addUIInterruptionMonitor(withDescription:"Local Network") { alert in
      guard alert.label.localizedCaseInsensitiveContains("local network"),
            alert.buttons["Allow"].exists else { return false }
      alert.buttons["Allow"].tap()
      return true
    }
    defer { removeUIInterruptionMonitor(allowNetwork) }
    app.buttons["action_card/create"].tap()
    acceptTermsIfShown(app)
    let permission = XCUIApplication(bundleIdentifier:"com.apple.springboard").alerts.containing(
      NSPredicate(format:"label CONTAINS[c] %@", "local network")).firstMatch
    if permission.waitForExistence(timeout:3), permission.buttons["Allow"].exists {permission.buttons["Allow"].tap()}
    let room = app.buttons["copy_field/copy-room"]
    XCTAssertTrue(room.waitForExistence(timeout:20), app.debugDescription)
    XCTAssertNotNil(room.label.range(of:"^Field: [a-z]{3,4} [a-z]{3,4} [0-9]$",options:.regularExpression))
    let leave = app.buttons["button/leave"]
    XCTAssertTrue(leave.exists)
    let title = leave.staticTexts["Leave"].frame
    XCTAssertGreaterThanOrEqual(title.minX - leave.frame.minX, 11)
    XCTAssertGreaterThanOrEqual(leave.frame.maxX - title.maxX, 11)
    XCTAssertGreaterThanOrEqual(leave.frame.minX, room.frame.maxX - 1)
    XCTAssertLessThan(abs(leave.frame.midY - room.frame.midY), 4)
    XCTAssertFalse(app.staticTexts["text/title"].exists)
    let distance = app.buttons["dropdown/max-distance"]
    XCTAssertTrue(room.frame.insetBy(dx: -1, dy: -1).contains(room.staticTexts.firstMatch.frame),
                  "The entire field phrase must fit in the copy button")
    let caption = distance.staticTexts.firstMatch.frame
    XCTAssertTrue(distance.frame.insetBy(dx: -1, dy: -1).contains(caption),
                  "The entire distance label and value must fit in the tappable button")
    distance.tap()
    app.buttons["100 m"].tap()
    XCTAssertEqual(distance.value as? String, "100 m")
    XCTAssertTrue(app.staticTexts["text/long-range-warning"].isHittable)
    room.tap()
    XCTAssertTrue(room.exists)
    if ProcessInfo.processInfo.environment["FIELD_CATCH_VIDEO"] == "1" {
      XCTContext.runActivity(named: "Video test invite: " + room.label) { _ in }
      waitForAndroidVideo(app)
    }
  }

  @MainActor private func waitForAndroidVideo(_ app: XCUIApplication) {
    let pickup=app.buttons["call/accept"]
    guard pickup.waitForExistence(timeout:60) else { XCTFail("No incoming video call");return }
    pickup.tap()
    let video = app.descendants(matching:.any)["rtc_video/partner"].firstMatch
    let frames = XCTNSPredicateExpectation(predicate:NSPredicate(format:"value == %@", "Receiving video"), object:video)
    XCTAssertEqual(XCTWaiter.wait(for:[frames],timeout:75), .completed, app.debugDescription)
    XCTAssertGreaterThan(video.frame.height, app.frame.height * 0.5)
    for key in ["mic", "camera", "switch-camera", "end-video"] {
      let control = app.buttons["call/" + key]
      XCTAssertTrue(control.exists)
      XCTAssertFalse(control.label.isEmpty)
      XCTAssertGreaterThanOrEqual(control.frame.width, 44)
    }
    app.buttons["call/end-video"].tap()
    XCTAssertTrue(app.buttons["button/video-call"].waitForExistence(timeout:8))
  }

  @MainActor private func waitForAndroidVideoInviteAndDecline(_ app: XCUIApplication) {
    XCTAssertTrue(app.buttons["call/accept"].waitForExistence(timeout:45))
    app.buttons["call/end-video"].tap()
    XCTAssertTrue(app.navigationBars.buttons["button/video-call"].waitForExistence(timeout:8))
  }

  @MainActor func testOnlyBookOpensRules() {
    let app = XCUIApplication()
    app.launch()
    let book = app.buttons["button/rules"]
    XCTAssertTrue(book.waitForExistence(timeout: 8))
    let belowBar = app.navigationBars.firstMatch.frame.maxY + 18
    app.coordinate(withNormalizedOffset: .zero)
      .withOffset(CGVector(dx: book.frame.midX, dy: belowBar)).tap()
    XCTAssertTrue(app.buttons["action_card/create"].exists)
    book.tap()
    XCTAssertTrue(app.staticTexts["text/concept-heading"].waitForExistence(timeout: 5))
  }

  @MainActor func testLobby() {
    let app = XCUIApplication()
    app.launch()
    XCTAssertTrue(app.buttons["action_card/create"].waitForExistence(timeout: 8))
    app.buttons["button/rules"].tap()
    XCTAssertTrue(app.staticTexts["text/scoring-rule"].waitForExistence(timeout:5))
    app.buttons["button/dismiss-rules"].tap()
    XCTAssertTrue(app.buttons["action_card/create"].waitForExistence(timeout:5))
    XCTAssertFalse(app.textFields["submit_field/code"].exists)
    app.buttons["action_card/open-join"].tap()
    acceptTermsIfShown(app)
    let code=app.textFields["submit_field/code"]
    XCTAssertTrue(code.waitForExistence(timeout:5))
    code.typeText("invalid")
    XCTAssertFalse(app.buttons["button/join"].isEnabled)
    app.buttons["button/cancel-join"].tap()
    XCTAssertTrue(app.buttons["action_card/open-join"].waitForExistence(timeout:5))
    XCTAssertTrue(app.descendants(matching: .any)["map/preview-map"].firstMatch.exists)
  }

  @MainActor func testKeyboardSubmitsJoinAndAllowsEditingAfterError() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["action_card/open-join"].tap()
    acceptTermsIfShown(app)
    let code = app.textFields["submit_field/code"]
    XCTAssertTrue(code.waitForExistence(timeout:5))
    code.tap()
    code.typeText("ABC23456\n")
    let status = app.staticTexts["text/join-status"]
    XCTAssertTrue(status.waitForExistence(timeout:25), app.debugDescription)
    // The status also exists while connecting. Editing resumes after the request fails.
    let retry = app.buttons["button/join"]
    let editable = XCTNSPredicateExpectation(predicate:NSPredicate(format:"enabled == true"), object:retry)
    XCTAssertEqual(XCTWaiter.wait(for:[editable],timeout:30), .completed, app.debugDescription)
    XCTAssertEqual(code.value as? String, "ABC23456")
    code.typeText("x")
    XCTAssertEqual(code.value as? String, "ABC23456x")
    let cleared = XCTNSPredicateExpectation(predicate:NSPredicate(format:"exists == false"), object:status)
    XCTAssertEqual(XCTWaiter.wait(for:[cleared],timeout:5), .completed)
  }

  @MainActor func testThemePickerPersists() {
    let app = XCUIApplication()
    app.launch()
    let picker = app.buttons["theme-picker"]
    XCTAssertTrue(picker.waitForExistence(timeout:8))
    let initial = picker.value as? String ?? "System"
    func choose(_ name:String) {
      picker.tap()
      app.buttons[name].tap()
      XCTAssertEqual(picker.value as? String,name)
      XCTAssertTrue(app.buttons["action_card/create"].exists)
    }
    defer { choose(initial) }
    choose("Basalt")
    app.terminate()
    app.launch()
    XCTAssertEqual(picker.value as? String,"Basalt")
    choose("Chalk")
    choose("System")
  }

  // Run against the actual other app. Supply a live room via TEST_RUNNER_FIELD_CATCH_ROOM.
  @available(iOS 16.4, *)
  @MainActor func testJoinAndroidRoom() throws {
    guard let code = ProcessInfo.processInfo.environment["FIELD_CATCH_ROOM"], !code.isEmpty
    else { throw XCTSkip("Start an Android room and supply its code.") }
    continueAfterFailure = false
    let app = XCUIApplication()
    app.launch()
    app.buttons["action_card/open-join"].tap()
    acceptTermsIfShown(app)
    let field = app.textFields["submit_field/code"]
    field.tap()
    field.typeText(code+"\n")
    let round = app.staticTexts["text/round"]
    XCTAssertTrue(round.waitForExistence(timeout:45),app.debugDescription)
    XCTAssertTrue(round.label.contains("Turn 1"))
    let yours = app.staticTexts["text/your-score"].frame
    let partner = app.staticTexts["text/partner-score"].frame
    XCTAssertEqual(yours.width, partner.width, accuracy:1)
    XCTAssertEqual(yours.midY, partner.midY, accuracy:1)
    XCTAssertLessThanOrEqual(yours.maxX, partner.minX + 1)
    let bar = app.navigationBars.firstMatch
    XCTAssertTrue(bar.buttons["button/video-call"].waitForExistence(timeout:8))
    XCTAssertTrue(bar.buttons["button/mic"].exists)
    XCTAssertTrue(bar.buttons["theme-picker"].exists)
    let order = ["button/mic", "button/video-call", "button/field-menu", "theme-picker"]
    for (left, right) in zip(order, order.dropFirst()) {
      XCTAssertLessThan(bar.buttons[left].frame.midX, bar.buttons[right].frame.midX)
    }
    if ProcessInfo.processInfo.environment["FIELD_CATCH_TOOLBAR"] == "1" {
      bar.buttons["button/video-call"].tap()
      XCTAssertTrue(app.buttons["call/end-video"].waitForExistence(timeout:5))
      app.buttons["call/end-video"].tap()
      waitForAndroidVideoInviteAndDecline(app)
    }
    if ProcessInfo.processInfo.environment["FIELD_CATCH_VIDEO"] == "1" {waitForAndroidVideo(app)}
    guard ProcessInfo.processInfo.environment["FIELD_CATCH_PLAY"] == "1" else { return }
    // Android aims north at minimum power. Sample both sides of the center line to cover the gust drift.
    let latitude = 37.77490, longitude = -122.41940
    func location(_ north: Double, east: Double = 0) {
      let coordinate = CLLocationCoordinate2D(latitude: latitude+north, longitude: longitude+east)
      XCUIDevice.shared.location = XCUILocation(location: CLLocation(coordinate: coordinate,
        altitude: 0, horizontalAccuracy: 3, verticalAccuracy: 3, timestamp: Date()))
    }
    location(0)
    XCTAssertTrue(app.staticTexts["text/open-space"].exists)
    XCTAssertTrue(app.buttons["button/ready"].isEnabled)
    app.buttons["button/ready"].tap()
    let allow = XCUIApplication(bundleIdentifier:"com.apple.springboard").buttons["Allow While Using App"]
    if allow.waitForExistence(timeout:2) { allow.tap() }
    let viewAR = app.buttons["button/view-ar"]
    for step in 1...10 {
      if viewAR.exists { break }
      location(Double(step % 2)*0.000003)
      Thread.sleep(forTimeInterval:1.1)
    }
    XCTAssertTrue(viewAR.waitForExistence(timeout: 10),app.debugDescription)
    XCTAssertFalse(app.staticTexts["text/distance"].exists)
    if ProcessInfo.processInfo.environment["FIELD_CATCH_AR_REENTRY"] == "1" {
      let backToMap = app.buttons["button/map-view"]
      let share = app.buttons["button/share-ar"]
      for visit in 1...2 {
        viewAR.tap()
        let cameraPrompt = XCUIApplication(bundleIdentifier:"com.apple.springboard").alerts.firstMatch
        if cameraPrompt.waitForExistence(timeout:2),
           cameraPrompt.label.localizedCaseInsensitiveContains("camera") {
          let allowCamera = cameraPrompt.buttons.matching(NSPredicate(format:"label IN %@", ["Allow", "OK"])).firstMatch
          if allowCamera.exists { allowCamera.tap() }
        }
        XCTAssertTrue(share.waitForExistence(timeout:8))
        share.tap()
        XCTAssertTrue(app.buttons["button/share-ar"].label.localizedCaseInsensitiveContains("stop"))
        if visit == 2 {
          XCUIDevice.shared.press(.home)
          app.activate()
          // Backgrounding interrupts play and releases location and camera ownership.
          XCTAssertTrue(round.waitForExistence(timeout:15))
          XCTAssertTrue(app.buttons["button/ready"].waitForExistence(timeout:10))
        } else {
          backToMap.tap()
          XCTAssertTrue(viewAR.waitForExistence(timeout:8))
        }
        XCTAssertFalse(share.exists)
      }
      return
    }
    #if targetEnvironment(simulator)
    XCTAssertGreaterThanOrEqual(viewAR.frame.width, 167)
    XCTAssertTrue(app.frame.contains(viewAR.frame))
    viewAR.tap()
    let mapButton = app.buttons["button/map-view"]
    XCTAssertTrue(mapButton.waitForExistence(timeout:8))
    let shareButton = app.buttons["button/share-ar"]
    XCTAssertTrue(shareButton.waitForExistence(timeout:8))
    XCTAssertEqual(mapButton.frame.midY, shareButton.frame.midY, accuracy:2)
    XCTAssertLessThanOrEqual(mapButton.frame.maxX, shareButton.frame.minX + 1)
    XCTAssertTrue(app.frame.contains(shareButton.frame))
    XCTAssertTrue(app.staticTexts.matching(NSPredicate(format:"label CONTAINS[c] %@", "Back to map")).firstMatch.waitForExistence(timeout:8))
    #endif
    XCTAssertTrue(app.staticTexts["text/catch-time"].waitForExistence(timeout:40), app.debugDescription)
    XCTAssertFalse(app.staticTexts["text/ball-state"].exists)
    #if targetEnvironment(simulator)
    XCTAssertTrue(mapButton.exists)
    mapButton.tap()
    XCTAssertTrue(app.staticTexts["text/distance"].exists)
    let map = app.descendants(matching:.any)["map/field"].firstMatch
    XCTAssertGreaterThan(map.frame.height, viewAR.frame.height)
    let precision = app.staticTexts["text/gps-value"]
    XCTAssertGreaterThan(precision.frame.width, 30)
    #endif
    for east in [0.0, -0.00011, 0.00011] {
      for step in 1...4 {
        if round.label.hasPrefix("Turn 2 of 6") { break }
        location(0.00018 + Double(step)*0.000002, east:east)
        Thread.sleep(forTimeInterval:1.3)
      }
    }
    XCTAssertTrue(round.label.hasPrefix("Turn 2 of 6") && round.label.hasSuffix("1 caught"), app.debugDescription)
    if ProcessInfo.processInfo.environment["FIELD_CATCH_RETURN_THROW"] == "1" {
      let throwButton = app.buttons["icon_button/throw"]
      XCTAssertTrue(throwButton.waitForExistence(timeout:75), app.debugDescription)
      // Allow the Android catcher to exercise pre-throw AR and return to the map.
      Thread.sleep(forTimeInterval:25)
      let stick = app.descendants(matching:.any)["canvas/aim-stick"].firstMatch
      let center = stick.coordinate(withNormalizedOffset: CGVector(dx:0.5, dy:0.5))
      let north = stick.coordinate(withNormalizedOffset: CGVector(dx:0.5, dy:0.25))
      center.press(forDuration:0.15, thenDragTo:north)
      XCTAssertFalse(app.staticTexts["text/aim"].label.hasSuffix(" · 0% power"))
      center.tap()
      throwButton.tap()
      let caught = XCTNSPredicateExpectation(
        predicate:NSPredicate(format:"label BEGINSWITH %@ AND label ENDSWITH %@", "Turn 3 of 6", "2 caught"),object:round)
      XCTAssertEqual(XCTWaiter.wait(for:[caught],timeout:60),.completed)
    }
    let scoreBeforeBackground = round.label
    XCUIDevice.shared.press(.home)
    Thread.sleep(forTimeInterval:2)
    app.activate()
    XCTAssertTrue(round.waitForExistence(timeout:10), app.debugDescription)
    XCTAssertEqual(round.label, scoreBeforeBackground)
  }
}
