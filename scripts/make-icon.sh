#!/bin/bash
# Render the source logo (or editable SVG fallback) into a macOS iconset and ICNS bundle resource.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
PNG="$ROOT/resources/icon/DooTube-source.png"
SVG="$ROOT/resources/icon/DooTube.svg"
SOURCE="$SVG"
if [[ -f "$PNG" ]]; then
    SOURCE="$PNG"
fi
TEMP_DIR="$(/usr/bin/mktemp -d "${TMPDIR:-/tmp}/DooTube.XXXXXX")"
ICONSET="$TEMP_DIR/DooTube.iconset"
/bin/mkdir "$ICONSET"
trap '/bin/rm -rf "$TEMP_DIR"' EXIT

/usr/bin/swift - "$SOURCE" "$ICONSET" <<'SWIFT'
import AppKit
import Foundation

let sourceURL = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL(fileURLWithPath: CommandLine.arguments[2])
guard let image = NSImage(contentsOf: sourceURL) else {
    fatalError("Could not load icon source: \(sourceURL.path)")
}
let isRaster = sourceURL.pathExtension.lowercased() != "svg"
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
                                   bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                                   isPlanar: false, colorSpaceName: .deviceRGB,
                                   bytesPerRow: 0, bitsPerPixel: 0)!
        rep.size = NSSize(width: pixels, height: pixels)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        NSGraphicsContext.current?.imageInterpolation = .high
        let canvas = CGFloat(pixels)
        if isRaster {
            let side = canvas * 0.824
            let inset = (canvas - side) / 2.0
            let rect = NSRect(x: inset, y: inset, width: side, height: side)
            let radius = side * 0.225
            let path = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)

            if canvas >= 32 {
                NSGraphicsContext.saveGraphicsState()
                let shadow = NSShadow()
                shadow.shadowColor = NSColor(calibratedWhite: 0.0, alpha: 0.42)
                shadow.shadowOffset = NSSize(width: 0, height: -canvas * 0.02)
                shadow.shadowBlurRadius = canvas * 0.035
                shadow.set()
                NSColor(calibratedRed: 0.03, green: 0.04, blue: 0.06, alpha: 1.0).setFill()
                path.fill()
                NSGraphicsContext.restoreGraphicsState()
            }

            NSGraphicsContext.saveGraphicsState()
            path.addClip()
            image.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1)
            NSGraphicsContext.restoreGraphicsState()

            if canvas >= 32 {
                let rimInset = max(0.75, canvas * 0.0025)
                let rimRect = rect.insetBy(dx: rimInset / 2.0, dy: rimInset / 2.0)
                let rimPath = NSBezierPath(roundedRect: rimRect, xRadius: radius - rimInset / 2.0, yRadius: radius - rimInset / 2.0)
                rimPath.lineWidth = rimInset
                NSColor(calibratedRed: 0.43, green: 0.84, blue: 1.0, alpha: 0.28).setStroke()
                rimPath.stroke()
            }
        } else {
            image.draw(in: NSRect(x: 0, y: 0, width: canvas, height: canvas),
                       from: .zero, operation: .copy, fraction: 1)
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 1 ? "" : "@2x"
        let url = output.appendingPathComponent("icon_\(size)x\(size)\(suffix).png")
        try rep.representation(using: .png, properties: [:])!.write(to: url)
    }
}
SWIFT
/usr/bin/swift - "$ICONSET" "$ROOT/resources/icon/preview-small.png" <<'SWIFT'
import AppKit
import Foundation

let source = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL(fileURLWithPath: CommandLine.arguments[2])
let sizes = [16, 32, 64, 128]
let gap = 16
let height = 128
let width = sizes.count * height + gap * (sizes.count - 1)
let strip = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height,
                             bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
                             isPlanar: false, colorSpaceName: .deviceRGB,
                             bytesPerRow: 0, bitsPerPixel: 0)!
strip.size = NSSize(width: width, height: height)
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: strip)
NSGraphicsContext.current?.imageInterpolation = .none
var x = 0
for size in sizes {
    let filename: String
    if size == 64 {
        filename = "icon_32x32@2x.png"
    } else {
        filename = "icon_\(size)x\(size).png"
    }
    guard let image = NSImage(contentsOf: source.appendingPathComponent(filename)) else {
        fatalError("Could not read \(filename)")
    }
    image.draw(in: NSRect(x: x, y: 0, width: height, height: height),
               from: .zero, operation: .copy, fraction: 1)
    x += height + gap
}
NSGraphicsContext.restoreGraphicsState()
try strip.representation(using: .png, properties: [:])!.write(to: output)
SWIFT

/usr/bin/iconutil -c icns "$ICONSET" -o "$ROOT/resources/DooTube.icns"
/usr/bin/sips -s format png -z 512 512 "$ICONSET/icon_512x512.png" --out "$ROOT/resources/icon/preview-512.png" >/dev/null
