import UIKit
import UserNotifications
import os

typealias Object = [String: Any]

private enum SampleAppearance: String, CaseIterable {
  case system = "System", chalk = "Chalk", basalt = "Basalt"
  static var saved: Self {
    Self(rawValue: UserDefaults.standard.string(forKey:"strata.appearance") ?? "") ?? .system
  }
  var style: UIUserInterfaceStyle {
    switch self { case .system: return .unspecified; case .chalk: return .light; case .basalt: return .dark }
  }
}

private final class LayoutWindow: UIWindow {
  var resized: ((Int) -> Void)?
  private var lastWidth = 0
  override func layoutSubviews() {
    super.layoutSubviews()
    let width = Int(bounds.width)
    guard resized != nil, width > 0, width != lastWidth else { return }
    lastWidth = width
    DispatchQueue.main.async { [weak self] in
      guard let self, self.lastWidth == width else { return }
      self.resized?(width)
    }
  }
}

@main
final class App: UIResponder, UIApplicationDelegate {}

protocol NativeHostExtension: AnyObject {
  func makeSurface(_ renderer: String) -> UIView
  func bindSurface(_ view: UIView, properties: Any)
  func videoView() -> UIView
  func detach(_ view: UIView)
  func close()
  func handle(_ effect: Object, presenter: UIViewController?, send: @escaping (Object) -> Void)
}

extension NativeHostExtension {
  func videoView() -> UIView { UIView() }
  func detach(_ view: UIView) {}
  func close() {}
  func handle(_ effect: Object, presenter: UIViewController?, send: @escaping (Object) -> Void) {}
}

class AppScene: UIResponder, UIWindowSceneDelegate, UINavigationControllerDelegate, UIAdaptivePresentationControllerDelegate, UNUserNotificationCenterDelegate {
  var window: UIWindow?
  private let navigation = UINavigationController()
  private static weak var attachedScene: AppScene?
  private var attachment: UInt64 = 0
  private func drainMessages(_ id: UInt64) {
    guard id == attachment else { return }
    let reply = call(["op":"drain","attachment":id,"base":revision])
    guard reply["idle"] as? Bool != true else { return }
    render(reply)
    // render queues platform effects on main. Let them run before the next message.
    if reply["more_messages"] as? Bool == true {
      DispatchQueue.main.async { [weak self] in self?.drainMessages(id) }
    }
  }
  private var revision = 0
  private var route = -1
  private let deviceFiles = DeviceFiles()
  private let utilities = DeviceUtilities()
  private let sessions = DeviceSessions()
  func makeHostExtension() -> NativeHostExtension? { nil }
  private lazy var hostExtension = makeHostExtension()
  private var poll: Timer?
  private var applying = false
  private var gestureSource: Int?
  private var transitioning = false
  private var deferred: Object?
  private lazy var appKind: String = {
    guard let name = Bundle.main.object(forInfoDictionaryKey:"RustApp") as? String, !name.isEmpty else {
      preconditionFailure("Missing RustApp in Info.plist")
    }
    return name
  }()
  private var speech: SpeechInput?
  private var modal: UINavigationController?
  private var samplePages: [Int:Page] = [:]

