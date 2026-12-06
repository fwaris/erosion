import MapKit
import UIKit

private final class MapLineView: UIView {
  let line = CAShapeLayer()
  let tip = CAShapeLayer()
  var start: CLLocationCoordinate2D
  var end: CLLocationCoordinate2D
  var radius: Double

  init(start: CLLocationCoordinate2D, end: CLLocationCoordinate2D, radius: Double) {
    self.start = start
    self.end = end
    self.radius = radius
    super.init(frame: .zero)
    isUserInteractionEnabled = false
    isAccessibilityElement = true
    accessibilityTraits = .image
    clipsToBounds = true
    line.lineWidth = 4
    line.lineCap = .round
    line.fillColor = nil
    tip.lineWidth = 2
    layer.addSublayer(line)
    layer.addSublayer(tip)
  }

  required init?(coder: NSCoder) { fatalError() }

  func project(on map: MKMapView) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    defer { CATransaction.commit() }
    frame = map.bounds
    let segment = CGMutablePath()
    segment.move(to: map.convert(start, toPointTo: self))
    segment.addLine(to: map.convert(end, toPointTo: self))
    line.path = segment
    let center = MKMapPoint(end)
    let r = radius * MKMapPointsPerMeterAtLatitude(end.latitude)
    let perimeter = CGMutablePath()
    for i in 0..<24 {
      let angle = Double(i) * .pi / 12
      let point = MKMapPoint(x:center.x + r * cos(angle), y:center.y + r * sin(angle))
      let p = map.convert(point.coordinate, toPointTo: self)
      if i == 0 { perimeter.move(to:p) } else { perimeter.addLine(to:p) }
    }
    perimeter.closeSubpath()
    tip.path = perimeter
    accessibilityFrame = UIAccessibility.convertToScreenCoordinates(segment.boundingBoxOfPath.union(perimeter.boundingBoxOfPath), in: self)
  }
}

final class NoteMap: MKMapView, MKMapViewDelegate {
  private final class Pin: MKPointAnnotation { var id = 0; var glyph: String? }
  private var pins: [Int: Pin] = [:]
  private var revision: Int?
  var emit: ((Object) -> Void)?
  private var circles: [MKCircle] = []
  private var circleColors: [ObjectIdentifier: UIColor] = [:]
  private var lines: [MKPolyline] = []
  private var lineStyles: [ObjectIdentifier: UIColor] = [:]
  private var descriptions: [Object] = []
  private var previousLines: [Object] = []
  private var guides: [Int: MapLineView] = [:]
  var key = ""
  func bind(_ node: Object) {
    delegate = self
    descriptions = node["overlays"] as? [Object] ?? []
    updateOverlays()
    var keep = Set<Int>()
    for item in node["pins"] as? [Object] ?? [] {
      guard let id = item["id"] as? Int, let coord = Self.point(item["point"]) else { continue }
      keep.insert(id)
      let pin = pins[id] ?? Pin()
      pin.id = id
      pin.glyph = item["glyph"] as? String
      if let marker = view(for:pin) as? MKMarkerAnnotationView {
        marker.glyphText = pin.glyph
        marker.displayPriority = pin.glyph == nil ? .defaultHigh : .required
      }
      pin.title = item["title"] as? String
      if pin.coordinate.latitude != coord.latitude || pin.coordinate.longitude != coord.longitude {
        pin.coordinate = coord
      }
      view(for: pin)?.accessibilityLabel = pin.title
      if pins[id] == nil {
        pins[id] = pin
        addAnnotation(pin)
      }
    }
    for id in pins.keys.filter({ !keep.contains($0) }) {
      if let pin = pins.removeValue(forKey: id) { removeAnnotation(pin) }
    }
    if let seq = node["recenter"] as? Int, revision != seq, let center = Self.point(node["center"])
    {
      revision = seq
      let span = min(
        180,
        360 / pow(2, (node["zoom"] as? Double ?? 13))
          * Double(max(1, bounds.width == 0 ? 360 : bounds.width)) / 256)
      setRegion(
        MKCoordinateRegion(
          center: center, span: MKCoordinateSpan(latitudeDelta: span, longitudeDelta: span)),
        animated: false)
    }
  }
  func patchOverlays(_ value: Any?) -> Bool {
    guard let changes = value as? [[Any]] else { return false }
    var guidesOnly = true
    for change in changes {
      guard change.count == 2, let index = change[0] as? Int, descriptions.indices.contains(index),
        let item = change[1] as? Object else { return false }
      if item["kind"] as? String == "line_with_endpoint", descriptions[index]["kind"] as? String == "line_with_endpoint" {
        updateGuide(index, item)
      } else {
        guidesOnly = false
      }
      descriptions[index] = item
    }
    if !guidesOnly { updateOverlays() }
    return true
  }

