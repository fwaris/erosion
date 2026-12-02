import UIKit
import AVKit
#if !EROSION_DISABLE_SPEECH
import Speech
#endif

func themeColor(_ hex: String?) -> UIColor? {
  guard let hex, hex.hasPrefix("#"), (hex.count == 7 || hex.count == 9),
    let number = UInt32(hex.dropFirst(), radix: 16) else { return nil }
  return UIColor(red: CGFloat((number >> 16) & 255) / 255, green: CGFloat((number >> 8) & 255) / 255,
    blue: CGFloat(number & 255) / 255, alpha: hex.count == 9 ? CGFloat(number >> 24) / 255 : 1)
}

func canvasPath(_ commands: [Object]) -> CGPath {
  func number(_ object: Object, _ key: String) -> CGFloat {
    CGFloat((object[key] as? NSNumber)?.doubleValue ?? 0)
  }
  let path = CGMutablePath()
  for cmd in commands {
    let end = CGPoint(x: number(cmd,"x"), y: number(cmd,"y"))
    switch cmd["op"] as? String {
    case "move": path.move(to: end)
    case "line": path.addLine(to: end)
    case "quad":
      path.addQuadCurve(to: end, control: CGPoint(x: number(cmd,"cx"), y: number(cmd,"cy")))
    case "cubic":
      path.addCurve(to: end, control1: CGPoint(x: number(cmd,"cx1"), y: number(cmd,"cy1")),
                    control2: CGPoint(x: number(cmd,"cx2"), y: number(cmd,"cy2")))
    case "close": path.closeSubpath()
    default: continue
    }
  }
  return path
}

final class CanvasScrollView: UIScrollView {
  var viewportMinimumHeight: NSLayoutConstraint?
  override func touchesShouldCancel(in view: UIView) -> Bool {
    if let canvas = view as? CanvasView, canvas.capturesMovement { return false }
    return super.touchesShouldCancel(in: view)
  }
}

final class CanvasView: UIView {
  var capturesMovement: Bool { ink }
  var send: ((Object) -> Void)?
  var key = ""
  private var images: [Int: UIImage] = [:]
  private var shapes: [Object] = []
  private var document = CGSize(width: 1, height: 1)
  private var ink = false
  private var active: UITouch?
  private var scale: CGFloat { max(0.01, min(bounds.width/document.width, bounds.height/document.height)) }
  private var left: CGFloat { (bounds.width-document.width*scale)/2 }
  private var top: CGFloat { (bounds.height-document.height*scale)/2 }

  func bind(_ node: Object) {
    document = CGSize(width: node["width"] as? Int ?? 1, height: node["height"] as? Int ?? 1)
    ink = node["ink"] as? Bool == true
    accessibilityLabel = node["label"] as? String
    isAccessibilityElement = true
    isOpaque = false
    contentMode = .redraw
    replace(node["shapes"] as? [Object] ?? [])
  }

  func replace(_ value: [Object]) {
    shapes = value
    images.removeAll(keepingCapacity: true)
    for (i, shape) in value.enumerated() where shape["shape"] as? String == "image" {
      if let png = shape["png"] as? String, let data = Data(base64Encoded: png) { images[i] = UIImage(data: data) }
    }
    setNeedsDisplay()
  }

  private func canvasFont(_ settings: Object?, _ size: CGFloat) -> UIFont {
    let family = settings?["family"] as? String ?? "sans-serif"
    let system = UIFont.systemFont(ofSize: size)
    let descriptor: UIFontDescriptor
    switch family {
    case "sans-serif": descriptor = system.fontDescriptor
    case "serif": descriptor = system.fontDescriptor.withDesign(.serif) ?? system.fontDescriptor
    case "monospace": descriptor = UIFont.monospacedSystemFont(ofSize: size, weight: .regular).fontDescriptor
    default:
      let named = UIFont(name: family, size: size) ?? UIFont.fontNames(forFamilyName: family).first.flatMap { UIFont(name: $0, size: size) }
      descriptor = named?.fontDescriptor ?? system.fontDescriptor
    }
    let traits: UIFontDescriptor.SymbolicTraits
    switch settings?["style"] as? String {
    case "bold": traits = .traitBold
    case "italic", "oblique": traits = .traitItalic
    default: traits = []
    }
    return UIFont(descriptor: descriptor.withSymbolicTraits(traits) ?? descriptor, size: size)
  }