  func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
             options: UIScene.ConnectionOptions) {
    guard let windowScene = scene as? UIWindowScene else { return }
    UNUserNotificationCenter.current().delegate = self
    deviceFiles.send = { [weak self] owner,id,result in
      DispatchQueue.main.async { self?.event(["kind":"capability_result","id":id,"outcome":result],from:owner) }
    }
    let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
      .appendingPathComponent(appKind == "study" ? "tasks" : "data")
    navigation.delegate = self
    utilities.send = deviceFiles.send
    sessions.send = { [weak self] owner,id,result in
      guard let self else { return }
      if id == self.locationWatch {
        let sinks = Array(self.locationListeners.values)
        let status = result["status"] as? String ?? "failed"
        if status != "location" { self.locationWatch = nil; self.locationListeners.removeAll() }
        for sink in sinks {
          if status == "location" { sink.emit(result["fix"] ?? NSNull()) }
          else if status == "unavailable" { sink.unavailable() }
          else { sink.fail(status) }
        }
        return
      }
      if UIApplication.shared.applicationState == .background && !self.applying {
        self.event(["kind":"capability_result","id":id,"outcome":result],from:owner)
      } else { self.deviceFiles.send?(owner,id,result) }
    }
    let layoutWindow = LayoutWindow(windowScene: windowScene)
    layoutWindow.resized = { [weak self] width in
      guard let self else { return }
      self.event(["kind":"window_resized","width":width],from:self.route)
    }
    layoutWindow.overrideUserInterfaceStyle = SampleAppearance.saved.style
    window = layoutWindow
    window?.rootViewController = navigation
    window?.makeKeyAndVisible()
    var request: Object = ["op": "open", "incremental": true, "directory": folder.path, "app": appKind]
    if let data = UserDefaults.standard.data(forKey: "app.snapshot"),
       let snapshot = try? JSONSerialization.jsonObject(with: data, options: .fragmentsAllowed) {
      request["snapshot"] = snapshot
    } else if let snapshot = UserDefaults.standard.dictionary(forKey:"app.snapshot") {
      request["snapshot"] = snapshot
    }
    render(call(request))
    if let previous = AppScene.attachedScene, previous !== self { previous.plugins.close() }
    plugins.attach()
    AppScene.attachedScene = self
    attachment = erosion_attach { id in
      DispatchQueue.main.async { AppScene.attachedScene?.drainMessages(id) }
    }
    if let url = options.urlContexts.first?.url { openLink(url.absoluteString) }
    if let url = options.notificationResponse?.notification.request.content.userInfo["url"] as? String {
      openLink(url)
    }
  }

  private func openLink(_ url: String) {
    event(["kind":"open_url", "url":url], from:route)
  }

  func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
    for context in contexts { openLink(context.url.absoluteString) }
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                              withCompletionHandler completion: @escaping () -> Void) {
    DispatchQueue.main.async {
      if let url = response.notification.request.content.userInfo["url"] as? String { self.openLink(url) }
      completion()
    }
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                              withCompletionHandler completion: @escaping (UNNotificationPresentationOptions) -> Void) {
    completion([.banner, .list])
  }

  private func call(_ request: Object) -> Object {
    precondition(Thread.isMainThread)
    do {
      let bytes = try JSONSerialization.data(withJSONObject: request)
      let result = String(decoding: bytes, as: UTF8.self).withCString { erosion_exchange($0) }!
      defer { erosion_release(result) }
      let data = Data(bytes: result, count: strlen(result))
      os_log("tx=%d rx=%d", log: .default, type: .debug, bytes.count, data.count)
      let object = try JSONSerialization.jsonObject(with: data) as! Object
      precondition(object["error"] == nil, String(describing: object["error"]))
      return object
    } catch { fatalError(error.localizedDescription) }
  }

  private func event(_ value: Object, from source: Int) {
    guard !applying, source == route || value["kind"] as? String == "capability_result" else { return }
    render(call(["op": "dispatch", "base": revision, "route": source, "event": value]))
  }

  private func host(_ id: Int) -> Page {
    let page = Page()
    page.route = id
    page.hostExtension = hostExtension
    page.send = { [weak self] event in self?.event(event, from: id) }
    page.appearanceChanged = { [weak self] in
      guard let self, self.route == id else { return }
      self.render(self.call(["op":"sync"]))
    }
    return page
  }

  private func render(_ response: Object) {
    UIApplication.shared.isIdleTimerDisabled = response["keep_screen_awake"] as? Bool == true && window?.windowScene?.activationState == .foregroundActive
    var screen = response
    if let effects = response["effects"] as? [Object], let source = response["route"] as? Int {
      DispatchQueue.main.async { [weak self] in self?.run(effects, for:source) }
    }
    if transitioning {
      screen.removeValue(forKey:"effects")
      deferred = screen
      return
    }
    applying = true
    defer { applying = false }
    if let changes = screen["changes"] as? [Object] {
      if screen["base"] as? Int == revision, screen["route"] as? Int == route,
        let page=currentPage, page.applyChanges(changes) {
        revision=screen["revision"] as! Int
        schedulePoll(screen)
        return
      }
      screen=call(["op":"sync"])
    }
    revision=screen["revision"] as! Int
    let id = screen["route"] as! Int
    let root = screen["root"] as! Object
    if let presentation = screen["presentation"] as? Object {
      renderSample(id, screen["title"] as? String, root, presentation, screen["toolbar"] as? [Object] ?? [])
    } else {
      let page: Page
      if id == route, let current = currentPage {
        page = current
      } else if id == 0 {
        page = navigation.viewControllers.first as? Page ?? host(0)
        navigation.setViewControllers([page], animated:false)
      } else {
        page = host(id)
        navigation.pushViewController(page,animated:false)
      }
      route = id
      page.loadViewIfNeeded()
      page.title = screen["title"] as? String
      page.update(root)
    }
    schedulePoll(screen)
  }
  private func schedulePoll(_ screen:Object) {
    guard screen["busy"] as? Bool == true else {
      poll?.invalidate()
      poll = nil
      return
    }
    // A stream of map callbacks must not postpone the game clock or its peer heartbeat.
    guard poll == nil else { return }
    let clock = screen["clock"] as? Bool == true
    let timer = Timer(timeInterval: 0.08, repeats: false) { [weak self] _ in
      guard let self else { return }
      self.poll = nil
      if clock {
        self.event(["kind":"tick","millis":UInt64(ProcessInfo.processInfo.systemUptime*1000)],from:self.route)
      } else {
        self.event(["kind":"poll"],from:self.route)
      }
    }
    poll = timer
    RunLoop.main.add(timer, forMode: .common)
  }

  func navigationController(
    _ nc: UINavigationController, willShow next: UIViewController, animated: Bool
  ) {
    if !applying {
      transitioning = animated
      gestureSource = (nc.transitionCoordinator?.viewController(forKey:.from) as? Page)?.route ?? route
    }
  }
  func navigationController(
    _ nc: UINavigationController, didShow shown: UIViewController, animated: Bool
  ) {
    let source = gestureSource
    gestureSource = nil
    transitioning = false
    guard !applying else { return }
    if let source, source == route, let page = shown as? Page, page.route != source, modal == nil {
      deferred = nil
      speech?.cancel()
      event(["kind":"back"],from:source)
    } else if let view = deferred {
      deferred = nil
      render(view)
    }
  }

  private var currentPage: Page? { (modal?.topViewController ?? navigation.topViewController) as? Page }

  private func renderSample(_ id: Int, _ title: String?, _ root: Object, _ presentation: Object, _ toolbar: [Object]) {
    let last = route
    if last != id { hostExtension?.close() }
    let isModal = presentation["modal"] as? Bool == true
    let desired = presentation["stack"] as? [Int] ?? [id]
    let transition = presentation["transition"] as? String ?? "system"
    let animated = last >= 0 && last != id && transition != "immediate" && !UIAccessibility.isReduceMotionEnabled
    let page = currentPage?.route == id ? currentPage! :
      (navigation.viewControllers.first { ($0 as? Page)?.route == id } as? Page ?? host(id))
    page.strataLayout = (root["style"] as? Object)?["strata"] != nil
    page.fill = (id == 0 && !page.strataLayout) || (root["children"] as? [Object])?.contains {
      ($0["style"] as? Object)?["flex"] as? Bool == true || ($0["kind"] as? String == "list" && ($0["style"] as? Object)?["height"] == nil)
    } == true
    page.title = title
    if let badge = (root["style"] as? Object)?["title_badge"] as? Object,
       let name = badge["asset"] as? String, let icon = UIImage(named:name) {
      let label = page.navigationItem.titleView as? UILabel ?? UILabel()
      label.font = .preferredFont(forTextStyle:.headline)
      let attachment = NSTextAttachment()
      attachment.image = icon
      attachment.bounds = CGRect(x:0, y:-4, width:24, height:24)
      let text = NSMutableAttributedString(attachment:attachment)
      text.append(NSAttributedString(string:" " + (title ?? "")))
      label.attributedText = text
      label.accessibilityLabel = [title, badge["label"] as? String].compactMap { $0 }.joined(separator:" ")
      label.sizeToFit()
      page.navigationItem.titleView = label
    } else {
      page.navigationItem.titleView = nil
    }
    page.loadViewIfNeeded()
    page.toolbar = toolbar
    page.update(root)
    samplePages[id] = page
    for gone in samplePages.keys.filter({ !desired.contains($0) }) {
      samplePages.removeValue(forKey:gone)?.releaseResources()
    }
    route = id
    if isModal {
      if modal == nil {
        let presented = UINavigationController(rootViewController:page)
        modal = presented
        presented.modalPresentationStyle = .pageSheet
        presented.presentationController?.delegate = self
        navigation.present(presented,animated:animated)
      } else if let modal, modal.topViewController !== page {
        modal.setViewControllers([page], animated:false)
      }
    } else {
      if let modal {
        modal.dismiss(animated:animated)
        self.modal = nil
      }
      let current = navigation.viewControllers.compactMap { $0 as? Page }
      if current.map(\.route) == desired { return }
      if animated && transition == "system" && current.map(\.route) == Array(desired.dropLast()) {
        navigation.pushViewController(page,animated:true)
      } else if animated && transition == "system" && current.last?.route == last &&
        current.dropLast().map(\.route) == desired {
        navigation.popViewController(animated:true)
      } else {
        let pages = desired.map { id in current.first { $0.route == id } ?? (page.route == id ? page : host(id)) }
        if animated && transition == "fade" {
          UIView.transition(with:navigation.view,duration:0.23,options:[.transitionCrossDissolve,.beginFromCurrentState]) {
            self.navigation.setViewControllers(pages,animated:false)
          }
        } else { navigation.setViewControllers(pages,animated:false) }
      }
    }
  }

  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    guard presentationController.presentedViewController === modal, let source = (modal?.topViewController as? Page)?.route else { return }
    modal = nil
    event(["kind":"back"],from:source)
  }

  func sceneDidDisconnect(_ scene: UIScene) {
    samplePages.values.forEach { $0.releaseResources() }
    plugins.close()
    erosion_detach(attachment)
    attachment = 0
    if AppScene.attachedScene === self { AppScene.attachedScene = nil }
    UIApplication.shared.isIdleTimerDisabled = false
    deviceFiles.close()
    utilities.close()
    sessions.background()
  }

  func sceneWillResignActive(_ scene: UIScene) {
    UIApplication.shared.isIdleTimerDisabled = false
    currentPage?.pauseVideo()
  }
  func sceneDidEnterBackground(_ scene: UIScene) {
    sessions.background()
    speech?.cancel()
    if route >= 0 { event(["kind":"lifecycle","foreground":false],from:route) }
    if let value = call(["op":"snapshot_envelope"])["snapshot"] {
      let data = try? JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed)
      UserDefaults.standard.set(data, forKey: "app.snapshot")
    }
  }
  func sceneDidBecomeActive(_ scene: UIScene) {
    if route >= 0 { event(["kind":"lifecycle","foreground":true],from:route) }
  }

  private var locationWatch: Int?
  private var locationListeners: [Int: NativeStreamSink] = [:]
  private func watchLocation(_ id: Int, owner: Int, sink: NativeStreamSink) -> () -> Void {
    let enabled = Bundle.main.object(forInfoDictionaryKey:"MRustCapabilities") as? String ?? ""
    guard enabled.split(separator:" ").contains("location") else { sink.unavailable(); return {} }
    locationListeners[id] = sink
    if locationWatch == nil {
      locationWatch = id
      sessions.start(["op":"locate","watch":true],id:id,owner:owner,speech:false)
    }
    return { [weak self] in
      guard let self else { return }
      self.locationListeners.removeValue(forKey:id)
      if self.locationListeners.isEmpty, let watch = self.locationWatch {
        self.locationWatch = nil
        self.sessions.cancel(watch)
      }
    }
  }
  private let plugins = NativePlugins()

  private func run(_ effects: [Object], for source: Int) {
    for effect in effects {
      let kind = effect["kind"] as? String
      guard source == route || kind == "capability" || kind == "subscribe" || kind == "cancel_capability" else { continue }
      switch effect["kind"] as? String {
      case "capability":
        if let request = effect["request"] as? Object, let id = effect["id"] as? Int, let page = currentPage {
          if request["op"] as? String == "plugin" {
            plugins.start(request, id: id, presenter: page) { [weak self] outcome in
              self?.deviceFiles.send?(source, id, outcome)
            }
            continue
          }
          let feature = DeviceSessions.feature(DeviceUtilities.feature(request["op"] as? String ?? ""))
          let enabled = (Bundle.main.object(forInfoDictionaryKey:"MRustCapabilities") as? String ?? "").components(separatedBy:" ")
          if ["location","audio","permission","open_settings"].contains(feature) {
            if enabled.contains(feature) || feature == "permission" || feature == "open_settings" {
              sessions.start(request,id:id,owner:source,speech:speech?.isActive == true)
            } else { sessions.send?(source,id,["status":"unavailable"]) }
            continue
          }
          if ["secure","biometrics","clipboard","haptic"].contains(feature) {
            if enabled.contains(feature) { utilities.start(request,id:id,owner:source) }
            else { utilities.send?(source,id,["status":"unavailable"]) }
          } else { deviceFiles.start(request,id:id,owner:source,host:page) }
        }
      case "subscribe":
        if let spec = effect["source"] as? Object, let id = effect["id"] as? Int, let page = currentPage {
          var builtin: ((NativeStreamSink) -> () -> Void)?
          if spec["library"] as? String == "erosion.location" {
            builtin = { sink in
              guard spec["method"] as? String == "watch" else { sink.unavailable(); return {} }
              return self.watchLocation(id, owner:source, sink:sink)
            }
          }
          plugins.subscribe(spec,id:id,latest:effect["policy"] as? String == "latest",presenter:page,builtin:builtin) {
            [weak self] result in self?.event(["kind":"capability_result","id":id,"outcome":result],from:source)
          }
        }
      case "cancel_capability":
        if let id = effect["id"] as? Int { plugins.cancel(id); deviceFiles.cancel(id); utilities.cancel(id); if locationWatch != id { sessions.cancel(id) } }
      case "schedule_reminder", "cancel_reminder":
        guard let id = effect["id"] as? Int else { continue }
        let identifier = "local-reminder-\(id)"
        let center = UNUserNotificationCenter.current()
        let report: (String) -> Void = { status in
          DispatchQueue.main.async { self.event(["kind":"reminder_result","id":id,"status":status], from:source) }
        }
        if effect["kind"] as? String == "cancel_reminder" {
          center.removePendingNotificationRequests(withIdentifiers:[identifier])
          center.removeDeliveredNotifications(withIdentifiers:[identifier])
          report("Reminder canceled")
        } else if let title = effect["title"] as? String, let url = effect["url"] as? String,
                  let seconds = effect["delay_seconds"] as? Int {
          center.requestAuthorization(options:[.alert]) { granted, error in
            guard granted, error == nil else { report("Notifications are disabled"); return }
            let content = UNMutableNotificationContent()
            content.title = title
            content.body = "Tap to open"
            content.userInfo = ["url":url]
            let trigger = UNTimeIntervalNotificationTrigger(timeInterval:Double(max(1, seconds)), repeats:false)
            center.add(UNNotificationRequest(identifier:identifier, content:content, trigger:trigger)) { error in
              report(error == nil ? "Reminder scheduled" : "Could not schedule reminder")
            }
          }
        }
      case "rtc","tilt":
        hostExtension?.handle(effect, presenter: currentPage) { [weak self] event in
          DispatchQueue.main.async { self?.event(event,from:source) }
        }
      case "fullscreen": currentPage?.fullscreen(effect["key"] as? String ?? "")
      case "start_speech":
        if sessions.usesMic, let id=effect["generation"] { event(["kind":"speech","generation":id,"state":"unavailable","text":""],from:source);continue }
        if speech == nil { speech = SpeechInput() }
        if let generation = effect["generation"] as? Int {
          speech?.start(generation) { [weak self] result in self?.event(result,from:source) }
        }
      case "finish_speech": speech?.finish()
      case "cancel_speech": speech?.cancel()
      default: break
      }
    }
  }
}

