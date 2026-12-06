import XCTest

final class GalleryNavigationTests: XCTestCase {
  func testLayoutInsets() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["button/layout"].tap()
    let row = app.descendants(matching: .any)["row/row"].firstMatch
    let first = app.staticTexts["text/row-A"]
    let baseline = app.staticTexts["text/column-A"]
    XCTAssertTrue(first.waitForExistence(timeout: 5))
    XCTAssertEqual(row.frame.minX - baseline.frame.minX, 4, accuracy: 1)
    XCTAssertEqual(first.frame.minX - row.frame.minX, 6, accuracy: 1)
    XCTAssertEqual(first.frame.minY - row.frame.minY, 12, accuracy: 1)
    XCTAssertEqual(row.frame.maxY - first.frame.maxY, 8, accuracy: 1)
  }

  func testPluginControls() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["button/plugin-controls"].tap()
    let count = app.buttons["button/increment"]
    app.buttons["button/buy-boots"].tap()
    XCTAssertEqual(count.label, "Count: 1")
    let manual = app.webViews["plugin_control/dev.erosion.webview/webview@1/manual"]
    let link = manual.links["Try a link outside the allowed origins"]
    for _ in 0..<5 where !link.isHittable { manual.swipeUp() }
    XCTAssertTrue(link.isHittable)
    let before = link.frame.midY - manual.frame.minY
    count.tap()
    XCTAssertEqual(count.label,"Count: 2")
    XCTAssertEqual(link.frame.midY - manual.frame.minY,before,accuracy:3)
    let carousel = app.descendants(matching:.any)["plugin_control/dev.erosion.carousel/carousel@1/products"].firstMatch
    let height = carousel.frame.height
    let next = app.buttons["Next"]
    next.tap()
    let selection = app.staticTexts["text/selection"]
    XCTAssertEqual(selection.label, "Sizing guide")
    app.buttons["button/rotate-slides"].tap()
    XCTAssertEqual(selection.label, "Sizing guide")
    let guide = app.webViews["plugin_control/dev.erosion.webview/webview@1/slide-guide"]
    XCTAssertTrue(guide.exists)
    XCTAssertEqual(carousel.frame.height,height,accuracy:1)
    guide.swipeRight()
    XCTAssertEqual(selection.label, "Field boots")
    let slide = app.buttons["button/buy-boots"]
    slide.swipeLeft()
    XCTAssertEqual(selection.label, "Sizing guide")
    app.buttons["button/remove-slide"].tap()
    XCTAssertEqual(selection.label, "Field gloves")
    let status = app.staticTexts["text/page-status"]
    func tryDocument(_ key: String, _ prefix: String) {
      let action = app.buttons["button/" + key]
      for _ in 0..<6 where !action.isHittable { app.swipeUp() }
      action.tap()
      let matches = NSPredicate(format:"label BEGINSWITH %@",prefix)
      XCTAssertEqual(XCTWaiter.wait(for:[XCTNSPredicateExpectation(predicate:matches,object:status)],timeout:6),.completed)
    }
    tryDocument("test-load-error","Could not load:")
    tryDocument("test-redirect","Blocked https://example.invalid/blocked")
    app.navigationBars.buttons.element(boundBy:0).tap()
    app.buttons["button/plugin-controls"].tap()
    XCTAssertEqual(count.label, "Count: 0")
  }
  func testBatteryMonitorLifetime() {
    let app = XCUIApplication()
    app.launch()
    let device = app.buttons["button/device"]
    func open() {
      for _ in 0..<8 where !device.isHittable { app.swipeUp() }
      device.tap()
    }
    open()
    let result = app.staticTexts["text/battery-result"]
    let start = app.buttons["button/battery-start"]
    func expectReading() {
      let reading = NSPredicate(format:"label CONTAINS %@ OR label CONTAINS %@", "%", "Unknown charge level")
      XCTAssertEqual(XCTWaiter.wait(for:[XCTNSPredicateExpectation(predicate:reading,object:result)],timeout:6),.completed)
    }
    start.tap()
    expectReading()
    XCUIDevice.shared.press(.home)
    app.activate()
    expectReading()
    app.buttons["button/battery-stop"].tap()
    XCTAssertEqual(result.label,"Stopped")
    start.tap()
    expectReading()
    app.navigationBars.buttons.element(boundBy:0).tap()
    open()
    XCTAssertEqual(result.label,"Stopped")
  }
  // The iPhone simulator address book includes the synthetic contact John Appleseed.
  func testContactPicker() {
    let app = XCUIApplication()
    app.launch()
    let device = app.buttons["button/device"]
    for _ in 0..<8 where !device.isHittable { app.swipeUp() }
    device.tap()
    checkPicker(in: app)
  }

  private func checkPicker(in app: XCUIApplication) {
    let choose = app.buttons["button/pick-contact"]
    for _ in 0..<8 where !choose.isHittable { app.swipeUp() }
    choose.tap()
    let result = app.staticTexts["text/contact-result"]
    #if targetEnvironment(simulator)
    let contact = app.cells.matching(NSPredicate(format: "label BEGINSWITH %@", "John Appleseed")).firstMatch
    XCTAssertTrue(contact.waitForExistence(timeout: 8))
    contact.coordinate(withNormalizedOffset: CGVector(dx: 0.35, dy: 0.5)).tap()
    XCTAssertTrue(result.waitForExistence(timeout: 5))
    let selected = NSPredicate(format: "label CONTAINS %@", "John Appleseed")
    XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: selected, object: result)], timeout: 5), .completed)
    choose.tap()
    #endif
    let close = app.navigationBars.buttons.matching(NSPredicate(format: "label IN %@", ["Cancel", "Close"])).firstMatch
    XCTAssertTrue(close.waitForExistence(timeout: 5))
    close.tap()
    XCTAssertTrue(result.waitForExistence(timeout: 5))
    let canceled = NSPredicate(format: "label == %@", "Selection canceled.")
    XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: canceled, object: result)], timeout: 5), .completed)
  }

  func testStaticCharts() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["button/static-charts"].tap()
    XCTAssertTrue(app.staticTexts["text/temperature-readings"].label.contains("Wed 21 °C"))
    XCTAssertTrue(app.staticTexts["text/rainfall-readings"].label.contains("Wed 8 mm"))
    app.scrollViews.firstMatch.swipeUp()
    XCTAssertTrue(app.staticTexts["text/wind-readings"].label.contains("Coast 32 km/h"))
    XCTAssertTrue(app.staticTexts["text/conditions-readings"].label.contains("Clear 4"))
    let area = app.descendants(matching: .any)["canvas/area-plot"]
    for _ in 0..<10 {
      if area.isHittable { break }
      app.scrollViews.firstMatch.swipeUp()
    }
    XCTAssertTrue(area.isHittable)
    func capture(_ element: XCUIElement, _ name: String) {
      let attachment = XCTAttachment(screenshot: element.screenshot())
      attachment.name = name
      attachment.lifetime = .keepAlways
      add(attachment)
    }
    capture(area, "Area with forecast")
    let surface = app.descendants(matching: .any)["canvas/surface-plot"]
    for _ in 0..<15 {
      if surface.isHittable { break }
      app.scrollViews.firstMatch.swipeUp()
    }
    XCTAssertTrue(surface.isHittable)
    capture(surface, "Surface with raster scale")
    XCTAssertTrue(app.staticTexts["text/surface-readings"].label.contains("25 m"))
    app.navigationBars.buttons.element(boundBy: 0).tap()
    XCTAssertTrue(app.buttons["button/static-charts"].exists)
  }

  func testExplorePriceHistory() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["button/monitor"].tap()
    let count = app.staticTexts["text/batch-count"]
    let ready = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
      (Int(count.label.components(separatedBy: " ").last ?? "") ?? 0) >= 8
    }, object: nil)
    XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 16), .completed)
    app.buttons["button/toggle-feed"].tap()
    let chart = app.descendants(matching: .any)["canvas/aldr-chart"]
    XCTAssertTrue(chart.label.contains("ALDR price history"))
    let value = app.staticTexts["text/chart-value"]
    chart.coordinate(withNormalizedOffset: CGVector(dx: 0.45, dy: 0.5)).tap()
    XCTAssertTrue(value.label.hasPrefix("Selected"))
    let selected = value.label
    app.buttons["button/previous-sample"].tap()
    XCTAssertNotEqual(value.label, selected)
    app.buttons["button/next-sample"].tap()
    XCTAssertEqual(value.label, selected)
    let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    screenshot.name = "ALDR price history"
    screenshot.lifetime = .keepAlways
    add(screenshot)
    app.buttons["button/toggle-feed"].tap()
    Thread.sleep(forTimeInterval: 2.1)
    XCTAssertEqual(value.label, selected)
    app.navigationBars.buttons.element(boundBy: 0).tap()
    app.buttons["button/monitor"].tap()
    XCTAssertTrue(app.staticTexts["text/chart-empty"].exists || (value.exists && value.label.hasPrefix("Latest")))
  }

  func testLiveMonitor() {
    let app = XCUIApplication()
    app.launch()
    let monitor = app.buttons["button/monitor"]
    monitor.tap()
    let count = app.staticTexts["text/batch-count"]
    let toggle = app.buttons["button/toggle-feed"]
    func waitForChange(from previous: String) {
      let changed = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label != %@", previous), object: count)
      XCTAssertEqual(XCTWaiter.wait(for: [changed], timeout: 6), .completed)
    }
    waitForChange(from: "Batches received: 0")
    toggle.tap()
    let paused = count.label
    XCUIDevice.shared.press(.home)
    app.activate()
    Thread.sleep(forTimeInterval: 1.3)
    XCTAssertEqual(count.label, paused)
    toggle.tap()
    waitForChange(from: paused)
    XCUIDevice.shared.press(.home)
    app.activate()
    waitForChange(from: count.label)
    app.navigationBars.buttons.element(boundBy: 0).tap()
    monitor.tap()
    XCTAssertEqual(count.label, "Batches received: 0")
  }

  func testEditorSurvivesCancelledBackAndDiscardsOnCompletedBack() {
    let app = XCUIApplication()
    app.launch()
    app.buttons["button/projects"].tap()
    app.buttons["button/project-0"].tap()
    app.buttons["button/edit-task"].tap()
    let draft = app.textFields["field/task-draft"]
    draft.tap()
    draft.typeText("x")
    let changed = draft.value as? String
    XCTAssertNotEqual(changed, "Plant the seedlings")

    let edge = app.coordinate(withNormalizedOffset: CGVector(dx: 0.002, dy: 0.35))
    func drag(to fraction: CGFloat) {
      let end = app.coordinate(withNormalizedOffset: CGVector(dx: fraction, dy: 0.35))
      edge.press(forDuration: 0.1, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.4)
    }
    drag(to: 0.12)
    XCTAssertTrue(draft.exists)
    XCTAssertEqual(draft.value as? String, changed)
    drag(to: 0.85)
    let edit = app.buttons["button/edit-task"]
    XCTAssertTrue(edit.waitForExistence(timeout: 5))
    edit.tap()
    XCTAssertEqual(draft.value as? String, "Plant the seedlings")
  }
}
