#if DEBUG
import UIKit
import XCTest
@testable import Gallery

final class CanvasPathTests: XCTestCase {
  @MainActor func testFilledAndStrokedCurves() throws {
    let commands: [[String: Any]] = [
      ["op":"move", "x":8, "y":32],
      ["op":"quad", "cx":32, "cy":0, "x":56, "y":32],
      ["op":"cubic", "cx1":56, "cy1":56, "cx2":8, "cy2":56, "x":8, "y":32],
      ["op":"close"]
    ]
    let view = CanvasView(frame:CGRect(x:0, y:0, width:64, height:64))
    view.bind(["width":64, "height":64, "shapes":[
      ["shape":"path", "path":commands, "paint":"fill", "color":"#00FF00"],
      ["shape":"path", "path":commands, "paint":"stroke", "color":"#FF0000", "width":4]
    ]])
    let ctx = try XCTUnwrap(CGContext(data:nil, width:64, height:64, bitsPerComponent:8,
      bytesPerRow:256, space:CGColorSpaceCreateDeviceRGB(),
      bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue))
    ctx.translateBy(x:0, y:64)
    ctx.scaleBy(x:1, y:-1)
    UIGraphicsPushContext(ctx)
    view.draw(view.bounds)
    UIGraphicsPopContext()
    let pixels = try XCTUnwrap(ctx.data).assumingMemoryBound(to:UInt8.self)
    func rgba(_ x: Int, _ y: Int) -> [UInt8] {
      let p = pixels.advanced(by:4 * (y * 64 + x))
      return Array(UnsafeBufferPointer(start:p, count:4))
    }
    XCTAssertEqual(rgba(32,32), [0,255,0,255])
    XCTAssertEqual(rgba(32,16), [255,0,0,255])
    XCTAssertEqual(rgba(32,50), [255,0,0,255])
    XCTAssertEqual(rgba(32,8), [0,0,0,0])
  }
}
#endif