private final class Rows: UITableView, UITableViewDelegate {
  private var source: UITableViewDiffableDataSource<Int, Int>!
  private var labels: [Int:String] = [:]
  private var ids: [Int] = []
  var pick: ((Int) -> Void)?
  init() {
    super.init(frame: .zero, style: .plain)

    delegate = self
    register(UITableViewCell.self, forCellReuseIdentifier: "task")
    source = UITableViewDiffableDataSource(tableView:self) { [weak self] table, path, id in
      let cell = table.dequeueReusableCell(withIdentifier:"task",for:path)
      var content = cell.defaultContentConfiguration()
      content.text = self?.labels[id]
      cell.contentConfiguration = content
      return cell
    }
  }
  required init?(coder: NSCoder) { fatalError() }
  func replace(_ items: [Object], animated: Bool) {
    let nextIDs = items.compactMap { $0["id"] as? Int }
    let nextLabels = Dictionary(uniqueKeysWithValues:items.compactMap { row -> (Int,String)? in
      guard let id = row["id"] as? Int, let label = row["label"] as? String else { return nil }
      return (id,label)
    })
    guard nextIDs != ids || labels != nextLabels else { return }
    let old = labels
    let first = indexPathsForVisibleRows?.first
    let anchor = first.flatMap { source.itemIdentifier(for:$0) }
    let offset = first.map { contentOffset.y - rectForRow(at:$0).origin.y }
    ids = nextIDs
    labels = nextLabels
    var snapshot = NSDiffableDataSourceSnapshot<Int, Int>()
    snapshot.appendSections([0])
    snapshot.appendItems(ids)
    snapshot.reconfigureItems(ids.filter { old[$0] != nil && old[$0] != labels[$0] })
    source.apply(snapshot,animatingDifferences:animated && !UIAccessibility.isReduceMotionEnabled) { [weak self] in
      guard let self, let anchor, let offset, self.ids == nextIDs,
        let path = self.source.indexPath(for:anchor) else { return }
      let y = self.rectForRow(at:path).origin.y + offset
      let limit = max(-self.adjustedContentInset.top,self.contentSize.height-self.bounds.height+self.adjustedContentInset.bottom)
      self.setContentOffset(CGPoint(x:self.contentOffset.x,y:min(max(-self.adjustedContentInset.top,y),limit)),animated:false)
    }
  }
  func tableView(_ tableView: UITableView, didSelectRowAt index: IndexPath) {
    deselectRow(at: index, animated: false)
    if let id = source.itemIdentifier(for:index) { pick?(id) }
  }
}

private final class WrappingTitleButton: UIButton {
  private var measuredWidth: CGFloat = 0

  override func layoutSubviews() {
    super.layoutSubviews()
    if bounds.width != measuredWidth {
      measuredWidth = bounds.width
      invalidateIntrinsicContentSize()
    }
  }

  override var intrinsicContentSize: CGSize {
    var size = super.intrinsicContentSize
    guard measuredWidth > 0, let label = titleLabel else { return size }
    let insets = configuration?.contentInsets ?? NSDirectionalEdgeInsets(top:6, leading:0, bottom:6, trailing:0)
    let available = max(1, measuredWidth - insets.leading - insets.trailing)
    let fit = label.sizeThatFits(CGSize(width: available, height: .greatestFiniteMagnitude))
    size.height = max(size.height, ceil(fit.height) + insets.top + insets.bottom)
    return size
  }
}

private final class CopyFieldButton: UIButton {
  let caption = UILabel()
  let copyMark = UIImageView()

  override init(frame: CGRect) {
    super.init(frame: frame)
    caption.translatesAutoresizingMaskIntoConstraints = false
    caption.numberOfLines = 0
    caption.setContentCompressionResistancePriority(.required, for:.vertical)
    addSubview(caption)
    copyMark.translatesAutoresizingMaskIntoConstraints = false
    copyMark.contentMode = .scaleAspectFit
    copyMark.isAccessibilityElement = false
    addSubview(copyMark)
    NSLayoutConstraint.activate([
      caption.leadingAnchor.constraint(equalTo:leadingAnchor, constant:8),
      caption.trailingAnchor.constraint(equalTo:copyMark.leadingAnchor, constant:-6),
      caption.topAnchor.constraint(greaterThanOrEqualTo:topAnchor, constant:4),
      caption.bottomAnchor.constraint(lessThanOrEqualTo:bottomAnchor, constant:-4),
      caption.centerYAnchor.constraint(equalTo:centerYAnchor),
      copyMark.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
      copyMark.centerYAnchor.constraint(equalTo: centerYAnchor),
      copyMark.widthAnchor.constraint(equalToConstant: 20),
      copyMark.heightAnchor.constraint(equalToConstant: 20)
    ])
  }
  required init?(coder: NSCoder) { fatalError("Programmatic control") }
}

private final class SubmitTextField: UITextField, UITextFieldDelegate {
  var submit: (() -> Void)?

  func textFieldShouldReturn(_ textField: UITextField) -> Bool {
    submit?()
    // A rejected submission leaves the same field available for correction.
    return false
  }
}

private func edgeInsets(_ values: Object?, uniform: Int = 0) -> NSDirectionalEdgeInsets {
  func edge(_ key: String) -> CGFloat { CGFloat(values?[key] as? Int ?? uniform) }
  return NSDirectionalEdgeInsets(top: edge("top"), leading: edge("start"),
                                 bottom: edge("bottom"), trailing: edge("end"))
}

// Keep the keyed native control available to event dispatch and incremental patches.
// Only nodes requesting outside space or generic content insets need layout boxes.
private final class StyleBox: UIStackView {
  let content: UIView
  let interior = UIStackView()
  init(_ content: UIView) {
    self.content = content
    super.init(frame: .zero)
    for stack in [self, interior] {
      stack.axis = .vertical
      stack.insetsLayoutMarginsFromSafeArea = false
      stack.isLayoutMarginsRelativeArrangement = true
    }
    addArrangedSubview(interior)
    interior.addArrangedSubview(content)
  }
  required init(coder: NSCoder) { fatalError("StyleBox is created programmatically") }
}

private func unboxed(_ view: UIView) -> UIView { (view as? StyleBox)?.content ?? view }

/// Drawn over page content. Touches pass through to the underlying view.
private final class ToolbarHint: UILabel {
  weak var anchor: UIButton?
  var tip: CGFloat = 0
  private let tail: CGFloat
  private let tailPath: CGPath
  private let fill: UIColor
  private let radius: CGFloat
  private let insetX: CGFloat
  private let insetY: CGFloat
  init(spec: Object, anchor: UIButton) {
    tail = CGFloat(spec["tail_height"] as? Int ?? 0)
    tailPath = canvasPath(spec["tail"] as? [Object] ?? [])
    radius = CGFloat(spec["radius"] as? Int ?? 0)
    insetX = CGFloat(spec["horizontal_padding"] as? Int ?? 0)
    insetY = CGFloat(spec["vertical_padding"] as? Int ?? 0)
    fill = themeColor(spec["fill"] as? String) ?? .secondarySystemBackground
    super.init(frame: .zero)
    self.anchor = anchor
    text = spec["text"] as? String
    font = .preferredFont(forTextStyle: .subheadline)
    adjustsFontForContentSizeCategory = true
    numberOfLines = 0
    textAlignment = .center
    textColor = themeColor(spec["ink"] as? String) ?? .label
    isOpaque = false
    isUserInteractionEnabled = false
    isAccessibilityElement = false
  }
  required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
  func position(in parent: UIView, below bar: UINavigationBar?) {
    guard let anchor, let window = parent.window, anchor.window === window else { isHidden = true; return }
    isHidden = false
    let bounds = parent.bounds.insetBy(dx: 6, dy: 0)
    let size = sizeThatFits(CGSize(width: max(1, bounds.width - 2 * insetX), height: .greatestFiniteMagnitude))
    let width = min(bounds.width, ceil(size.width) + 2 * insetX)
    let button = anchor.convert(anchor.bounds, to: parent)
    let x = max(bounds.minX, min(button.midX - width/2, bounds.maxX - width))
    tip = button.midX - x
    let barBottom = bar.map { $0.convert($0.bounds, to: parent).maxY } ?? button.maxY
    frame = CGRect(x: x, y: max(parent.bounds.minY, barBottom), width: width, height: ceil(size.height) + tail + 2 * insetY)
    parent.bringSubviewToFront(self)
    setNeedsDisplay()
  }
  override func drawText(in rect: CGRect) {
    let body = rect.inset(by: UIEdgeInsets(top: tail, left: 0, bottom: 0, right: 0))
    fill.setFill()
    UIBezierPath(roundedRect: body, cornerRadius: radius).fill()
    let path = UIBezierPath(cgPath: tailPath)
    path.apply(CGAffineTransform(translationX: tip, y: 0))
    path.fill()
    super.drawText(in: body.insetBy(dx: insetX, dy: insetY))
  }
}