  override func draw(_ rect: CGRect) {
    guard let context = UIGraphicsGetCurrentContext() else { return }
    context.saveGState()
    defer { context.restoreGState() }
    context.translateBy(x: left, y: top)
    context.scaleBy(x: scale, y: scale)
    context.clip(to: CGRect(origin: .zero, size: document))
    for (i, shape) in shapes.enumerated() {
      if shape["shape"] as? String == "image" {
        images[i]?.draw(in: CGRect(x: number(shape,"x"), y: number(shape,"y"), width: number(shape,"width"), height: number(shape,"height")))
        continue
      }
      guard let color = themeColor(shape["color"] as? String) else { continue }
      if shape["shape"] as? String == "text", let text = shape["text"] as? NSString {
        let font = shape["font"] as? Object
        let attributes: [NSAttributedString.Key: Any] = [
          .font: canvasFont(font, number(shape, "size")), .foregroundColor: color
        ]
        let size = text.size(withAttributes: attributes)
        context.saveGState()
        context.translateBy(x: number(shape,"x"), y: number(shape,"y"))
        context.rotate(by: (font.map { number($0,"rotation") } ?? 0) * .pi / 180)
        text.draw(at: CGPoint(x: -size.width * (font.map { number($0,"anchor_x") } ?? 0.5),
                              y: -size.height * (font.map { number($0,"anchor_y") } ?? 0.5)), withAttributes: attributes)
        context.restoreGState()
      } else if shape["shape"] as? String == "rect" {
        context.setFillColor(color.cgColor)
        context.fill(CGRect(x: number(shape, "x"), y: number(shape, "y"),
          width: number(shape, "width"), height: number(shape, "height")))
      } else if let commands = shape["path"] as? [Object] {
        let path = canvasPath(commands)
        if shape["paint"] as? String == "fill" {
          context.setFillColor(color.cgColor)
          context.addPath(path)
          context.fillPath()
        } else if number(shape,"width") > 0 {
          context.setStrokeColor(color.cgColor)
          context.setLineWidth(number(shape,"width"))
          context.setLineCap(.round)
          context.setLineJoin(.round)
          context.addPath(path)
          context.strokePath()
        }
      } else if let points = shape["points"] as? [Object], let first = points.first {
        context.setStrokeColor(color.cgColor)
        context.setLineWidth(number(shape,"width"))
        context.setLineCap(.round)
        context.setLineJoin(.round)
        let x = number(first,"x"), y = number(first,"y")
        context.move(to: CGPoint(x: x,y: y))
        if points.count == 1 { context.addLine(to: CGPoint(x: x+0.01,y: y)) }
        for point in points.dropFirst() {
          context.addLine(to: CGPoint(x: number(point,"x"), y: number(point,"y")))
        }
        context.strokePath()
      }
    }
  }

  private func number(_ object: Object, _ key: String) -> CGFloat {
    CGFloat((object[key] as? NSNumber)?.doubleValue ?? 0)
  }

  private func emit(_ phase: String, _ touches: [UITouch]) {
    let points = touches.map { touch -> Object in
      let p = touch.location(in: self)
      return ["x": min(document.width,max(0,(p.x-left)/scale)),
        "y": min(document.height,max(0,(p.y-top)/scale))]
    }
    send?(["kind":"pointer","key":key,"phase":phase,"points":points])
  }
  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
    guard active == nil, let touch = touches.first else { return }
    active = touch
    emit("begin",[touch])
  }
  override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
    guard ink, let active, touches.contains(active) else { return }
    emit("move",event?.coalescedTouches(for:active) ?? [active])
  }
  override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
    guard let active, touches.contains(active) else { return }
    self.active = nil
    emit("end",[active])
  }
  override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
    guard active != nil else { return }
    active = nil
    emit("cancel",[])
  }
}

final class VideoSurface: UIView {
  let inline = AVPlayerViewController()
  private let player = AVPlayer()
  private var itemStatus: NSKeyValueObservation?
  private var ended: NSObjectProtocol?
  private var generation = -1
  private weak var full: FullscreenPlayer?
  private let key: String
  private let send: (Object) -> Void

