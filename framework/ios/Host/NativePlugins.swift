import UIKit

/// Handlers are created per attachment. Call the completion on the main thread.
protocol NativePlugin {
  func start(method: String, payload: Any?, presenter: UIViewController,
             complete: @escaping (Object) -> Void) -> () -> Void
}

protocol NativePluginRegistry {
  static func handlers() -> [String: NativePlugin]
  static func controls() -> [String: PluginControlFactory]
}
extension NativePluginRegistry {
  static func controls() -> [String: PluginControlFactory] { [:] }
}

final class NativePlugins {
  private var closed = false
  func attach() { closed = false }
  private let handlers = (NSClassFromString("ErosionGeneratedPlugins") as? NativePluginRegistry.Type)?.handlers() ?? [:]
  private var active: [Int: () -> Void] = [:]

  func start(_ request: Object, id: Int, presenter: UIViewController, send: @escaping (Object) -> Void) {
    guard !closed else { return }
    guard let library = request["library"] as? String, let method = request["method"] as? String,
          let plugin = handlers[library] else { send(["status":"unavailable"]); return }
    active[id] = {}
    let cleanup = plugin.start(method: method, payload: request["payload"], presenter: presenter) { [weak self] outcome in
      guard self?.active.removeValue(forKey: id) != nil else { return }
      switch outcome["status"] as? String {
      case "plugin" where outcome["payload"] != nil && JSONSerialization.isValidJSONObject(outcome):
        send(outcome)
      case "canceled", "failed", "busy", "denied", "unavailable":
        send(["status":outcome["status"]!])
      default: send(["status":"failed"])
      }
    }
    if active[id] != nil { active[id] = cleanup }
  }

  private let scheduler = NativeStreamScheduler()
  private var streams: [Int: NativeStreamSink] = [:]
  func subscribe(_ source: Object, id: Int, latest: Bool, presenter: UIViewController,
                 builtin: ((NativeStreamSink) -> () -> Void)?, send: @escaping (Object) -> Void) {
    guard !closed else { return }
    let sink = NativeStreamSink(latest: latest, enqueue:scheduler.enqueue) { [weak self] frame in
      if frame["kind"] as? String != "next" { self?.streams.removeValue(forKey: id) }
      send(["status":"stream","event":frame])
    }
    streams[id] = sink
    if let builtin { sink.install(builtin(sink)); return }
    guard let plugin = handlers[source["library"] as? String ?? ""] as? NativeSubscriptionPlugin else {
      sink.unavailable(); return
    }
    sink.install(plugin.subscribe(method: source["method"] as? String ?? "", payload: source["payload"],
                                  presenter: presenter, sink: sink))
  }
  func cancel(_ id: Int) { streams.removeValue(forKey: id)?.cancel(); active.removeValue(forKey: id)?() }
  func close() { closed = true; for id in Array(active.keys) + Array(streams.keys) { cancel(id) } }
}

protocol NativeSubscriptionPlugin: NativePlugin {
  func subscribe(method: String, payload: Any?, presenter: UIViewController, sink: NativeStreamSink) -> () -> Void
}
extension NativeSubscriptionPlugin {
  func start(method: String, payload: Any?, presenter: UIViewController,
             complete: @escaping (Object) -> Void) -> () -> Void {
    complete(["status":"unavailable"])
    return {}
  }
}

/// One main-queue wake per attachment. Each queued closure drains one ready handle.
private final class NativeStreamScheduler {
  private let lock = NSLock()
  private var ready: [() -> Void] = []
  private var scheduled = false
  func enqueue(_ work: @escaping () -> Void) {
    lock.lock()
    ready.append(work)
    let wake = !scheduled
    scheduled = true
    lock.unlock()
    if wake { DispatchQueue.main.async { self.turn() } }
  }
  private func turn() {
    lock.lock()
    let task = ready.removeFirst()
    lock.unlock()
    task()
    lock.lock()
    scheduled = !ready.isEmpty
    let more = scheduled
    lock.unlock()
    if more { DispatchQueue.main.async { self.turn() } }
  }
}

/// Thread-safe ingress. A main-queue turn delivers up to eight frames for this invocation.
final class NativeStreamSink {
  private let lock = NSLock()
  private let latest: Bool
  private let send: (Object) -> Void
  private var items: [Object] = []
  private var terminal: Object?
  private var scheduled = false
  private var closed = false
  private var cleanup: (() -> Void)?

  private let enqueue: (@escaping () -> Void) -> Void
  init(latest: Bool, enqueue: @escaping (@escaping () -> Void) -> Void, send: @escaping (Object) -> Void) {
    self.enqueue = enqueue
    self.latest = latest
    self.send = send
  }
  func emit(_ value: Any) { accept(["kind":"next","value":value], item: true) }
  func finish() { accept(["kind":"finished"]) }
  func fail(_ error: Any) { accept(["kind":"failed","value":error]) }
  func unavailable() { accept(["kind":"unavailable"]) }
  private func accept(_ frame: Object, item: Bool = false) {
    lock.lock()
    defer { lock.unlock() }
    guard !closed, terminal == nil else { return }
    if !JSONSerialization.isValidJSONObject(frame) { terminal = ["kind":"invalid_payload"] }
    else if !item { terminal = frame }
    else if latest { items = [frame] }
    else if items.count == 128 { terminal = ["kind":"overflow"] }
    else { items.append(frame) }
    if !scheduled {
      scheduled = true
      enqueue { self.drain() }
    }
  }
  private func drain() {
    for _ in 0..<8 {
      lock.lock()
      if closed { lock.unlock(); return }
      let stop = terminal == nil ? nil : cleanup
      if terminal != nil { cleanup = nil }
      let frame: Object
      if !items.isEmpty { frame = items.removeFirst() }
      else if let terminal { frame = terminal; closed = true }
      else { scheduled = false; lock.unlock(); return }
      lock.unlock()
      stop?()
      send(frame)
    }
    enqueue { self.drain() }
  }
  func install(_ action: @escaping () -> Void) {
    lock.lock()
    let retired = closed
    if !closed { cleanup = action }
    lock.unlock()
    if retired { action() }
  }
  func cancel() {
    lock.lock()
    closed = true
    items.removeAll()
    let stop = cleanup
    cleanup = nil
    lock.unlock()
    stop?()
  }
}