private final class Page: UIViewController {
  weak var hostExtension: NativeHostExtension?
  var route = 0
  var fill = false
  private weak var initialInput: UITextField?
  override func viewDidAppear(_ animated:Bool){super.viewDidAppear(animated);view.setNeedsLayout();initialInput?.becomeFirstResponder()}
  var strataLayout = false
  var appearanceChanged: (() -> Void)?
  private var styles: [ObjectIdentifier:Object] = [:]
  private var layerLayouts: [ObjectIdentifier:(NSDictionary,[NSLayoutConstraint])] = [:]
  private var heights: [ObjectIdentifier:NSLayoutConstraint] = [:]
  private var motionTargets: [ObjectIdentifier:[CGFloat]] = [:]
  private var feedbackIDs: [ObjectIdentifier: String] = [:]
  private var exitEffects: [ObjectIdentifier: String] = [:]
  private var ghosts: [ObjectIdentifier: [String: UIView]] = [:]
  private var motionEnabled: Bool { UIView.areAnimationsEnabled && !UIAccessibility.isReduceMotionEnabled }
  private var pendingPositions: [ObjectIdentifier: (UIView, CGPoint, CGPoint, Object)] = [:]

  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    for hint in toolbarHints { hint.position(in: view, below: navigationController?.navigationBar) }
    let pending = pendingPositions
    pendingPositions.removeAll()
    for (_, (child, oldCenter, before, spec)) in pending where oldCenter != child.center && child.window != nil && motionEnabled {
      let delta = CGPoint(x: before.x - child.center.x, y: before.y - child.center.y)
      guard delta != .zero else { continue }
      let move = CABasicAnimation(keyPath: "position")
      move.isAdditive = true
      move.fromValue = NSValue(cgPoint:delta)
      move.toValue = NSValue(cgPoint:.zero)
      move.duration = Double(spec["duration_ms"] as? Int ?? 180) / 1000
      let easing = spec["easing"] as? String
      move.timingFunction = CAMediaTimingFunction(name:easing == "linear" ? .linear : easing == "ease_out" ? .easeOut : .easeInEaseOut)
      child.layer.add(move, forKey:"erosion.reflow")
    }
  }

  override func viewDidDisappear(_ animated: Bool) {
    super.viewDidDisappear(animated)
    pendingPositions.removeAll()
    for group in ghosts.values { for ghost in group.values { ghost.removeFromSuperview() } }
    ghosts.removeAll()
  }

  private var palette: Object?
  private var strata: Object?
  var toolbar: [Object] = []
  private var toolbarHints: [ToolbarHint] = []
  private var toolbarState: NSArray?
  private var rootRendered = false
  private var rootNode: Object?
  private var players: [String:VideoSurface] = [:]
  private var mountedPlayers: Set<String> = []
  var send: ((Object) -> Void)?
  private let stack = UIStackView()
  private var created = 0
  private lazy var dateFormat: DateFormatter = {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "yyyy-MM-dd"
    return f
  }()
  override func traitCollectionDidChange(_ previousTraitCollection: UITraitCollection?) {
    super.traitCollectionDidChange(previousTraitCollection)
    if rootNode != nil && traitCollection.hasDifferentColorAppearance(comparedTo:previousTraitCollection) {
      DispatchQueue.main.async { [weak self] in self?.appearanceChanged?() }
    }
  }
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    stack.axis = .vertical
    stack.spacing = 8
    stack.translatesAutoresizingMaskIntoConstraints = false
    let sides = strataLayout ? view.safeAreaLayoutGuide : view.layoutMarginsGuide
    if (route == 0 && !strataLayout) || fill {
      view.addSubview(stack)
      NSLayoutConstraint.activate([
        stack.leadingAnchor.constraint(equalTo: sides.leadingAnchor),
        stack.trailingAnchor.constraint(equalTo: sides.trailingAnchor),
        stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
        stack.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
      ])
    } else {
      let scroll = CanvasScrollView()
      scroll.delaysContentTouches = false
      scroll.translatesAutoresizingMaskIntoConstraints = false
      view.addSubview(scroll)
      scroll.addSubview(stack)
      NSLayoutConstraint.activate([
        scroll.leadingAnchor.constraint(equalTo: sides.leadingAnchor),
        scroll.trailingAnchor.constraint(equalTo: sides.trailingAnchor),
        scroll.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
        scroll.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
        stack.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
        stack.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
        stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
        stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
        stack.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor),
      ])
    }
  }
  func applyChanges(_ changes:[Object]) -> Bool {
    for change in changes {
      var target:UIView=stack
      for index in change["path"] as! [Int] {
        let children: [UIView]
        if let stack = target as? UIStackView { children = stack.arrangedSubviews }
        else if target.accessibilityIdentifier?.hasPrefix("overlay/") == true { children = target.subviews }
        else { return false }
        guard children.indices.contains(index) else { return false }
        target = unboxed(children[index])
      }
      let key=change["key"] as! String
      switch change["set"] as? String {
      case "items":
        guard let list = target as? Rows, list.accessibilityIdentifier == "list/"+key else { return false }
        list.replace(change["value"] as? [Object] ?? [], animated:true)
      case "map_overlays":
        guard target.accessibilityIdentifier == "map/"+key else { return false }
        if let map = target as? NoteMap, !map.patchOverlays(change["value"]) { return false }
      case "shapes":
        guard let canvas = target as? CanvasView, canvas.accessibilityIdentifier == "canvas/"+key else { return false }
        canvas.replace(change["value"] as? [Object] ?? [])
      case "label":
        guard let label=target as? UILabel, label.accessibilityIdentifier=="text/"+key else{return false}
        label.text=change["value"] as? String
      case "error_style":
        guard let label=target as? UILabel, label.accessibilityIdentifier=="text/"+key else{return false}
        label.textColor=change["value"] as? Bool == true ? .systemRed : .label
      case "field_value":
        guard let field=target as? UITextField, field.accessibilityIdentifier=="field/"+key else{return false}
        if field.text != change["value"] as? String {field.text=change["value"] as? String}
      default:return false
      }
    }
    return true
  }
  func update(_ root: Object) {
    defer { rootRendered = true }
    created = 0
    rootNode = root
    let style = root["style"] as? Object
    let theme = style?["theme"] as? Object
    palette = theme?[traitCollection.userInterfaceStyle == .dark ? "dark" : "light"] as? Object
    strata = style?["strata"] as? Object
    if strata != nil {
      let bar = UINavigationBarAppearance()
      bar.configureWithOpaqueBackground()
      bar.backgroundColor = color("background")
      bar.shadowColor = .clear
      bar.titleTextAttributes = [.foregroundColor: color("text") ?? UIColor.label]
      navigationItem.standardAppearance = bar
      navigationItem.scrollEdgeAppearance = bar
      navigationItem.compactAppearance = bar
      let picker = navigationItem.rightBarButtonItem?.customView as? UIButton ?? UIButton(type:.system)
      if navigationItem.rightBarButtonItem == nil {
        picker.setImage(UIImage(systemName:"circle.lefthalf.filled"),for:.normal)
        picker.widthAnchor.constraint(greaterThanOrEqualToConstant:44).isActive = true
        picker.accessibilityLabel = "Theme"
        picker.accessibilityIdentifier = "theme-picker"
        picker.showsMenuAsPrimaryAction = true
        picker.heightAnchor.constraint(greaterThanOrEqualToConstant:44).isActive = true
        let item = UIBarButtonItem(customView:picker)
        if #available(iOS 26.0, *) { item.hidesSharedBackground = true }
        navigationItem.rightBarButtonItem = item
      }
      if toolbarState != toolbar as NSArray, let themeItem = navigationItem.rightBarButtonItem {
        for hint in toolbarHints { hint.removeFromSuperview() }
        toolbarHints.removeAll()
        toolbarState = toolbar as NSArray
        let symbols = ["book":"book", "video_camera":"video", "mic":"mic", "mic_muted":"mic.slash", "ellipsis":"ellipsis.circle"]
        let actions = toolbar.reversed().compactMap { action -> UIBarButtonItem? in
          guard let key = action["key"] as? String, let icon = action["icon"] as? String,
                let symbol = symbols[icon] else {return nil}
          let press = UIAction { [weak self] _ in
            self?.send?(["kind":"press","key":key])
          }
          let item: UIBarButtonItem
          if let spec = action["hint"] as? Object {
            let button = UIButton(type: .system)
            button.setImage(UIImage(systemName: symbol), for: .normal)
            button.addAction(press, for: .touchUpInside)
            button.widthAnchor.constraint(equalToConstant: 44).isActive = true
            button.heightAnchor.constraint(equalToConstant: 44).isActive = true
            button.accessibilityLabel = action["label"] as? String
            button.accessibilityHint = spec["text"] as? String
            button.accessibilityIdentifier = "button/"+key
            button.isEnabled = action["enabled"] as? Bool == true
            item = UIBarButtonItem(customView: button)
            let hint = ToolbarHint(spec: spec, anchor: button)
            view.addSubview(hint)
            toolbarHints.append(hint)
          } else {
            item = UIBarButtonItem(image: UIImage(systemName: symbol), primaryAction: press)
          }
          item.accessibilityLabel = action["label"] as? String
          item.accessibilityIdentifier = "button/"+key
          item.isEnabled = action["enabled"] as? Bool == true
          return item
        }
        navigationItem.rightBarButtonItems = [themeItem] + actions
      }
      for item in navigationItem.rightBarButtonItems ?? [] {
        item.tintColor = color("accent")
        item.customView?.tintColor = item.tintColor
      }
      picker.tintColor = color("accent")
      let selected = SampleAppearance.saved
      if picker.accessibilityValue != selected.rawValue {
        picker.accessibilityValue = selected.rawValue
        picker.menu = UIMenu(title:"Theme", children:SampleAppearance.allCases.map { choice in
          UIAction(title:choice.rawValue,state:choice == selected ? .on : .off) { [weak self] _ in
            UserDefaults.standard.set(choice.rawValue,forKey:"strata.appearance")
            self?.view.window?.overrideUserInterfaceStyle = choice.style
            self?.appearanceChanged?()
          }
        })
      }
    }
    view.backgroundColor = color("background") ?? .systemBackground
    view.tintColor = color("accent") ?? .systemBlue
    stack.spacing = CGFloat(style?["spacing"] as? Int ?? 8)
    stack.directionalLayoutMargins = edgeInsets(style?["padding_edges"] as? Object, uniform: style?["padding"] as? Int ?? 0)
    stack.isLayoutMarginsRelativeArrangement = true
    mountedPlayers.removeAll()
    reconcile(stack, root["children"] as! [Object], layout:style?["layout_motion"] as? Object)
    for key in players.keys.filter({ !mountedPlayers.contains($0) }) { players.removeValue(forKey:key)?.release() }
    os_log("route=%d created=%d", log: .default, type: .debug, route, created)
  }
  private func rememberLayout(_ children: [UIView], layout: Object?) {
    guard let layout, motionEnabled else { return }
    for child in children where child.window != nil {
      let id = ObjectIdentifier(child)
      if pendingPositions[id] == nil {
        pendingPositions[id] = (child, child.center, child.layer.presentation()?.position ?? child.center, layout)
      }
    }
    view.setNeedsLayout()
  }

  private func entering(_ child: UIView, group: UIView, presence: Object?, mounted: Bool) {
    guard let key = child.accessibilityIdentifier else { return }
    ghosts[ObjectIdentifier(group)]?.removeValue(forKey:key)?.removeFromSuperview()
    guard mounted, let effect = presence?["enter"] as? String, motionEnabled else { return }
    let fade = CABasicAnimation(keyPath:"opacity")
    fade.fromValue = 0
    fade.toValue = child.alpha
    fade.duration = effect == "slow_fade" ? 0.65 : 0.18
    child.layer.add(fade, forKey:"erosion.enter")
    if effect == "fade_slide" {
      let move = CABasicAnimation(keyPath:"position.y")
      move.isAdditive = true
      move.fromValue = 12
      move.toValue = 0
      move.duration = fade.duration
      child.layer.add(move, forKey:"erosion.enterSlide")
    }
  }

  private func canSnapshot(_ child: UIView) -> Bool {
    let kind = child.accessibilityIdentifier?.split(separator:"/").first
    if ["map","video","rtc_video","native_surface"].contains(where: { $0 == kind.map(String.init) }) { return false }
    return child.subviews.allSatisfy(canSnapshot)
  }

  private func exiting(_ child: UIView, group: UIView) {
    guard child.window != nil, motionEnabled,
      let effect = exitEffects[ObjectIdentifier(child)], let key = child.accessibilityIdentifier,
      canSnapshot(child), let ghost = child.snapshotView(afterScreenUpdates:false) else { return }
    let groupID = ObjectIdentifier(group)
    ghost.frame = child.convert(child.bounds, to:view)
    ghost.isUserInteractionEnabled = false
    ghost.accessibilityElementsHidden = true
    ghosts[groupID, default:[:]][key] = ghost
    view.addSubview(ghost)
    UIView.animate(withDuration:effect == "slow_fade" ? 0.65 : 0.18, delay:0, options:[.curveEaseOut], animations:{
      ghost.alpha = 0
      if effect == "fade_slide" { ghost.transform = CGAffineTransform(translationX:0,y:12) }
    }, completion:{ [weak self] _ in
      ghost.removeFromSuperview()
      if self?.ghosts[groupID]?[key] === ghost {
        self?.ghosts[groupID]?.removeValue(forKey:key)
        if self?.ghosts[groupID]?.isEmpty == true { self?.ghosts.removeValue(forKey:groupID) }
      }
    })
  }

  private func layoutView(_ existing: UIView?, _ content: UIView, _ kind: String, _ style: Object?) -> UIView {
    let padding = style?["padding_edges"] as? Object
    let margin = style?["margin"] as? Object
    let nativePadding = kind == "column" || kind == "row" || kind == "button"
    guard existing is StyleBox || margin != nil || (!nativePadding && padding != nil) else { return content }
    let box = (existing as? StyleBox) ?? StyleBox(content)
    box.directionalLayoutMargins = edgeInsets(margin)
    box.interior.directionalLayoutMargins = edgeInsets(nativePadding ? nil : padding)
    box.setContentHuggingPriority(content.contentHuggingPriority(for: .vertical), for: .vertical)
    if !nativePadding && padding != nil {
      box.interior.backgroundColor = content.backgroundColor
      box.interior.layer.cornerRadius = content.layer.cornerRadius
      box.interior.layer.borderWidth = content.layer.borderWidth
      box.interior.layer.borderColor = content.layer.borderColor
      content.layer.borderWidth = 0
    } else {
      box.interior.backgroundColor = .clear
      box.interior.layer.borderWidth = 0
    }
    return box
  }

  private func reconcile(_ group: UIStackView, _ descriptions: [Object], layout: Object? = nil) {
    let mounted = group.window != nil && rootRendered
    rememberLayout(group.arrangedSubviews, layout:layout)
    var keys = Set<String>()
    for (i, n) in descriptions.enumerated() {
      let key = n["key"] as! String
      precondition(keys.insert(key).inserted,"Duplicate sibling key")
      let kind = n["kind"] as! String
      let identity = self.identity(of: n, kind: kind, key: key)
      let old = group.arrangedSubviews.first { unboxed($0).accessibilityIdentifier == identity }
      let v = old.map(unboxed) ?? make(kind, key, n)
      v.accessibilityIdentifier = identity
      if old == nil { created += 1 }
      bind(v, kind, n)
      let decoration = n["style"] as? Object
      style(v, decoration, fresh:old == nil)
      let layout = layoutView(old, v, kind, decoration)
      if group.arrangedSubviews.firstIndex(of: layout) != i {
        if layout.superview === group { group.removeArrangedSubview(layout) }
        group.insertArrangedSubview(layout, at: i)
      }
      if old == nil { entering(v, group:group, presence:decoration?["presence"] as? Object, mounted:mounted) }
    }
    while group.arrangedSubviews.count > descriptions.count {
      let child = group.arrangedSubviews.last!
      exiting(child, group:group)
      forget(child)
      child.removeFromSuperview()
    }
  }
  private func identity(of node: Object, kind: String, key: String) -> String {
    if kind == "plugin_control" { return kind + "/" + controlType(node) + "/" + key }
    if kind == "native_surface" { return kind + "/" + (node["renderer"] as! String) + "/" + key }
    return kind + "/" + key
  }

  private let factories = (NSClassFromString("ErosionGeneratedPlugins") as? NativePluginRegistry.Type)?.controls() ?? [:]
  private var explicitPadding = Set<ObjectIdentifier>()
  private var styledBorders = Set<ObjectIdentifier>()
  private var controlMounts = [ObjectIdentifier:MountedPluginControl]()
  private func controlType(_ node: Object) -> String {
    let library = node["library"] as! String, control = node["control"] as! String
    return "\(library)/\(control)@\(node["version"] as! Int)"
  }
  private func makePlugin(_ node: Object) -> UIView {
    guard let factory = factories[controlType(node)] else {
      let label = UILabel()
      label.text = "Missing native control " + controlType(node)
      return label
    }
    let identity: Object = ["kind":"control_event","key":node["key"]!,"library":node["library"]!,
      "control":node["control"]!,"version":node["version"]!]
    let mount = MountedPluginControl(factory) { [weak self] event,payload in
      var message = identity
      message["event"] = event
      message["payload"] = payload
      self?.send?(message)
    }
    let view = mount.mount.view
    controlMounts[ObjectIdentifier(view)] = mount
    return view
  }
  private func bindPlugin(_ view: UIView, _ node: Object) {
    guard let control = controlMounts[ObjectIdentifier(view)] else { return }
    var old = Dictionary(uniqueKeysWithValues:control.slots.map { ($0.key,$0) })
    var slots = [PluginControlSlot]()
    for child in node["children"] as! [Object] {
      let key = child["key"] as! String
      let slot = old.removeValue(forKey:key) ?? PluginControlSlot(key:key,view:UIStackView())
      slot.view.axis = .vertical
      reconcile(slot.view,[child])
      slots.append(slot)
    }
    for removed in old.values { forget(removed.view) }
    do {
      let props = try JSONSerialization.data(withJSONObject:node["props"]!,options:.sortedKeys)
      if props != control.props || slots.map(\.key) != control.slots.map(\.key) {
        try control.mount.update(props:props,slots:slots)
        control.props=props
      }
      control.slots=slots
    } catch { NSLog("Invalid properties for %@: %@",controlType(node),String(describing:error)) }
  }
  private func make(_ kind: String, _ key: String, _ node: Object) -> UIView {
    switch kind {
    case "flow": return FlowView()
    case "row", "column":
      let v = UIStackView()
      v.axis = kind == "row" ? .horizontal : .vertical
      v.spacing = 8
      return v
    case "overlay":
      return UIView()
    case "scroll":
      let scroll = CanvasScrollView()
      scroll.delaysContentTouches = false
      let content = UIStackView()
      content.axis = .vertical
      content.spacing = 8
      content.translatesAutoresizingMaskIntoConstraints = false
      scroll.addSubview(content)
      scroll.viewportMinimumHeight = content.heightAnchor.constraint(greaterThanOrEqualTo:scroll.frameLayoutGuide.heightAnchor)
      NSLayoutConstraint.activate([
        content.leadingAnchor.constraint(equalTo:scroll.contentLayoutGuide.leadingAnchor),
        content.trailingAnchor.constraint(equalTo:scroll.contentLayoutGuide.trailingAnchor),
        content.topAnchor.constraint(equalTo:scroll.contentLayoutGuide.topAnchor),
        content.bottomAnchor.constraint(equalTo:scroll.contentLayoutGuide.bottomAnchor),
        content.widthAnchor.constraint(equalTo:scroll.frameLayoutGuide.widthAnchor),
      ])
      return scroll
    case "slider":
      let slider = UISlider()
      slider.maximumValue = 100
      slider.addAction(UIAction { [weak self, weak slider] _ in
        self?.send?(["kind":"slide","key":key,"value":Int((slider?.value ?? 0).rounded())])
      },for:.valueChanged)
      return slider
    case "progress": return UIProgressView(progressViewStyle:.default)
    case "map":
      guard (Bundle.main.object(forInfoDictionaryKey:"MRustCapabilities") as? String ?? "").components(separatedBy:" ").contains("maps") else {
        let unavailable=UILabel();unavailable.text="Maps unavailable";return unavailable
      }
      let map=NoteMap()
      map.key=key;map.emit={ [weak self] event in self?.send?(event) }
      return map
    case "image":
      let image = UIImageView()
      image.contentMode = .scaleAspectFill
      image.clipsToBounds = true
      image.isAccessibilityElement = true
      return image
    case "plugin_control": return makePlugin(node)
    case "native_surface":
      guard let renderer = node["renderer"] as? String, let hostExtension else {
        preconditionFailure("Missing native surface renderer")
      }
      return hostExtension.makeSurface(renderer)
    case "rtc_video": return hostExtension?.videoView() ?? UIView()
    case "video":
      return VideoSurface(page:self,key:key) { [weak self] event in self?.send?(event) }
    case "canvas":
      let canvas = CanvasView()
      canvas.key = key
      canvas.send = { [weak self] event in self?.send?(event) }
      return canvas
    case "submit_field", "field":
      let v: UITextField
      if kind == "submit_field" {
        let field = SubmitTextField()
        field.delegate = field
        field.submit = { [weak self] in self?.send?(["kind":"press","key":key]) }
        field.returnKeyType = .go
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        initialInput = field
        v = field
      } else {
        v = UITextField()
      }
      v.borderStyle = .roundedRect
      v.font = AppTypography.preferred(.body)
      v.adjustsFontForContentSizeCategory = true
      v.addAction(
        UIAction { [weak self, weak v] _ in
          self?.send?(["kind": "input", "key": key, "value": v?.text ?? ""])
        }, for: .editingChanged)
      return v
    case "text":
      let v = UILabel()
      v.numberOfLines = 0
      v.font = AppTypography.preferred(.body)
      v.adjustsFontForContentSizeCategory = true
      return v
    case "dropdown":
      let button = WrappingTitleButton(type:.system)
      button.showsMenuAsPrimaryAction = true
      button.titleLabel?.font = AppTypography.preferred(.body)
      return button
    case "icon_button", "button", "copy_field", "action_card":
      let v = kind == "copy_field" ? CopyFieldButton(frame: .zero) : UIButton(type: .system)
      if kind == "icon_button", (node["style"] as? Object)?["placement"] == nil {
        NSLayoutConstraint.activate([v.widthAnchor.constraint(equalToConstant: 56), v.heightAnchor.constraint(equalToConstant: 56)])
      }
      if kind=="action_card" {
        let arrow=UIImageView(image:UIImage(systemName:"chevron.right"))
        arrow.translatesAutoresizingMaskIntoConstraints=false;arrow.isAccessibilityElement=false
        v.addSubview(arrow)
        NSLayoutConstraint.activate([arrow.trailingAnchor.constraint(equalTo:v.trailingAnchor,constant:-14),arrow.centerYAnchor.constraint(equalTo:v.centerYAnchor)])
      }
      v.titleLabel?.font = AppTypography.preferred(.body)
      v.titleLabel?.adjustsFontForContentSizeCategory = true
      v.addAction(
        UIAction { [weak self] _ in self?.send?(["kind": "press", "key": key]) },
        for: .touchUpInside)
      return v
    case "switch":
      let line = UIStackView()
      let label = UILabel()
      label.font = .preferredFont(forTextStyle: .body)
      label.adjustsFontForContentSizeCategory = true
      label.numberOfLines = 0
      line.spacing = 8
      line.alignment = .center
      let v = UISwitch()
      v.setContentCompressionResistancePriority(.required, for:.horizontal)
      line.addArrangedSubview(label)
      line.addArrangedSubview(v)
      v.addAction(
        UIAction { [weak self, weak v] _ in
          self?.send?(["kind": "toggle", "key": key, "checked": v?.isOn ?? false])
        }, for: .valueChanged)
      return line
    case "date":
      let v = UIDatePicker()
      v.datePickerMode = .date
      v.preferredDatePickerStyle = .compact
      v.addAction(
        UIAction { [weak self, weak v] _ in
          guard let self = self, let v = v else { return }
          self.send?(["kind": "input", "key": key, "value": self.dateFormat.string(from: v.date)])
        }, for: .valueChanged)
      return v
    case "list":
      let v = Rows()
      v.pick = { [weak self] id in self?.send?(["kind": "pick", "key": key, "id": id]) }
      // A table has no intrinsic height. Fill the remaining keyboard-safe area.

      return v
    default: fatalError("Unknown control " + kind)
    }
  }
  private static let kickballSymbol = UIGraphicsImageRenderer(size: CGSize(width: 30, height: 30)).image { _ in
    let boot = UIBezierPath()
    boot.move(to: CGPoint(x: 2, y: 5))
    for (x, y) in [(8, 3), (12, 14), (15, 17), (19, 16)] {
      boot.addLine(to: CGPoint(x: x, y: y))
    }
    boot.addQuadCurve(to: CGPoint(x: 21, y: 18), controlPoint: CGPoint(x: 21, y: 16))
    boot.addQuadCurve(to: CGPoint(x: 18, y: 21), controlPoint: CGPoint(x: 21, y: 20))
    boot.addLine(to: CGPoint(x: 12, y: 24))
    boot.addQuadCurve(to: CGPoint(x: 8, y: 23), controlPoint: CGPoint(x: 10, y: 25))
    boot.addLine(to: CGPoint(x: 5, y: 19))
    boot.addLine(to: CGPoint(x: 7, y: 17))
    boot.close()
    boot.fill()

    let ball = UIBezierPath(ovalIn: CGRect(x: 17.5, y: 3.5, width: 10, height: 10))
    ball.lineWidth = 2
    ball.stroke()
    let panel = UIBezierPath()
    panel.move(to: CGPoint(x: 22.5, y: 6))
    panel.addLine(to: CGPoint(x: 25, y: 8))
    panel.addLine(to: CGPoint(x: 24, y: 10.5))
    panel.addLine(to: CGPoint(x: 21, y: 10.5))
    panel.addLine(to: CGPoint(x: 20, y: 8))
    panel.close()
    panel.fill()
  }.withRenderingMode(.alwaysTemplate)

  private func bind(_ v: UIView, _ kind: String, _ n: Object) {
    v.accessibilityHint = n["accessibility_hint"] as? String
    v.accessibilityCustomActions = (n["accessibility_actions"] as? [[String]])?.compactMap { action in
      guard action.count == 2 else { return nil }
      return UIAccessibilityCustomAction(name:action[1]) { [weak self] _ in
        guard let send = self?.send else { return false }
        send(["kind":"press", "key":action[0]])
        return true
      }
    }
    let label = n["label"] as? String
    switch kind {
    case "row", "column":
      let group = v as! UIStackView
      group.spacing = CGFloat((n["style"] as? Object)?["spacing"] as? Int ?? 8)
      let children = n["children"] as! [Object]
      if kind == "row" {
        group.alignment = children.contains { $0["kind"] as? String == "icon_button" } ? .center : .fill
      }
      let flexible = children.map { ($0["style"] as? Object)?["flex"] as? Bool == true }
      if kind == "row" {group.distribution = rootNode?["style"] != nil && !flexible.contains(true) ? .fillEqually : .fill}
      reconcile(group, children, layout:(n["style"] as? Object)?["layout_motion"] as? Object)
      if kind == "row" && flexible.contains(true) {
        for (v, expands) in zip(group.arrangedSubviews, flexible) {
          v.setContentHuggingPriority(expands ? .defaultLow : .defaultHigh, for:.horizontal)
          v.setContentCompressionResistancePriority(expands ? .defaultLow : .required, for:.horizontal)
        }
      }
    case "flow", "overlay":
      let flow = v as? FlowView
      flow?.gap = CGFloat(n["gap"] as? Int ?? 0)
      flow?.itemWidth = ((n["style"] as? Object)?["flow_item_width"] as? Int).flatMap { $0 > 0 ? CGFloat($0) : nil }
      rememberLayout(v.subviews, layout:(n["style"] as? Object)?["layout_motion"] as? Object)
      bindLayers(v, n["children"] as! [Object])
      flow?.invalidateIntrinsicContentSize()
      flow?.setNeedsLayout()
    case "scroll":
      if let scroll = v as? CanvasScrollView,
         let content = scroll.subviews.first(where: { $0 is UIStackView }) as? UIStackView {
        let children = n["children"] as! [Object]
        scroll.viewportMinimumHeight?.isActive = children.contains { ($0["style"] as? Object)?["flex"] as? Bool == true }
        content.spacing = CGFloat((n["style"] as? Object)?["spacing"] as? Int ?? 8)
        reconcile(content, children)
      }
    case "slider":
      let slider = v as! UISlider
      slider.value = (n["value"] as? NSNumber)?.floatValue ?? 0
      slider.accessibilityLabel = label
    case "progress":
      let progress = v as! UIProgressView
      progress.progress = ((n["value"] as? NSNumber)?.floatValue ?? 0) / 100
      progress.accessibilityLabel = label
    case "image":
      DeviceFiles.bind(v as! UIImageView,asset:n["asset"] as? String ?? "")
      v.accessibilityLabel = label
    case "plugin_control": bindPlugin(v,n)
    case "native_surface": hostExtension?.bindSurface(v, properties: n["properties"] ?? NSNull())
    case "map": (v as? NoteMap)?.bind(n)
    case "canvas": (v as! CanvasView).bind(n)
    case "video":
      let player = v as! VideoSurface
      let key = n["key"] as! String
      players[key] = player
      mountedPlayers.insert(key)
      player.bind(n["source"] as! String,n["generation"] as! Int)
    case "text":
      let text=v as! UILabel; text.text=label; text.textColor=n["error_style"] as? Bool == true ? .systemRed : .label
    case "action_card":
      let b=v as! UIButton
      var config=UIButton.Configuration.plain()
      config.title=label;config.subtitle=n["subtitle"] as? String
      config.titleAlignment = .leading;config.titlePadding=4;config.imagePadding=12
      config.contentInsets=NSDirectionalEdgeInsets(top:14,leading:16,bottom:14,trailing:36)
      config.image=UIImage(systemName:n["icon"] as? String=="＋" ? "plus":"link")
      config.baseForegroundColor=color("accent")
      let headingColor=color("text"), detailColor=color("secondary")
      config.titleTextAttributesTransformer=UIConfigurationTextAttributesTransformer{ a in var a=a;a.font=AppTypography.preferred(.headline);a.foregroundColor=headingColor;return a }
      config.subtitleTextAttributesTransformer=UIConfigurationTextAttributesTransformer{ a in var a=a;a.font=AppTypography.preferred(.subheadline);a.foregroundColor=detailColor;return a }
      b.configuration=config;b.contentHorizontalAlignment = .leading
      b.titleLabel?.numberOfLines=0;b.layer.borderWidth=1;b.layer.borderColor=color("accent")?.cgColor
      b.accessibilityLabel=[label,n["subtitle"] as? String].compactMap{$0}.joined(separator:". ")
    case "submit_field", "field":
      let f = v as! UITextField
      f.placeholder = label
      if strata != nil { f.textColor = color("text"); f.tintColor = color("accent") }
      f.accessibilityLabel = label
      if f.text != n["value"] as? String { f.text = n["value"] as? String }
    case "copy_field":
      let b = v as! CopyFieldButton
      let value = n["value"] as? String ?? ""
      var prefix = AttributedString((label ?? "") + ": ")
      prefix.font = AppTypography.font(18, .body)
      prefix.foregroundColor = color("accent") ?? .label
      var code = AttributedString(value)
      code.font = AppTypography.font(18, .body, .semibold)
      code.foregroundColor = color("text") ?? .label
      b.caption.attributedText = NSAttributedString(prefix + code)
      b.copyMark.image = UIImage(systemName:n["copied"] as? Bool == true ? "checkmark" : "doc.on.doc")
      b.copyMark.tintColor = color("accent")
      b.accessibilityLabel = (label ?? "") + ": " + value
    case "icon_button":
      let button = v as! UIButton
      let tilt = n["icon"] as? String == "tilt"
      let selected = n["selected"] as? Bool == true
      let filled = selected || n["filled"] as? Bool == true
      let accent = color("accent") ?? .systemBlue
      var config = UIButton.Configuration.plain()
      let symbol = n["icon"] as? String == "recenter" ? "scope" : "iphone"
      config.image = tilt || n["icon"] as? String == "recenter"
        ? UIImage(systemName:symbol, withConfiguration:UIImage.SymbolConfiguration(pointSize:26, weight:.medium))
        : Self.kickballSymbol
      config.cornerStyle = .capsule
      config.background.backgroundColor = filled ? accent : color("surface")
      config.background.strokeColor = accent
      config.background.strokeWidth = 2
      let mode = traitCollection.userInterfaceStyle == .dark ? "dark_on_accent" : "light_on_accent"
      config.baseForegroundColor = filled ? themeColor(strata?[mode] as? String) ?? .white : accent
      button.configuration = config
      button.imageView?.transform = tilt ? CGAffineTransform(rotationAngle: .pi / 8) : .identity
      button.accessibilityLabel = label
      if selected { button.accessibilityTraits.insert(.selected) } else { button.accessibilityTraits.remove(.selected) }
    case "dropdown":
      let button = v as! UIButton
      let items = n["items"] as? [Object] ?? []
      let selected = n["selected"] as? Int
      let value = items.first { $0["id"] as? Int == selected }?["label"] as? String ?? ""
      let key = n["key"] as! String
      let separator = traitCollection.preferredContentSizeCategory.isAccessibilityCategory ? "\n" : "  "
      button.titleLabel?.numberOfLines = 0
      button.titleLabel?.textAlignment = .center
      button.titleLabel?.lineBreakMode = .byWordWrapping
      button.setTitle((label ?? "") + separator + value + "  \u{25BE}", for:.normal)
      button.accessibilityLabel = label
      button.accessibilityValue = value
      button.menu = UIMenu(children: items.compactMap { item in
        guard let id = item["id"] as? Int, let title = item["label"] as? String else { return nil }
        return UIAction(title:title, state:id == selected ? .on : .off) { [weak self] _ in
          self?.send?(["kind":"pick", "key":key, "id":id])
        }
      })
    case "button":
      let b = v as! UIButton
      let icon = n["button_icon"] as? String
      b.setTitle(icon.map { $0 + "  " + (label ?? "") } ?? label, for: .normal)
      if (n["style"] as? Object)?["role"] as? String == "title" {b.titleLabel?.font = AppTypography.font(18, .body, .semibold)}
      b.accessibilityLabel = label
      b.titleLabel?.adjustsFontSizeToFitWidth = true
      b.titleLabel?.minimumScaleFactor = 0.65
      b.isEnabled = n["enabled"] as! Bool
    case "switch":
      let views = (v as! UIStackView).arrangedSubviews
      (views[0] as! UILabel).text = label
      let s = views[1] as! UISwitch
      if let strata {
        s.onTintColor = themeColor(strata[traitCollection.userInterfaceStyle == .dark ? "dark_positive" : "light_positive"] as? String)
        (views[0] as? UILabel)?.textColor = color("text")
      }
      s.accessibilityLabel = label
      s.isOn = n["checked"] as! Bool
    case "date":
      let d = v as! UIDatePicker
      d.accessibilityLabel = label
      let value = n["value"] as! String
      if dateFormat.string(from: d.date) != value, let date = dateFormat.date(from: value) {
        d.date = date
      }
    case "list":
      let t = v as! Rows
      t.replace(n["items"] as! [Object], animated:n["style"] != nil)
    default: break
    }
  }
}


