import UIKit

final class BatteryMonitor: NativeSubscriptionPlugin {
  private static var watchers = 0
  private static var wasEnabled = false

  func subscribe(method: String, payload: Any?, presenter: UIViewController, sink: NativeStreamSink) -> () -> Void {
    guard method == "watch" else { sink.fail("unknown_method"); return {} }
    let device = UIDevice.current
    if Self.watchers == 0 {
      Self.wasEnabled = device.isBatteryMonitoringEnabled
      device.isBatteryMonitoringEnabled = true
    }
    Self.watchers += 1
    func publish() {
      let level = device.batteryLevel
      let percent: Any = level < 0 ? NSNull() as Any : Int((level * 100).rounded())
      let state = device.batteryState
      let charging: Any = state == .unknown ? NSNull() as Any : (state == .charging || state == .full)
      sink.emit(["percent":percent,"charging":charging])
    }
    let center = NotificationCenter.default
    let tokens = [UIDevice.batteryLevelDidChangeNotification, UIDevice.batteryStateDidChangeNotification].map {
      center.addObserver(forName:$0, object:device, queue:.main) { _ in publish() }
    }
    publish()
    return {
      tokens.forEach { center.removeObserver($0) }
      Self.watchers -= 1
      if Self.watchers == 0 { device.isBatteryMonitoringEnabled = Self.wasEnabled }
    }
  }
}