  private func updateOverlays() {
    for index in guides.keys.filter({ !descriptions.indices.contains($0) || descriptions[$0]["kind"] as? String != "line_with_endpoint" }) {
      guides.removeValue(forKey:index)?.removeFromSuperview()
    }
    for (index, item) in descriptions.enumerated() where item["kind"] as? String == "line_with_endpoint" {
      updateGuide(index, item)
    }
    updateCircles(descriptions)
    let paths = descriptions.filter { $0["kind"] as? String == "polyline" }
    var index = 0
    for path in paths {
      if previousLines.indices.contains(index), previousLines[index] as NSDictionary == path as NSDictionary {
        index += 1
        continue
      }
      let coords = (path["points"] as? [Object] ?? []).compactMap { Self.point($0) }
      guard coords.count >= 2, let color = themeColor(path["color"] as? String) else { continue }
      let line = MKPolyline(coordinates:coords, count:coords.count)
      lineStyles[ObjectIdentifier(line)] = color
      if index < lines.count {
        let previous = lines[index]
        insertOverlay(line, above:previous)
        removeOverlay(previous)
        lineStyles.removeValue(forKey:ObjectIdentifier(previous))
        lines[index] = line
        previousLines[index] = path
      } else {
        addOverlay(line)
        lines.append(line)
        previousLines.append(path)
      }
      index += 1
    }
    while lines.count > index {
      let removed = lines.removeLast()
      removeOverlay(removed)
      lineStyles.removeValue(forKey:ObjectIdentifier(removed))
      previousLines.removeLast()
    }
  }
  private func updateGuide(_ index: Int, _ item: Object) {
    guard let start = Self.point(item["start"]), let end = Self.point(item["end"]),
      let radius = item["radius_m"] as? Double, radius.isFinite, radius > 0,
      let color = themeColor(item["color"] as? String) else {
      guides.removeValue(forKey:index)?.removeFromSuperview()
      return
    }
    let view = guides[index] ?? MapLineView(start:start, end:end, radius:radius)
    if guides[index] == nil {
      addSubview(view)
      guides[index] = view
    }
    view.start = start
    view.end = end
    view.radius = radius
    view.accessibilityLabel = item["label"] as? String
    view.line.strokeColor = color.cgColor
    view.tip.strokeColor = color.cgColor
    view.tip.fillColor = color.withAlphaComponent(0.2).cgColor
    view.project(on:self)
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    for guide in guides.values { guide.project(on:self) }
  }

  private var lastHeading: Int?
  func mapViewDidChangeVisibleRegion(_ mapView: MKMapView) {
    for guide in guides.values { guide.project(on:self) }
    guard camera.heading.isFinite else { return }
    let heading = Int(camera.heading.rounded() + 360) % 360
    guard heading != lastHeading else { return }
    lastHeading = heading
    DispatchQueue.main.async { [weak self] in
      guard let self, self.window != nil, self.lastHeading == heading else { return }
      self.emit?(["kind":"map_heading", "key":self.key, "degrees":heading])
    }
  }

