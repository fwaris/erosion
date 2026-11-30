#if DEBUG
import XCTest
@testable import Gallery

final class SubscriptionTests: XCTestCase {
  @MainActor func testRetiredControlCannotDeliverIntoReplacement() {
    let old = MountedPluginControl(WebviewPlugin()) { _,_ in XCTFail("Event from retired mount") }
    old.sink.emit("Loaded", "queued")
    old.close()
    old.sink.emit("Loaded", "late")
    let delivered = expectation(description:"Replacement delivers once")
    delivered.assertForOverFulfill = true
    let replacement = MountedPluginControl(WebviewPlugin()) { _,_ in delivered.fulfill() }
    replacement.sink.emit("Loaded", "current")
    wait(for:[delivered],timeout:2)
    replacement.close()
  }
  func testBurstThenOverflowYieldsToQuietSubscriber() {
    var ready: [() -> Void] = []
    var ordered: [Object] = [], latest: [Object] = []
    var stops = 0
    func enqueue(_ work: @escaping () -> Void) { ready.append(work) }
    let noisy = NativeStreamSink(latest:false, enqueue:enqueue) { ordered.append($0) }
    let quiet = NativeStreamSink(latest:true, enqueue:enqueue) { latest.append($0) }
    for i in 0..<1000 { noisy.emit(i); quiet.emit(i) }
    quiet.finish()
    quiet.fail("late")
    noisy.install { stops += 1 }
    quiet.install { stops += 1 }
    XCTAssertTrue(ordered.isEmpty)
    XCTAssertEqual(ready.count, 2)
    ready.removeFirst()()
    XCTAssertEqual(ordered.count, 8)
    ready.removeFirst()()
    XCTAssertEqual(latest.first?["value"] as? Int, 999)
    XCTAssertEqual(latest.last?["kind"] as? String, "finished")
    while !ready.isEmpty { ready.removeFirst()() }
    XCTAssertEqual(ordered.compactMap { $0["value"] as? Int }, Array(0..<128))
    XCTAssertEqual(ordered.last?["kind"] as? String, "overflow")
    noisy.cancel()
    quiet.cancel()
    XCTAssertEqual(stops, 2)

    let canceled = NativeStreamSink(latest:false, enqueue:enqueue) { _ in XCTFail("Retired sink delivered") }
    canceled.emit(1)
    canceled.finish()
    canceled.cancel()
    canceled.install { stops += 1 }
    canceled.emit(2)
    while !ready.isEmpty { ready.removeFirst()() }
    XCTAssertEqual(stops, 3)
  }
}
#endif
