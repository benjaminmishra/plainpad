import AppKit
import Foundation

let outputDir = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "src/macos/PlainPad.iconset", isDirectory: true)
let fileManager = FileManager.default

let specs: [(String, CGFloat)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

try fileManager.createDirectory(at: outputDir, withIntermediateDirectories: true)

func color(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat) -> NSColor {
    NSColor(calibratedRed: red / 255.0, green: green / 255.0, blue: blue / 255.0, alpha: 1.0)
}

func drawIcon(size: CGFloat) -> NSImage {
    let image = NSImage(size: NSSize(width: size, height: size))
    image.lockFocus()

    let canvas = NSRect(x: 0, y: 0, width: size, height: size)
    let radius = size * 0.22

    let background = NSBezierPath(roundedRect: canvas, xRadius: radius, yRadius: radius)
    let gradient = NSGradient(colors: [color(18, 22, 33), color(40, 72, 128)])!
    gradient.draw(in: background, angle: 90)

    let glow = NSBezierPath(ovalIn: NSRect(x: size * 0.18, y: size * 0.55, width: size * 0.62, height: size * 0.30))
    color(255, 214, 127).withAlphaComponent(0.12).setFill()
    glow.fill()

    let paperRect = NSRect(x: size * 0.22, y: size * 0.16, width: size * 0.56, height: size * 0.68)
    let paper = NSBezierPath(roundedRect: paperRect, xRadius: size * 0.06, yRadius: size * 0.06)
    color(247, 243, 233).setFill()
    paper.fill()

    let fold = NSBezierPath()
    fold.move(to: NSPoint(x: paperRect.maxX - size * 0.14, y: paperRect.maxY))
    fold.line(to: NSPoint(x: paperRect.maxX, y: paperRect.maxY))
    fold.line(to: NSPoint(x: paperRect.maxX, y: paperRect.maxY - size * 0.14))
    fold.close()
    color(225, 217, 203).setFill()
    fold.fill()

    let lineColor = color(128, 138, 162)
    for idx in 0..<4 {
        let y = paperRect.maxY - size * (0.16 + CGFloat(idx) * 0.11)
        let line = NSBezierPath(roundedRect: NSRect(x: paperRect.minX + size * 0.07, y: y, width: paperRect.width - size * 0.20, height: size * 0.02), xRadius: size * 0.01, yRadius: size * 0.01)
        lineColor.withAlphaComponent(0.9).setFill()
        line.fill()
    }

    let accent = NSBezierPath(roundedRect: NSRect(x: paperRect.minX + size * 0.07, y: paperRect.minY + size * 0.09, width: paperRect.width * 0.42, height: size * 0.028), xRadius: size * 0.014, yRadius: size * 0.014)
    color(76, 161, 255).setFill()
    accent.fill()

    var penBodyRect = NSRect(x: size * 0.43, y: size * 0.21, width: size * 0.15, height: size * 0.42)
    let penCenter = NSPoint(x: size * 0.57, y: size * 0.35)

    let body = NSBezierPath(roundedRect: penBodyRect, xRadius: size * 0.03, yRadius: size * 0.03)
    let bodyTransform = NSAffineTransform()
    bodyTransform.translateX(by: penCenter.x, yBy: penCenter.y)
    bodyTransform.rotate(byDegrees: -28)
    bodyTransform.translateX(by: -penCenter.x, yBy: -penCenter.y)
    body.transform(using: bodyTransform as AffineTransform)
    color(255, 186, 65).setFill()
    body.fill()

    penBodyRect.origin.y += size * 0.30
    penBodyRect.size.height = size * 0.09
    let band = NSBezierPath(roundedRect: penBodyRect, xRadius: size * 0.02, yRadius: size * 0.02)
    band.transform(using: bodyTransform as AffineTransform)
    color(38, 47, 68).setFill()
    band.fill()

    let tip = NSBezierPath()
    tip.move(to: NSPoint(x: size * 0.47, y: size * 0.18))
    tip.line(to: NSPoint(x: size * 0.60, y: size * 0.24))
    tip.line(to: NSPoint(x: size * 0.54, y: size * 0.10))
    tip.close()
    color(38, 47, 68).setFill()
    tip.fill()

    let shadow = NSShadow()
    shadow.shadowBlurRadius = size * 0.03
    shadow.shadowOffset = NSSize(width: 0, height: -size * 0.015)
    shadow.shadowColor = NSColor.black.withAlphaComponent(0.18)
    shadow.set()
    paper.fill()

    image.unlockFocus()
    return image
}

func pngData(for image: NSImage, size: CGFloat) -> Data? {
    guard
        let tiffData = image.tiffRepresentation,
        let bitmap = NSBitmapImageRep(data: tiffData)
    else {
        return nil
    }

    bitmap.size = NSSize(width: size, height: size)
    return bitmap.representation(using: .png, properties: [:])
}

for (name, size) in specs {
    let image = drawIcon(size: size)
    guard let data = pngData(for: image, size: size) else {
        fputs("failed to encode \(name)\n", stderr)
        exit(1)
    }
    try data.write(to: outputDir.appendingPathComponent(name))
}
