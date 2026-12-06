import ARKit
import AVFoundation
import CoreLocation
import UIKit

/// Coordinates in the bridge are east/up/north. ARKit uses east/up/south.
final class CatchArView: UIView, FieldArPluginBindingsMount {
  var view: UIView { self }
  private var disposed = false
  func dispose() {
    disposed = true
    stop()
    shareFrame = nil
    stopSharing = nil
  }
  private let heading = CLLocationManager()
  private let hint = UILabel()
  private let arrow = UILabel()
  private let ball = SCNNode(geometry: SCNSphere(radius: 0.35))
  private let beacon = SCNNode(geometry: SCNSphere(radius: 1))
  private let ring = SCNNode()
  private var surface: ARSCNView?
  private var ticker: CADisplayLink?
  private var data: FieldArPluginBindings.Props?
  private var origin: SIMD3<Float>?
  private var generation = 0
  private var shareView = false
  private var lastShared: CFTimeInterval = 0
  var shareFrame: ((UIImage) -> Void)?
  var stopSharing: (() -> Void)?

  override init(frame: CGRect) {
    super.init(frame: frame)
    backgroundColor = .black
    for label in [hint, arrow] {
      label.textColor = .white
      label.backgroundColor = UIColor.black.withAlphaComponent(0.65)
      label.textAlignment = .center
      label.numberOfLines = 0
      addSubview(label)
    }
    hint.translatesAutoresizingMaskIntoConstraints = false
    NSLayoutConstraint.activate([
      hint.topAnchor.constraint(equalTo:topAnchor),
      hint.leadingAnchor.constraint(equalTo:leadingAnchor),
      hint.trailingAnchor.constraint(equalTo:trailingAnchor),
      hint.heightAnchor.constraint(greaterThanOrEqualToConstant:48)
    ])
    hint.font = AppTypography.font(16, .body)
    hint.adjustsFontForContentSizeCategory = true
    arrow.text = "↑"
    arrow.font = .boldSystemFont(ofSize: 30)
    arrow.isHidden = true
    ball.geometry?.firstMaterial?.diffuse.contents = UIColor.systemOrange
    ball.geometry?.firstMaterial?.lightingModel = .blinn
    let material = SCNMaterial()
    material.diffuse.contents = UIColor.systemBlue
    material.transparency = 0.35
    material.lightingModel = .constant
    material.writesToDepthBuffer = false
    material.isDoubleSided = true
    beacon.geometry?.materials = [material]
    beacon.renderingOrder = 1
    ball.addChildNode(beacon)
  }
  required init?(coder: NSCoder) { fatalError() }
  override func layoutSubviews() {
    super.layoutSubviews()
    surface?.frame = bounds
  }
  private var sampleTime: CFTimeInterval = 0
  func apply(_ node: FieldArPluginBindings.Props, slots: [PluginControlSlot]) {
    let nextShare = node.share_view
    if shareView && !nextShare { stopSharing?() }
    shareView = nextShare
    data = node
    sampleTime = CACurrentMediaTime()
    (ball.geometry as? SCNSphere)?.radius = CGFloat(node.ball_radius_m)
    let radius = node.landing_beacon_radius_m
    beacon.isHidden = radius == nil
    if let radius { beacon.simdScale = SIMD3(repeating: Float(radius)) }
  }
  private func stop() {
    generation += 1
    stopSharing?()
    ticker?.invalidate()
    ticker = nil
    heading.stopUpdatingHeading()
    surface?.session.pause()
    surface?.removeFromSuperview()
    surface = nil
    origin = nil
  }
  override func didMoveToWindow() {
    super.didMoveToWindow()
    guard window != nil, !disposed else { stop(); return }
    generation += 1
    if AVCaptureDevice.authorizationStatus(for:.video) == .denied || AVCaptureDevice.authorizationStatus(for:.video) == .restricted {
      hint.text = "Camera access denied. Use Back to map."; return
    }
    guard ARWorldTrackingConfiguration.isSupported, CLLocationManager.headingAvailable() else {
      hint.text = "AR tracking unavailable on this device. Use Back to map."
      return
    }
    hint.text = "Preparing rear camera…"
    let token = generation
    AVCaptureDevice.requestAccess(for:.video) { [weak self] allowed in
      DispatchQueue.main.async {
        guard let self, self.generation == token, self.window != nil else {return}
        guard allowed else { self.hint.text = "Camera access denied. Use Back to map."; return }
        self.start()
      }
    }
  }
  private func start() {
    let ar = ARSCNView(frame:bounds)
    surface = ar
    insertSubview(ar,at:0)
    ar.scene = SCNScene()
    ar.autoenablesDefaultLighting = true
    ar.scene.rootNode.addChildNode(ball)
    let torus = SCNTorus(ringRadius:CGFloat(data?.radius ?? 12),pipeRadius:0.07)
    torus.firstMaterial?.diffuse.contents = UIColor.systemGreen
    if ring.childNodes.isEmpty {
      let pole = SCNNode(geometry: SCNCylinder(radius: 0.045, height: 2))
      pole.position.y = 1
      let banner = SCNNode(geometry: SCNBox(width: 0.8, height: 0.45, length: 0.04, chamferRadius: 0))
      banner.geometry?.firstMaterial?.diffuse.contents = UIColor.systemRed
      banner.position = SCNVector3(0.4, 1.75, 0)
      ring.addChildNode(pole)
      ring.addChildNode(banner)
    }
    ring.geometry = torus
    ar.scene.rootNode.addChildNode(ring)
    ball.isHidden = true; ring.isHidden = true
    let config = ARWorldTrackingConfiguration()
    config.worldAlignment = .gravityAndHeading
    config.planeDetection = [.horizontal]
    heading.startUpdatingHeading()
    ar.session.run(config)
    let link = CADisplayLink(target:self,selector:#selector(refresh))
    link.preferredFramesPerSecond = 30
    link.add(to:.main,forMode:.common); ticker = link
  }
  private func waiting(_ message:String) {
    hint.text = message; arrow.isHidden = true; ball.isHidden = true; ring.isHidden = true
  }
  @objc private func refresh() {
    guard let data, let ar = surface, let frame = ar.session.currentFrame,
          case .normal = frame.camera.trackingState else {
      waiting("Move slowly to establish tracking, or go back to the map."); return
    }
    guard let compass = heading.heading, compass.trueHeading >= 0,
          (0...25).contains(compass.headingAccuracy) else {
      waiting("Waiting for a reliable heading. Back to map is available."); return
    }
    let camera = frame.camera.transform.columns.3
    if origin == nil {
      let o = data.observer
      guard (0...5).contains(Date().timeIntervalSince1970 - Double(data.fix_ms) / 1000) else {
        waiting("Waiting for a fresh precise location."); return
      }
      origin = SIMD3(camera.x-Float(o.east), camera.y-1.5, camera.z+Float(o.north))
    }
    guard var base = origin else { return }
    let pos = data.ball
    let floors = frame.anchors.compactMap { $0 as? ARPlaneAnchor }.filter {
      $0.alignment == .horizontal && $0.transform.columns.3.y < camera.y-0.5
    }
    if let floor = floors.min(by:{abs($0.transform.columns.3.y-base.y)<abs($1.transform.columns.3.y-base.y)}) {
      base.y = floor.transform.columns.3.y; origin = base
    }
    var offset = SIMD3(Float(pos.east), Float(pos.up), Float(pos.north))
    if let next = data.next_ball {
      let duration = max(1, Double(data.sample_ms))
      let fraction = Float(min(1, (CACurrentMediaTime() - sampleTime) * 1000 / duration))
      offset += (SIMD3(Float(next.east), Float(next.up), Float(next.north)) - offset) * fraction
    }
    ball.simdPosition = base + SIMD3(offset.x, offset.y + Float((ball.geometry as? SCNSphere)?.radius ?? 0.35), -offset.z)
    let target = data.landing
    let landed = target != nil
    if let target, landed { ring.simdPosition = base + SIMD3(Float(target.east), 0.05, -Float(target.north)) }
    ring.isHidden = !landed
    ball.isHidden = false
    hint.text = landed ? "Follow the landing beacon" : data.phase == .Flight ? "Follow the ball" : "Ready for the kick"
    if shareView && CACurrentMediaTime() - lastShared >= 0.16 {
      lastShared = CACurrentMediaTime()
      shareFrame?(ar.snapshot())
    }
    let node = landed ? ring : ball
    let p = ar.projectPoint(node.position)
    let visible = p.z >= 0 && p.z <= 1 && bounds.insetBy(dx:16,dy:20).contains(CGPoint(x:CGFloat(p.x),y:CGFloat(p.y)))
    arrow.isHidden = visible
    if !visible, let pov = ar.pointOfView {
      let relative = pov.simdConvertPosition(node.simdPosition,from:nil)
      let dx = CGFloat(relative.x), dy = CGFloat(-relative.y)
      let angle = abs(dx)+abs(dy)<0.01 ? CGFloat.pi/2 : atan2(dy,dx)
      let rx = max(1,bounds.midX-20), ry = max(1,bounds.midY-55)
      let k = min(rx/max(0.001,abs(cos(angle))),ry/max(0.001,abs(sin(angle))))
      arrow.bounds = CGRect(x:0,y:0,width:38,height:38)
      arrow.center = CGPoint(x:bounds.midX+cos(angle)*k,y:bounds.midY+sin(angle)*k)
      arrow.transform = CGAffineTransform(rotationAngle:angle + .pi/2)
    }
  }
}
