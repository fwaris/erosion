import UIKit

protocol PluginControlFactory {
  func create(_ sink: PluginControlSink) -> PluginControlMount
}

protocol PluginControlMount: AnyObject {
  var view: UIView { get }
  func update(props: Data, slots: [PluginControlSlot]) throws
  func dispose()
}

struct PluginControlSlot {
  let key: String
  let view: UIStackView
}

final class PluginControlSink {
  var deliver: ((String, Any) -> Void)?
  func emit<T: Encodable>(_ name: String, _ value: T) {
    do {
      let data = try JSONEncoder().encode(value)
      let payload = try JSONSerialization.jsonObject(with: data, options: .fragmentsAllowed)
      DispatchQueue.main.async { [weak self] in self?.deliver?(name, payload) }
    } catch { NSLog("Invalid plugin event %@: %@", name, String(describing: error)) }
  }
}

final class MountedPluginControl {
  let mount: PluginControlMount
  let sink: PluginControlSink
  var slots = [PluginControlSlot]()
  var props: Data?
  init(_ factory: PluginControlFactory, send: @escaping (String, Any) -> Void) {
    let sink = PluginControlSink()
    sink.deliver = send
    self.sink = sink
    mount = factory.create(sink)
  }
  func close() {
    guard sink.deliver != nil else { return }
    sink.deliver = nil
    mount.dispose()
  }
  deinit { close() }
}