enum AppTypography {
  private static let scale = (Bundle.main.object(forInfoDictionaryKey:"ErosionTextScale") as? NSNumber)
    .map { CGFloat($0.doubleValue) } ?? 1

  static func font(_ size: CGFloat, _ style: UIFont.TextStyle, _ weight: UIFont.Weight = .regular) -> UIFont {
    UIFontMetrics(forTextStyle:style).scaledFont(for:.systemFont(ofSize:size * scale, weight:weight))
  }

  static func preferred(_ style: UIFont.TextStyle) -> UIFont {
    guard scale != 1 else { return .preferredFont(forTextStyle:style) }
    let base = UIFont.preferredFont(forTextStyle:style, compatibleWith:UITraitCollection(preferredContentSizeCategory:.large))
    return UIFontMetrics(forTextStyle:style).scaledFont(for:base.withSize(base.pointSize * scale))
  }
}

extension Page {
  private func color(_ role: String) -> UIColor? { themeColor(palette?[role] as? String) }

  private func style(_ view: UIView, _ style: Object?, fresh: Bool) {
    let id = ObjectIdentifier(view)
    if style?["padding_edges"] != nil {
      explicitPadding.insert(id)
    } else if explicitPadding.remove(id) != nil {
      if let stack = view as? UIStackView {
        stack.directionalLayoutMargins = .zero
        stack.isLayoutMarginsRelativeArrangement = false
      }
      if let button = view as? UIButton { button.contentEdgeInsets = .zero }
    }
    if let constraint = heights.removeValue(forKey:id) { constraint.isActive = false }
    if let label = view as? UILabel {
      let role = style?["role"] as? String ?? "body"
      let font: UIFont.TextStyle = role == "title" ? .largeTitle : role == "secondary" ? .subheadline : .body
      if strata != nil {
        let size: CGFloat = role == "title" ? 29 : role == "secondary" ? 14 : 16
        label.font = AppTypography.font(size, font, role == "title" ? .bold : .regular)
        label.isOpaque = false
      } else { label.font = .preferredFont(forTextStyle:font) }
      if style != nil {
        label.textColor = color(role == "title" || role == "body" ? "text" : role) ?? .label
      }
      if let ink = style?["text_color"] as? Object {
        label.textColor = themeColor(ink[traitCollection.userInterfaceStyle == .dark ? "dark" : "light"] as? String)
      }
      switch style?["alignment"] as? String {
      case "center": label.textAlignment = .center
      case "end": label.textAlignment = .right
      default: label.textAlignment = .natural
      }
    }
    let flex = style?["flex"] as? Bool == true
    view.setContentHuggingPriority(flex ? .defaultLow - 1 : .defaultHigh, for:.vertical)
    let action = strata != nil && view is UIButton && view.accessibilityIdentifier?.hasPrefix("button/") == true
    let height = style?["height"] as? Int
    if let height = action ? max(height ?? 0,strata?["button_height"] as? Int ?? 48) : height {
      let constraint = view.heightAnchor.constraint(greaterThanOrEqualToConstant:CGFloat(height))
      constraint.priority = flex ? .defaultHigh : UILayoutPriority(999)
      constraint.isActive = true
      heights[id] = constraint
    }
    if view is UIButton && style == nil && view.accessibilityIdentifier?.hasPrefix("icon_button/") != true {
      view.layer.cornerRadius = 20
      view.layer.cornerCurve = .continuous
      view.clipsToBounds = true
      view.backgroundColor = color("surface") ?? .secondarySystemBackground
    }
    if let style {
      view.layer.cornerRadius = CGFloat(style["radius"] as? Int ?? 0)
      view.clipsToBounds = view.layer.cornerRadius > 0 || view is UIImageView || view is UIScrollView
      view.backgroundColor = style["surface"] as? Bool == true ? color("surface") : .clear
      if let fill = style["surface_color"] as? Object {
        view.backgroundColor = themeColor(fill[traitCollection.userInterfaceStyle == .dark ? "dark" : "light"] as? String)
      }
      if let stack = view as? UIStackView {
        stack.isLayoutMarginsRelativeArrangement = true
        stack.directionalLayoutMargins = edgeInsets(style["padding_edges"] as? Object, uniform: style["padding"] as? Int ?? 0)
      }
    }
    if action, let button = view as? UIButton {
      let padding = style?["padding"] as? Int ?? 0
      let horizontal = CGFloat(padding > 0 ? padding : (strata?["button_padding_horizontal"] as? Int ?? 8))
      let vertical = CGFloat(padding > 0 ? padding : (strata?["button_padding_vertical"] as? Int ?? 4))
      button.contentEdgeInsets = UIEdgeInsets(top: vertical, left: horizontal, bottom: vertical, right: horizontal)
      let mode = traitCollection.userInterfaceStyle == .dark ? "dark_on_accent" : "light_on_accent"
      let radius = style?["radius"] as? Int ?? 0
      view.layer.cornerRadius = CGFloat(radius > 0 ? radius : strata?["button_radius"] as? Int ?? 12)
      view.layer.cornerCurve = .continuous
      view.clipsToBounds = true
      view.backgroundColor = color(button.isEnabled ? "accent" : "surface")
      button.setTitleColor(themeColor(strata?[mode] as? String),for:.normal)
      button.setTitleColor(color("secondary"),for:.disabled)
      button.setTitleColor(themeColor(strata?[mode] as? String)?.withAlphaComponent(0.72),for:.highlighted)
    } else if style?["surface"] as? Bool == true, (style?["radius"] as? Int ?? 0) == 0, let radius = strata?["card_radius"] as? Int {
      view.layer.cornerRadius = CGFloat(radius)
    }
    if let button = view as? UIButton, let edges = style?["padding_edges"] as? Object,
       view.accessibilityIdentifier?.hasPrefix("button/") == true {
      let inset = edgeInsets(edges)
      let rtl = view.effectiveUserInterfaceLayoutDirection == .rightToLeft
      button.contentEdgeInsets = UIEdgeInsets(top: inset.top, left: rtl ? inset.trailing : inset.leading,
          bottom: inset.bottom, right: rtl ? inset.leading : inset.trailing)
    }
    if action, let fill = style?["surface_color"] as? Object, (view as? UIButton)?.isEnabled == true {
      view.backgroundColor = themeColor(fill[traitCollection.userInterfaceStyle == .dark ? "dark" : "light"] as? String)
    }
    if let border = style?["border"] as? Object, let colors = border["color"] as? Object {
      view.layer.borderWidth = CGFloat(border["width"] as? Int ?? 0)
      view.layer.borderColor = themeColor(colors[traitCollection.userInterfaceStyle == .dark ? "dark" : "light"] as? String)?.cgColor
    } else if styledBorders.remove(ObjectIdentifier(view)) != nil { view.layer.borderWidth = 0 }
    if style?["border"] != nil { styledBorders.insert(ObjectIdentifier(view)) }
    if let elevation = style?["elevation"] as? String {
      let depth: CGFloat = elevation == "high" ? 10 : elevation == "medium" ? 5 : 2
      view.layer.masksToBounds = false
      view.layer.shadowColor = UIColor.black.cgColor
      view.layer.shadowOffset = CGSize(width:0,height:depth / 2)
      view.layer.shadowRadius = depth
      view.layer.shadowOpacity = 0.24
    } else { view.layer.shadowOpacity = 0 }
    let alpha = CGFloat((style?["opacity"] as? NSNumber)?.doubleValue ?? 1)
    let distance = CGFloat(style?["translation_y"] as? Int ?? 0)
    let x = CGFloat(style?["translation_x"] as? Int ?? 0)
    let scale = CGFloat((style?["scale"] as? NSNumber)?.doubleValue ?? 1)
    let rotation = CGFloat((style?["rotation"] as? NSNumber)?.doubleValue ?? 0)
    let target = [alpha,distance,x,scale,rotation]
    exitEffects[id] = (style?["presence"] as? Object)?["exit"] as? String
    let feedback = style?["feedback"] as? Object
    let event = feedback?["event_id"] as? String
    let previous = feedbackIDs[id]
    feedbackIDs[id] = event
    if !fresh, let previous, let event, previous != event, motionEnabled {
      let pulse = feedback?["effect"] as? String == "pulse"
      let anim = CAKeyframeAnimation(keyPath:pulse ? "transform" : "position.x")
      anim.isAdditive = true
      anim.values = pulse ? [1.0,1.12,1.0].map { NSValue(caTransform3D:CATransform3DMakeScale($0,$0,1)) }
                          : [0,7,-5,3,0]
      anim.duration = 0.24
      view.layer.add(anim, forKey:"erosion.feedback")
    }
    if motionTargets[id] != target {
      motionTargets[id] = target
      let change = { view.alpha = alpha; view.transform = CGAffineTransform(translationX:x,y:distance).rotated(by:rotation * .pi / 180).scaledBy(x:scale,y:scale) }
      if !fresh, let motion = style?["motion"] as? Object, motionEnabled {
        let curve: UIView.AnimationOptions
        switch motion["easing"] as? String {
        case "linear": curve = .curveLinear
        case "ease_out": curve = .curveEaseOut
        default: curve = .curveEaseInOut
        }
        UIView.animate(withDuration:Double(motion["duration_ms"] as? Int ?? 0)/1000,
          delay:0,options:[curve,.beginFromCurrentState,.allowUserInteraction],animations:change)
      } else { view.layer.removeAllAnimations(); change() }
    }
  }