  init(page: UIViewController, key: String, send: @escaping (Object) -> Void) {
    self.key = key
    self.send = send
    super.init(frame: .zero)
    inline.player = player
    inline.allowsPictureInPicturePlayback = false
    page.addChild(inline)
    let video = inline.view!
    video.translatesAutoresizingMaskIntoConstraints = false
    addSubview(video)
    NSLayoutConstraint.activate([
      video.topAnchor.constraint(equalTo: topAnchor),video.bottomAnchor.constraint(equalTo: bottomAnchor),
      video.leadingAnchor.constraint(equalTo: leadingAnchor),video.trailingAnchor.constraint(equalTo: trailingAnchor),
    ])
    inline.didMove(toParent:page)
  }
  required init?(coder: NSCoder) { fatalError() }

  func bind(_ source: String, _ next: Int) {
    guard next != generation else { return }
    generation = next
    player.pause()
    itemStatus = nil
    if let ended { NotificationCenter.default.removeObserver(ended); self.ended = nil }
    guard let url = Bundle.main.url(forResource:source,withExtension:"mp4") else {
      player.replaceCurrentItem(with:nil)
      emit("failed",next)
      return
    }
    let item = AVPlayerItem(url:url)
    player.replaceCurrentItem(with:item)
    itemStatus = item.observe(\.status,options:[.initial,.new]) { [weak self] item,_ in
      if item.status == .readyToPlay { self?.emit("ready",next) }
      if item.status == .failed { self?.emit("failed",next) }
    }
    ended = NotificationCenter.default.addObserver(forName:.AVPlayerItemDidPlayToEndTime,object:item,queue:.main) { [weak self] _ in
      self?.emit("ended",next)
    }
  }

  private func emit(_ state: String,_ generation: Int) {
    DispatchQueue.main.async { [weak self] in
      guard let self, self.generation == generation else { return }
      self.send(["kind":"playback","key":self.key,"generation":generation,"state":state])
    }
  }

  func pause() { player.pause() }

  // AVKit also provides its own full-screen affordance inside the inline controls.
  func fullscreen(from page: UIViewController) {
    guard full == nil, page.presentedViewController == nil else { return }
    let expanded = FullscreenPlayer()
    expanded.player = player
    expanded.allowsPictureInPicturePlayback = false
    expanded.modalPresentationStyle = .fullScreen
    expanded.onClose = { [weak self] in self?.inline.player = self?.player; self?.full = nil }
    inline.player = nil
    full = expanded
    page.present(expanded, animated: !UIAccessibility.isReduceMotionEnabled)
  }

  func release() {
    pause()
    generation = -1
    itemStatus = nil
    if let ended { NotificationCenter.default.removeObserver(ended); self.ended = nil }
    full?.player = nil
    full?.dismiss(animated:false)
    inline.player = nil
    player.replaceCurrentItem(with:nil)
    inline.willMove(toParent:nil)
    inline.view.removeFromSuperview()
    inline.removeFromParent()
  }
}

private final class FullscreenPlayer: UIViewController {
  var player: AVPlayer? { didSet { video.player = player } }
  var allowsPictureInPicturePlayback: Bool { get { video.allowsPictureInPicturePlayback } set { video.allowsPictureInPicturePlayback = newValue } }
  let video = AVPlayerViewController()
  var onClose: (() -> Void)?

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .black
    addChild(video)
    video.view.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(video.view)
    video.didMove(toParent:self)
    let close = UIButton(type:.system)
    close.setTitle("Exit full screen",for:.normal)
    close.translatesAutoresizingMaskIntoConstraints = false
    close.addAction(UIAction { [weak self] _ in
      self?.dismiss(animated:!UIAccessibility.isReduceMotionEnabled) { self?.onClose?() }
    },for:.touchUpInside)
    view.addSubview(close)
    NSLayoutConstraint.activate([
      close.topAnchor.constraint(equalTo:view.safeAreaLayoutGuide.topAnchor),close.trailingAnchor.constraint(equalTo:view.layoutMarginsGuide.trailingAnchor),
      video.view.topAnchor.constraint(equalTo:close.bottomAnchor),video.view.bottomAnchor.constraint(equalTo:view.bottomAnchor),
      video.view.leadingAnchor.constraint(equalTo:view.leadingAnchor),video.view.trailingAnchor.constraint(equalTo:view.trailingAnchor),
    ])
  }
}