  private func updateCircles(_ descriptions: [Object]) {
    var index = 0
    for item in descriptions {
      guard item["kind"] as? String == "circle", let center = Self.point(item["center"]),
        let radius = item["radius_m"] as? Double, radius.isFinite, radius > 0,
        let color = themeColor(item["color"] as? String) else { continue }
      let title = item["label"] as? String
      defer { index += 1 }
      if index < circles.count {
        let previous = circles[index]
        if previous.coordinate.latitude == center.latitude, previous.coordinate.longitude == center.longitude,
           previous.radius == radius, previous.title == title, circleColors[ObjectIdentifier(previous)] == color { continue }
        removeOverlay(previous)
        circleColors.removeValue(forKey:ObjectIdentifier(previous))
      }
      let circle = MKCircle(center:center, radius:radius)
      circle.title = title
      circleColors[ObjectIdentifier(circle)] = color
      if index == circles.count { circles.append(circle) } else { circles[index] = circle }
      insertOverlay(circle, at:index)
    }
    while circles.count > index {
      let removed = circles.removeLast()
      removeOverlay(removed)
      circleColors.removeValue(forKey:ObjectIdentifier(removed))
    }
  }
  func mapView(_ mapView: MKMapView, rendererFor overlay: MKOverlay) -> MKOverlayRenderer {
    if let line = overlay as? MKPolyline {
      let renderer = MKPolylineRenderer(polyline:line)
      renderer.strokeColor = lineStyles[ObjectIdentifier(line)]
      renderer.lineWidth = 4
      renderer.lineCap = .round
      renderer.lineJoin = .round
      return renderer
    }
    guard let circle = overlay as? MKCircle else { return MKOverlayRenderer(overlay:overlay) }
    let renderer = MKCircleRenderer(circle:circle)
    let color = circleColors[ObjectIdentifier(circle)] ?? .clear
    renderer.fillColor = color.withAlphaComponent(0.2)
    renderer.strokeColor = color
    renderer.lineWidth = 2
    return renderer
  }
  private static func point(_ value: Any?) -> CLLocationCoordinate2D? {
    guard let p = value as? [String: Double], let lat = p["latitude"], let lon = p["longitude"]
    else { return nil }
    let coord = CLLocationCoordinate2D(latitude: lat, longitude: lon)
    return CLLocationCoordinate2DIsValid(coord) ? coord : nil
  }
  func mapView(_ mapView:MKMapView, viewFor annotation:MKAnnotation)->MKAnnotationView? {
    guard let pin=annotation as? Pin else {return nil}
    let marker=mapView.dequeueReusableAnnotationView(withIdentifier:"note-pin") as? MKMarkerAnnotationView
      ?? MKMarkerAnnotationView(annotation:pin,reuseIdentifier:"note-pin")
    marker.annotation=pin
    marker.glyphText=pin.glyph
    marker.displayPriority = pin.glyph == nil ? .defaultHigh : .required
    marker.isAccessibilityElement=true
    marker.accessibilityIdentifier="pin/\(pin.id)"
    marker.accessibilityLabel=pin.title
    return marker
  }
  func mapView(_ mapView: MKMapView, didSelect view: MKAnnotationView) {
    guard let pin = view.annotation as? Pin else { return }
    emit?(["kind": "pick", "key": key, "id": pin.id])
  }
  func mapView(_ mapView: MKMapView, regionDidChangeAnimated animated: Bool) {
    guard region.span.longitudeDelta > 0, bounds.width > 0 else { return }
    let zoom = log2(360 * Double(bounds.width) / (256 * region.span.longitudeDelta))
    emit?([
      "kind": "map_idle", "key": key, "zoom": zoom,
      "center": ["latitude": centerCoordinate.latitude, "longitude": centerCoordinate.longitude],
    ])
  }
}
