import AppKit
import Foundation

let destination = URL(fileURLWithPath: CommandLine.arguments[1])
for size in [16, 32, 128, 256, 512] {
  for scale in 1...2 {
    let pixels = size * scale
    let bitmap = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: pixels,
      pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
      isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    let factor = CGFloat(pixels) / 64
    NSGraphicsContext.current!.cgContext.scaleBy(x: factor, y: factor)
    NSColor(red: 0.045, green: 0.096, blue: 0.09, alpha: 1).setFill()
    NSBezierPath(roundedRect: NSRect(x: 3, y: 3, width: 58, height: 58), xRadius: 13, yRadius: 13)
      .fill()
    NSColor(red: 0.51, green: 1, blue: 0.69, alpha: 1).setFill()
    for polygon in [
      [[10, 16], [28, 50], [37, 50], [19, 16]],
      [[25, 16], [40, 43], [54, 16], [44, 16], [40, 24], [35, 16]],
    ] {
      let mark = NSBezierPath()
      for (i, pair) in polygon.enumerated() {
        let pt = NSPoint(x: pair[0], y: pair[1])
        if i == 0 { mark.move(to: pt) } else { mark.line(to: pt) }
      }
      mark.close()
      mark.fill()
    }
    let file = "icon_\(size)x\(size)" + (scale == 2 ? "@2x" : "") + ".png"
    try bitmap.representation(using: .png, properties: [:])!.write(
      to: destination.appendingPathComponent(file))
  }
}
