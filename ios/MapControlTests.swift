#if DEBUG
import MapKit
import XCTest
@testable import Gallery

final class MapControlTests: XCTestCase {
  @MainActor func testMapRotationReportsTheCompassBearingAtScreenTop() async {
    let window = UIWindow(frame:CGRect(x:0, y:0, width:320, height:400))
    let controller = UIViewController()
    window.rootViewController = controller
    let map = NoteMap(frame:window.bounds)
    controller.view.addSubview(map)
    window.isHidden = false
    defer { window.isHidden = true }
    let rotated = expectation(description:"Map reports east at the top")
    map.key = "field"
    map.emit = { event in
      if event["kind"] as? String == "map_heading", event["key"] as? String == "field",
         event["degrees"] as? Int == 90 { rotated.fulfill() }
    }
    map.bind([:])
    map.setCamera(MKMapCamera(lookingAtCenter:CLLocationCoordinate2D(latitude:48, longitude:8),
                              fromDistance:320, pitch:0, heading:90), animated:false)
    await fulfillment(of:[rotated], timeout:5)
  }

  @MainActor func testAimUpdatesKeepTheRangeRingMounted() throws {
    let map = NoteMap(frame:CGRect(x:0, y:0, width:240, height:240))
    func line(_ longitude: Double) -> Object {
      ["kind":"polyline", "color":"#D44A22",
       "points":[["latitude":48.0,"longitude":8.0], ["latitude":48.0,"longitude":longitude]]]
    }
    let ring = line(8.002)
    map.bind(["overlays":[line(8.001), ring]])
    let original = map.overlays.compactMap { $0 as? MKPolyline }
    XCTAssertEqual(original.count, 2)
    XCTAssertTrue(map.patchOverlays([[0, line(8.003)]]))
    let updated = map.overlays.compactMap { $0 as? MKPolyline }
    XCTAssertEqual(updated.count, 2)
    XCTAssertTrue(updated.contains { $0 === original[1] })
    XCTAssertFalse(updated.contains { $0 === original[0] })
  }

  @MainActor func testProjectedGuideTracksCameraAndReusesLayers() throws {
    let map = NoteMap(frame:CGRect(x:0, y:0, width:320, height:400))
    let origin = CLLocationCoordinate2D(latitude:48, longitude:8)
    let start = ["latitude":48.0, "longitude":8.0]
    func guide(_ longitude: Double) -> Object {
      ["kind":"line_with_endpoint", "start":start, "end":["latitude":48.0, "longitude":longitude],
       "radius_m":2.5, "color":"#D44A22", "label":"Aim point"]
    }
    let ring: Object = ["kind":"circle", "center":start, "radius_m":25.0, "color":"#308552"]
    map.setRegion(MKCoordinateRegion(center:origin, latitudinalMeters:120, longitudinalMeters:120), animated:false)
    map.bind(["overlays":[guide(8.0001), ring]])
    let surface = try XCTUnwrap(map.subviews.first { $0.accessibilityLabel == "Aim point" })
    XCTAssertFalse(surface.isUserInteractionEnabled)
    let line = try XCTUnwrap(surface.layer.sublayers?.first as? CAShapeLayer)
    let tip = try XCTUnwrap(surface.layer.sublayers?.last as? CAShapeLayer)
    let circle = try XCTUnwrap(map.overlays.first as? MKCircle)
    for i in 1...20 {
      let lon = 8.0 + (i.isMultiple(of:2) ? 0.0002 : -0.0002)
      XCTAssertTrue(map.patchOverlays([[0, guide(lon)]]))
      XCTAssertEqual(line.path?.currentPoint, map.convert(CLLocationCoordinate2D(latitude:48, longitude:lon), toPointTo:surface))
    }
    let camera = MKMapCamera(lookingAtCenter:CLLocationCoordinate2D(latitude:48.0001, longitude:8.0001),
                             fromDistance:320, pitch:30, heading:70)
    map.setCamera(camera, animated:false)
    map.layoutIfNeeded()
    map.mapViewDidChangeVisibleRegion(map)
    let point = map.convert(CLLocationCoordinate2D(latitude:48, longitude:8.0002), toPointTo:surface)
    XCTAssertEqual(line.path?.currentPoint, point)
    XCTAssertTrue(try XCTUnwrap(tip.path).contains(point))
    XCTAssertTrue(surface.layer.sublayers?.first === line && surface.layer.sublayers?.last === tip)
    XCTAssertTrue(map.overlays.count == 1 && map.overlays.first as? MKCircle === circle)
    map.bind(["overlays":[ring]])
    XCTAssertNil(surface.superview)
  }

  @MainActor func testPinGlyphAndIndependentCircleOverlays() throws {
    let map = NoteMap(frame:CGRect(x:0, y:0, width:240, height:240))
    let center = ["latitude":48.0, "longitude":8.0]
    func circle(_ radius: Double, _ color: String) -> Object {
      ["kind":"circle", "center":center, "radius_m":radius, "color":color, "label":"Zone"]
    }
    let zone = circle(12, "#308552")
    let accuracy = circle(4, "#1976D2")
    var pin: Object = ["id":2, "title":"Landing", "point":center, "glyph":"🚩"]
    map.bind(["pins":[pin], "overlays":[zone, accuracy]])
    let annotation = try XCTUnwrap(map.annotations.first { $0.title == "Landing" })
    func glyph() -> String? {
      (map.mapView(map, viewFor:annotation) as? MKMarkerAnnotationView)?.glyphText
    }
    XCTAssertEqual(glyph(), "🚩")
    XCTAssertEqual(map.overlays.compactMap { ($0 as? MKCircle)?.radius }.sorted(), [4,12])
    pin.removeValue(forKey:"glyph")
    map.bind(["pins":[pin], "overlays":[accuracy]])
    XCTAssertNil(glyph())
    XCTAssertEqual(map.overlays.compactMap { ($0 as? MKCircle)?.radius }, [4])
    map.bind(["pins":[], "overlays":[]])
    XCTAssertTrue(map.overlays.isEmpty)
  }
}
#endif