final class SpeechInput {
  #if EROSION_DISABLE_SPEECH
  var isActive: Bool { false }
  func start(_ id: Int, output: @escaping (Object) -> Void) {
    output(["kind":"speech","generation":id,"state":"unavailable","text":""])
  }
  func finish() {}
  func cancel() {}
  #else
  var isActive: Bool { generation != nil }
  private let engine = AVAudioEngine()
  private let recognizer = SFSpeechRecognizer(locale: Locale(identifier:"en-US"))
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?
  private var tap = false
  private var session = false
  private var generation: Int?
  private var output: ((Object) -> Void)?

  func start(_ id: Int, output: @escaping (Object) -> Void) {
    cancel()
    generation = id
    self.output = output
    SFSpeechRecognizer.requestAuthorization { [weak self] status in
      DispatchQueue.main.async {
        guard let self, self.generation == id else { return }
        guard status == .authorized else { self.complete("denied", ""); return }
        AVAudioSession.sharedInstance().requestRecordPermission { [weak self] granted in
          DispatchQueue.main.async {
            guard let self, self.generation == id else { return }
            if granted { self.record(id) } else { self.complete("denied","") }
          }
        }
      }
    }
  }

  private func record(_ id: Int) {
    guard let recognizer, recognizer.isAvailable else { complete("unavailable",""); return }
    do {
      let audio = AVAudioSession.sharedInstance()
      try audio.setCategory(.record, mode:.measurement, options:[])
      try audio.setActive(true)
      session = true
      let next = SFSpeechAudioBufferRecognitionRequest()
      next.shouldReportPartialResults = true
      let input = engine.inputNode
      let format = input.outputFormat(forBus:0)
      guard format.sampleRate > 0, format.channelCount > 0 else { complete("unavailable",""); return }
      request = next
      input.installTap(onBus:0, bufferSize:1024, format:format) { buffer,_ in next.append(buffer) }
      tap = true
      try engine.start()
      task = recognizer.recognitionTask(with:next) { [weak self] result,error in
        DispatchQueue.main.async {
          guard let self, self.generation == id else { return }
          if let result, result.isFinal { self.complete("final",result.bestTranscription.formattedString) }
          else if error != nil { self.complete("error","") }
          else if let result { self.emit("partial",result.bestTranscription.formattedString) }
        }
      }
      emit("listening","")
    } catch { complete("error","") }
  }

  private func emit(_ state: String, _ text: String) {
    if let generation { output?(["kind":"speech","generation":generation,"state":state,"text":text]) }
  }

  private func complete(_ state: String, _ text: String) { emit(state,text); cancel() }
  func finish() {
    stopInput()
    request?.endAudio()
  }
  private func stopInput() {
    engine.stop()
    if tap { engine.inputNode.removeTap(onBus:0); tap = false }
  }
  func cancel() {
    generation = nil
    output = nil
    stopInput()
    task?.cancel()
    task = nil
    request = nil
    if session {
      try? AVAudioSession.sharedInstance().setActive(false,options:.notifyOthersOnDeactivation)
      session = false
    }
  }
  #endif
}

/// Intrinsic-width controls wrap at the available width. Auto Layout consumes the resulting height.
final class FlowView: UIView {
  var itemWidth: CGFloat?
  var gap: CGFloat = 0
  private var measuredHeight: CGFloat = 0

  override var intrinsicContentSize: CGSize {
    CGSize(width: UIView.noIntrinsicMetric, height: measuredHeight)
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let width = bounds.width
    guard width > 0 else { return }
    var x: CGFloat = 0, y: CGFloat = 0, lineHeight: CGFloat = 0
    for child in subviews {
      let natural = child.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
      let w = min(width, itemWidth ?? ceil(natural.width))
      let fitted = child.systemLayoutSizeFitting(CGSize(width: w, height: 0),
        withHorizontalFittingPriority: .required, verticalFittingPriority: .fittingSizeLevel)
      let h = ceil(fitted.height)
      if x > 0 && x + gap + w > width {
        y += lineHeight + gap
        lineHeight = 0
        x = 0
      }
      if x > 0 { x += gap }
      let left = effectiveUserInterfaceLayoutDirection == .rightToLeft ? width - x - w : x
      child.frame = CGRect(x: left, y: y, width: w, height: h)
      x += w
      lineHeight = max(lineHeight, h)
    }
    if measuredHeight != y + lineHeight {
      measuredHeight = y + lineHeight
      invalidateIntrinsicContentSize()
    }
  }
}