  private func forget(_ item: UIView) {
    var visited = Set<ObjectIdentifier>()
    forget(item, visited: &visited)
  }

  private func forget(_ item: UIView, visited: inout Set<ObjectIdentifier>) {
    let id = ObjectIdentifier(item)
    guard visited.insert(id).inserted else { return }
    let control = controlMounts.removeValue(forKey:id)
    // The plugin may detach slot views during disposal, or keep a slot offscreen.
    for slot in control?.slots ?? [] { forget(slot.view,visited:&visited) }
    for child in item.subviews { forget(child,visited:&visited) }
    control?.close()
    hostExtension?.detach(item)
    layerLayouts.removeValue(forKey:id)
    styledBorders.remove(id)
    explicitPadding.remove(id)
    heights.removeValue(forKey:id)?.isActive = false
    motionTargets.removeValue(forKey:id)
    feedbackIDs.removeValue(forKey:id)
    exitEffects.removeValue(forKey:id)
    pendingPositions.removeValue(forKey:id)
  }

  private func bindLayers(_ overlay: UIView, _ children: [Object]) {
    var visited = Set<String>()
    for node in children {
      let key = node["key"] as! String, kind = node["kind"] as! String
      let identifier = identity(of: node, kind: kind, key: key)
      precondition(visited.insert(identifier).inserted,"Duplicate overlay key")
      let old = overlay.subviews.first { unboxed($0).accessibilityIdentifier == identifier }
      let content = old.map(unboxed) ?? make(kind,key,node)
      content.accessibilityIdentifier = identifier
      let decoration = node["style"] as? Object
      bind(content,kind,node)
      style(content,decoration,fresh:old == nil)
      let child = layoutView(old, content, kind, decoration)
      if child.superview !== overlay {
        if let old, old !== child {
          NSLayoutConstraint.deactivate(layerLayouts.removeValue(forKey:ObjectIdentifier(old))?.1 ?? [])
        }
        child.translatesAutoresizingMaskIntoConstraints = overlay is FlowView
        overlay.addSubview(child)
      }
      if !(overlay is FlowView) {
        let placement = ((node["style"] as? Object)?["placement"] as? Object) ?? [:]
        let id = ObjectIdentifier(child)
        if layerLayouts[id]?.0 != placement as NSDictionary {
          NSLayoutConstraint.deactivate(layerLayouts[id]?.1 ?? [])
          let constraints: [NSLayoutConstraint]
          if let corner = placement["corner"] as? String {
            let inset = CGFloat(placement["inset"] as? Int ?? 0)
            let horizontal = (placement["horizontal_inset"] as? Int).map { CGFloat($0) } ?? inset
            constraints = [
              child.widthAnchor.constraint(equalToConstant:CGFloat(placement["width"] as? Int ?? 0)),
              child.heightAnchor.constraint(equalToConstant:CGFloat(placement["height"] as? Int ?? 0)),
              corner.hasSuffix("center") ? child.centerXAnchor.constraint(equalTo:overlay.centerXAnchor) : corner.hasSuffix("left") ? child.leftAnchor.constraint(equalTo:overlay.leftAnchor, constant:horizontal)
                : child.rightAnchor.constraint(equalTo:overlay.rightAnchor, constant:-horizontal),
              corner == "center" ? child.centerYAnchor.constraint(equalTo:overlay.centerYAnchor) : corner.hasPrefix("top") ? child.topAnchor.constraint(equalTo:overlay.topAnchor, constant:inset)
                : child.bottomAnchor.constraint(equalTo:overlay.bottomAnchor, constant:-inset),
            ]
          } else {
            constraints = [
              child.leadingAnchor.constraint(equalTo:overlay.leadingAnchor),
              child.trailingAnchor.constraint(equalTo:overlay.trailingAnchor),
              child.topAnchor.constraint(equalTo:overlay.topAnchor),
              child.bottomAnchor.constraint(equalTo:overlay.bottomAnchor),
            ]
          }
          NSLayoutConstraint.activate(constraints)
          layerLayouts[id] = (placement as NSDictionary, constraints)
        }
      }
      overlay.bringSubviewToFront(child)
      if old == nil { entering(child, group:overlay, presence:(node["style"] as? Object)?["presence"] as? Object, mounted:overlay.window != nil && rootRendered) }
    }
    for child in overlay.subviews where !visited.contains(unboxed(child).accessibilityIdentifier ?? "") {
      exiting(child, group:overlay)
      forget(child)
      child.removeFromSuperview()
    }
  }

  func pauseVideo() { players.values.forEach { $0.pause() } }
  func releaseResources() { controlMounts.values.forEach { $0.close() }; controlMounts.removeAll(); players.values.forEach { $0.release() }; players.removeAll() }
  func fullscreen(_ key: String) { players[key]?.fullscreen(from:self) }

}
