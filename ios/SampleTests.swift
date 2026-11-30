import AVKit
import UIKit
import XCTest

private final class MotionFrames: NSObject {
  var intervals: [Double] = []
  private var previous: CFTimeInterval?
  @objc func frame(_ link: CADisplayLink) {
    if let previous { intervals.append(1000 * (link.timestamp - previous)) }
    previous = link.timestamp
  }
}

final class SampleTests: XCTestCase {
  @MainActor
  func testGalleryUtilityButtonInsets() async throws {
    guard Bundle.main.object(forInfoDictionaryKey:"RustApp") as? String == "gallery" else { throw XCTSkip("Gallery only") }
    let window = try XCTUnwrap(UIApplication.shared.windows.first(where: { $0.isKeyWindow }))
    let nav = try XCTUnwrap(window.rootViewController as? UINavigationController)
    let home = try XCTUnwrap(nav.topViewController)
    (try XCTUnwrap(try element("button/device", in:home) as? UIButton)).sendActions(for:.touchUpInside)
    try await Task.sleep(nanoseconds:500_000_000)
    let utilities = try XCTUnwrap(nav.topViewController)
    window.layoutIfNeeded()
    for key in ["copy", "haptic", "protect"] {
      let button = try XCTUnwrap(try element("button/"+key, in:utilities) as? UIButton)
      button.layoutIfNeeded()
      let title = try XCTUnwrap(button.titleLabel)
      XCTAssertGreaterThanOrEqual(title.frame.minX, 7.5)
      XCTAssertGreaterThanOrEqual(button.bounds.width - title.frame.maxX, 7.5)
    }
    nav.popViewController(animated:false)
    try await Task.sleep(nanoseconds:500_000_000)
  }

  private func all(_ view: UIView) -> [UIView] { [view] + view.subviews.flatMap(all) }
  private func element(_ id: String, in controller: UIViewController) throws -> UIView {
    try XCTUnwrap(all(controller.view).first { $0.accessibilityIdentifier == id }, id)
  }

