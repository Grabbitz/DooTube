#!/bin/bash
# Render the supplied ribbon artwork into a macOS iconset and ICNS bundle resource.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
TEMP_DIR="$(/usr/bin/mktemp -d "${TMPDIR:-/tmp}/DooTube.XXXXXX")"
ICONSET="$TEMP_DIR/DooTube.iconset"
/bin/mkdir "$ICONSET"
trap '/bin/rm -rf "$TEMP_DIR"' EXIT

/usr/bin/swift - "$ROOT/resources/icon" "$ICONSET" <<'SWIFT'
import AppKit

let assets = URL(fileURLWithPath: CommandLine.arguments[1])
let iconset = URL(fileURLWithPath: CommandLine.arguments[2])
guard let filled = NSImage(contentsOf: assets.appendingPathComponent("Filled.jpeg")),
      let glass = NSImage(contentsOf: assets.appendingPathComponent("Glass.jpeg")) else {
    fatalError("Could not load Filled.jpeg and Glass.jpeg from \(assets.path)")
}

func bitmap(width: Int, height: Int, draw: () -> Void) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height,
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                               isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    draw()
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

func drawIcon(_ pixels: Int) {
    // Fine glass edges disappear at small pixel sizes.
    let image = pixels <= 64 ? filled : glass
    let canvas = CGFloat(pixels)
    let side = canvas * 0.824
    let inset = (canvas - side) / 2
    let rect = NSRect(x: inset, y: inset, width: side, height: side)
    let radius = side * 0.225
    let path = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
    if pixels >= 32 {
        NSGraphicsContext.saveGraphicsState()
        let shadow = NSShadow()
        shadow.shadowColor = NSColor(white: 0, alpha: 0.42)
        shadow.shadowOffset = NSSize(width: 0, height: -canvas * 0.02)
        shadow.shadowBlurRadius = canvas * 0.035
        shadow.set()
        NSColor.black.setFill()
        path.fill()
        NSGraphicsContext.restoreGraphicsState()
    }

    // Trim the black margins and lift the slightly low mark to the vertical center.
    let size = image.size.width * (pixels <= 32 ? 0.75 : 0.82)
    let crop = NSRect(x: image.size.width * 0.5 - size / 2, y: image.size.height * 0.492 - size / 2,
                      width: size, height: size)
    NSGraphicsContext.saveGraphicsState()
    path.addClip()
    NSGraphicsContext.current?.imageInterpolation = .high
    image.draw(in: rect, from: crop, operation: .sourceOver, fraction: 1)
    NSGraphicsContext.restoreGraphicsState()

    if pixels >= 32 {
        let line = max(0.75, canvas * 0.0025)
        let rim = NSBezierPath(roundedRect: rect.insetBy(dx: line / 2, dy: line / 2),
                               xRadius: radius - line / 2, yRadius: radius - line / 2)
        rim.lineWidth = line
        NSColor(white: 1, alpha: 0.23).setStroke()
        rim.stroke()
    }
}

let previewSizes = [16, 32, 64, 128]
var previews = [Int: NSBitmapImageRep]()
var rendered = [Int: URL]()
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let suffix = scale == 1 ? "" : "@2x"
        let url = iconset.appendingPathComponent("icon_\(size)x\(size)\(suffix).png")
        if let existing = rendered[pixels] {
            try FileManager.default.linkItem(at: existing, to: url)
            continue
        }
        let rep = bitmap(width: pixels, height: pixels) { drawIcon(pixels) }
        try rep.representation(using: .png, properties: [:])!.write(to: url)
        rendered[pixels] = url
        if previewSizes.contains(pixels) { previews[pixels] = rep }
    }
}
let strip = bitmap(width: 144 * previewSizes.count - 16, height: 128) {
    NSGraphicsContext.current?.imageInterpolation = .none
    for (index, size) in previewSizes.enumerated() {
        previews[size]!.draw(in: NSRect(x: index * 144, y: 0, width: 128, height: 128))
    }
}
try strip.representation(using: .png, properties: [:])!.write(to: assets.appendingPathComponent("preview-small.png"))
SWIFT

/usr/bin/iconutil -c icns "$ICONSET" -o "$ROOT/resources/DooTube.icns"
/bin/cp "$ICONSET/icon_512x512.png" "$ROOT/resources/icon/preview-512.png"