  @MainActor
  func testGalleryMotion() async throws {
    guard Bundle.main.object(forInfoDictionaryKey:"RustApp") as? String == "gallery" else { throw XCTSkip("Gallery only") }
    let window = try XCTUnwrap(UIApplication.shared.windows.first(where: { $0.isKeyWindow }))
    let nav = try XCTUnwrap(window.rootViewController as? UINavigationController)
    let index = try XCTUnwrap(nav.topViewController)
    (try XCTUnwrap(try element("button/motion", in:index) as? UIButton)).sendActions(for:.touchUpInside)
    try await Task.sleep(nanoseconds:350_000_000)
    let page = try XCTUnwrap(nav.topViewController)
    let first = try element("text/first", in:page)
    let card = try element("text/card", in:page)
    let editor = try XCTUnwrap(try element("field/motion-draft", in:page) as? UITextField)
    XCTAssertTrue(editor.becomeFirstResponder())
    editor.text = "draft"
    editor.sendActions(for:.editingChanged)
    let caret = try XCTUnwrap(editor.position(from:editor.beginningOfDocument, offset:2))
    editor.selectedTextRange = editor.textRange(from:caret,to:caret)
    func tap(_ key:String) throws {
      (try XCTUnwrap(try element("button/"+key, in:page) as? UIButton)).sendActions(for:.touchUpInside)
    }
    try tap("animate")
    XCTAssertNotNil(try element("text/notice", in:page))
    XCTAssertTrue(editor.isFirstResponder)
    XCTAssertEqual(editor.offset(from:editor.beginningOfDocument, to:try XCTUnwrap(editor.selectedTextRange).start), 2)
    try tap("pulse")
    if !UIAccessibility.isReduceMotionEnabled { XCTAssertNotNil(card.layer.animation(forKey:"erosion.feedback")) }
    try tap("shake")
    try tap("animate")
    XCTAssertFalse(all(page.view).contains { $0.accessibilityIdentifier == "text/notice" })
    try tap("animate")
    XCTAssertTrue(first === (try element("text/first", in:page)))
    XCTAssertTrue(card === (try element("text/card", in:page)))
    try await Task.sleep(nanoseconds:500_000_000)
    XCTAssertEqual(card.alpha, 0.75, accuracy:0.01)
    XCTAssertNil(card.layer.animation(forKey:"erosion.feedback"))
    let initial = UIView.areAnimationsEnabled
    defer { UIView.setAnimationsEnabled(initial) }
    for enabled in [true, false] {
      UIView.setAnimationsEnabled(enabled)
      let frames = MotionFrames()
      let link = CADisplayLink(target:frames, selector:#selector(MotionFrames.frame(_:)))
      link.add(to:.main, forMode:.common)
      for _ in 0..<12 {
        try tap("animate")
        try tap("pulse")
        if !enabled { XCTAssertNil(card.layer.animation(forKey:"erosion.feedback")) }
        try await Task.sleep(nanoseconds:400_000_000)
      }
      link.invalidate()
      let times = frames.intervals.sorted()
      XCTAssertFalse(times.isEmpty)
      if !times.isEmpty {
        print("Gallery motion enabled=\(enabled) display intervals=\(times.count) medianMs=\(times[times.count / 2]) p95Ms=\(times[Int(ceil(Double(times.count) * 0.95)) - 1])")
      }
    }
    nav.popToViewController(index, animated:false)
    try await Task.sleep(nanoseconds:500_000_000)
  }

  @MainActor
  func testInstalledSample() async throws {
    let window = try XCTUnwrap(UIApplication.shared.windows.first(where: { $0.isKeyWindow }))
    let nav = try XCTUnwrap(window.rootViewController as? UINavigationController)
    let root = try XCTUnwrap(nav.topViewController)
    let kind = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey:"RustApp") as? String)
    func tap(_ key: String, in page: UIViewController) throws {
      let button = try XCTUnwrap(try element("button/"+key,in:page) as? UIButton)
      button.sendActions(for:.touchUpInside)
    }
    switch kind {
    case "gallery":
      let field = try element("field/search",in:root)
      try tap("device",in:root)
      let clipboardShown = XCTNSPredicateExpectation(predicate:NSPredicate { _,_ in
        guard let page = nav.topViewController else { return false }
        return self.all(page.view).contains { $0.accessibilityIdentifier == "button/copy" }
      },object:nil)
      await fulfillment(of:[clipboardShown],timeout:5)
      let utilities=try XCTUnwrap(nav.topViewController)
      for (key,section,expected) in [("copy","clipboard","Copied “Gallery sample”."),("store","storage","Sample saved."),("read","storage","Stored value: Gallery sample"),("paste","clipboard","Clipboard text: Gallery sample"),("delete","storage","Sample deleted."),("read","storage","No stored value returned.")] {
        try tap(key,in:utilities)
        let changed=XCTNSPredicateExpectation(predicate:NSPredicate { _,_ in
          let label = self.all(utilities.view).first { $0.accessibilityIdentifier == "text/"+section+"-result" } as? UILabel
          return label?.text == expected
        },object:nil)
        await fulfillment(of:[changed],timeout:8)
      }
      XCTAssertEqual((try element("text/clipboard-result",in:utilities) as? UILabel)?.text,"Clipboard text: Gallery sample")
      try tap("paste",in:utilities)
      nav.popViewController(animated:false)
      try await Task.sleep(nanoseconds:200_000_000)
      try tap("device",in:root)
      let reopened = try XCTUnwrap(nav.topViewController)
      try await Task.sleep(nanoseconds:350_000_000)
      XCTAssertFalse(all(reopened.view).contains { $0.accessibilityIdentifier == "text/clipboard-result" })
      nav.popViewController(animated:false)
      try await Task.sleep(nanoseconds:200_000_000)
      try tap("accent",in:root)
      XCTAssertTrue(field === (try element("field/search",in:root)))
      try tap("inputs",in:root)
      let form = try XCTUnwrap(nav.topViewController)
      XCTAssertTrue(try element("slider/slider",in:form) is UISlider)
      XCTAssertTrue(try element("progress/progress",in:form) is UIProgressView)
      XCTAssertTrue(all(form.view).contains { $0 is UIDatePicker })
      try await Task.sleep(nanoseconds:500_000_000)
      nav.popViewController(animated:true)
      let homeShown = XCTNSPredicateExpectation(predicate:NSPredicate { _,_ in
        nav.topViewController === root && nav.transitionCoordinator == nil
      },object:nil)
      await fulfillment(of:[homeShown],timeout:5)
      try tap("layout",in:root)
      let layoutShown = XCTNSPredicateExpectation(predicate:NSPredicate { _,_ in
        guard let page = nav.topViewController else { return false }
        return self.all(page.view).contains { $0.accessibilityIdentifier == "flow/wrap" }
      },object:nil)
      await fulfillment(of:[layoutShown],timeout:5)
      let appearance = try XCTUnwrap(nav.topViewController)
      let flow = try element("flow/wrap",in:appearance)
      let first = try XCTUnwrap(flow.subviews.first)
      let last = try XCTUnwrap(flow.subviews.last)
      // Measure synthetic widths outside the stack that pins this view to the phone.
      flow.removeFromSuperview()
      flow.translatesAutoresizingMaskIntoConstraints = true
      window.addSubview(flow)
      defer { flow.removeFromSuperview() }
      for width in [CGFloat(150), CGFloat(1600)] {
        flow.frame = CGRect(x:0, y:0, width:width, height:300)
        flow.setNeedsLayout()
        flow.layoutIfNeeded()
        XCTAssertEqual(first.bounds.width, 88, accuracy: 0.5)
        XCTAssertEqual(last.frame.minY > first.frame.minY, width == 150)
        XCTAssertGreaterThanOrEqual(flow.intrinsicContentSize.height, last.frame.maxY)
      }
    case "falling-blocks":
      try tap("play",in:root)
      let page = try XCTUnwrap(nav.topViewController)
      let board = try element("canvas/board",in:page)
      try tap("left",in:page)
      try tap("drop",in:page)
      try tap("pause",in:page)
      XCTAssertEqual((try element("text/state",in:page) as? UILabel)?.text,"Paused")
      XCTAssertTrue(board === (try element("canvas/board",in:page)))
    default: XCTFail("Unknown sample \(kind)")
    }
  }
}
