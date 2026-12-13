// swift screen-pixels.swift diff <a.png> <b.png> <threshold>: prints one JSON line {x, y, w, h, max, pixels} for each region where
// the two captures of one size differ: a pixel differs when one of its red, green and blue channels differs by more than threshold
// of 255, the differing pixels are grouped in cells of 4 pixels, and the cells that touch (8 neighbours) form one region; x y w h are
// the box of its differing pixels and max the largest channel difference in it. Captures of different sizes print one region of the
// whole larger image with max 255.
// swift screen-pixels.swift sample <png> <boxes.json>: prints one JSON line for each box {x, y, w, h} (pixels) of the JSON array:
// {fill, top, right, bottom, left, ink, inkBox}: fill is the most common color inside the box less 2 pixels at each side, top, right,
// bottom and left the most common color of the row or column of 1 pixel at that edge of the box, ink the color farthest from fill among the pixels whose luminance differs from the
// luminance of fill by more than 40 of 255, and inkBox the box of those pixels (null when the box holds no ink). Colors are [r, g, b]
// in sRGB (scripts/measure-host-screens.mjs).
import AppKit
import Foundation

func fail(_ text: String, _ code: Int32) -> Never {
  FileHandle.standardError.write("screen-pixels: \(text)\n".data(using: .utf8)!)
  exit(code)
}

struct Picture { let width: Int; let height: Int; let data: [UInt8] }

func load(_ path: String) -> Picture {
  guard let image = NSImage(contentsOfFile: path), let picture = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    fail("cannot read the image \(path)", 1)
  }
  let width = picture.width, height = picture.height
  var data = [UInt8](repeating: 0, count: width * height * 4)
  let space = CGColorSpace(name: CGColorSpace.sRGB)!
  data.withUnsafeMutableBytes { bytes in
    let context = CGContext(data: bytes.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    context.draw(picture, in: CGRect(x: 0, y: 0, width: width, height: height))
  }
  return Picture(width: width, height: height, data: data)
}

func line(_ value: Any) {
  let data = try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
  print(String(data: data, encoding: .utf8)!)
}

func diff(_ a: Picture, _ b: Picture, _ threshold: Int) {
  if a.width != b.width || a.height != b.height {
    line(["x": 0, "y": 0, "w": max(a.width, b.width), "h": max(a.height, b.height), "max": 255, "pixels": -1])
    return
  }
  let cell = 4, cw = (a.width + cell - 1) / cell, ch = (a.height + cell - 1) / cell
  var cells = [Int](repeating: 0, count: cw * ch)
  var deltas = [UInt8](repeating: 0, count: a.width * a.height)
  for y in 0..<a.height {
    for x in 0..<a.width {
      let i = (y * a.width + x) * 4
      let d = max(abs(Int(a.data[i]) - Int(b.data[i])), abs(Int(a.data[i + 1]) - Int(b.data[i + 1])), abs(Int(a.data[i + 2]) - Int(b.data[i + 2])))
      if d > threshold { deltas[y * a.width + x] = UInt8(d); cells[(y / cell) * cw + x / cell] = 1 }
    }
  }
  var seen = [Bool](repeating: false, count: cw * ch)
  for start in 0..<(cw * ch) where cells[start] == 1 && !seen[start] {
    var stack = [start]; seen[start] = true
    var x0 = Int.max, y0 = Int.max, x1 = -1, y1 = -1, top = 0, count = 0
    while let c = stack.popLast() {
      let cx = c % cw, cy = c / cw
      for y in (cy * cell)..<min((cy + 1) * cell, a.height) {
        for x in (cx * cell)..<min((cx + 1) * cell, a.width) {
          let d = Int(deltas[y * a.width + x])
          if d > threshold { x0 = min(x0, x); y0 = min(y0, y); x1 = max(x1, x); y1 = max(y1, y); top = max(top, d); count += 1 }
        }
      }
      for ny in max(cy - 1, 0)...min(cy + 1, ch - 1) {
        for nx in max(cx - 1, 0)...min(cx + 1, cw - 1) {
          let n = ny * cw + nx
          if cells[n] == 1 && !seen[n] { seen[n] = true; stack.append(n) }
        }
      }
    }
    line(["x": x0, "y": y0, "w": x1 - x0 + 1, "h": y1 - y0 + 1, "max": top, "pixels": count])
  }
}

func sample(_ p: Picture, _ boxes: [[String: Double]]) {
  func at(_ x: Int, _ y: Int) -> [Int] { let i = (y * p.width + x) * 4; return [Int(p.data[i]), Int(p.data[i + 1]), Int(p.data[i + 2])] }
  func lum(_ c: [Int]) -> Double { 0.299 * Double(c[0]) + 0.587 * Double(c[1]) + 0.114 * Double(c[2]) }
  func mode(_ colors: [[Int]]) -> [Int]? {
    var counts: [[Int]: Int] = [:]
    for c in colors { counts[c, default: 0] += 1 }
    return counts.max { $0.value < $1.value || ($0.value == $1.value && lum($0.key) < lum($1.key)) }?.key
  }
  for box in boxes {
    let x0 = max(Int((box["x"] ?? 0).rounded(.down)), 0), y0 = max(Int((box["y"] ?? 0).rounded(.down)), 0)
    let x1 = min(Int(((box["x"] ?? 0) + (box["w"] ?? 0)).rounded(.up)), p.width), y1 = min(Int(((box["y"] ?? 0) + (box["h"] ?? 0)).rounded(.up)), p.height)
    if x1 <= x0 || y1 <= y0 { line(["fill": NSNull(), "top": NSNull(), "right": NSNull(), "bottom": NSNull(), "left": NSNull(), "ink": NSNull(), "inkBox": NSNull()]); continue }
    var inner: [[Int]] = []
    for y in y0..<y1 {
      for x in x0..<x1 {
        let c = at(x, y)
        if x >= x0 + 2 && x < x1 - 2 && y >= y0 + 2 && y < y1 - 2 { inner.append(c) }
      }
    }
    let top = (x0..<x1).map { at($0, y0) }, bottom = (x0..<x1).map { at($0, y1 - 1) }
    let left = (y0..<y1).map { at(x0, $0) }, right = (y0..<y1).map { at(x1 - 1, $0) }
    let fill = mode(inner.isEmpty ? top + right + bottom + left : inner)!
    var ink: [Int]? = nil, far = -1.0, ix0 = Int.max, iy0 = Int.max, ix1 = -1, iy1 = -1
    for y in y0..<y1 {
      for x in x0..<x1 {
        let c = at(x, y)
        if abs(lum(c) - lum(fill)) > 40 {
          ix0 = min(ix0, x); iy0 = min(iy0, y); ix1 = max(ix1, x); iy1 = max(iy1, y)
          let d = Double((c[0] - fill[0]) * (c[0] - fill[0]) + (c[1] - fill[1]) * (c[1] - fill[1]) + (c[2] - fill[2]) * (c[2] - fill[2]))
          if d > far { far = d; ink = c }
        }
      }
    }
    let inkBox: Any = ix1 < 0 ? NSNull() : ["x": ix0, "y": iy0, "w": ix1 - ix0 + 1, "h": iy1 - iy0 + 1]
    line(["fill": fill, "top": mode(top)!, "right": mode(right)!, "bottom": mode(bottom)!, "left": mode(left)!,
      "ink": (ink as Any?) ?? NSNull(), "inkBox": inkBox])
  }
}

let arguments = CommandLine.arguments
switch arguments.count > 1 ? arguments[1] : "" {
case "diff" where arguments.count == 5:
  guard let threshold = Int(arguments[4]) else { fail("the threshold \(arguments[4]) is no number", 2) }
  diff(load(arguments[2]), load(arguments[3]), threshold)
case "sample" where arguments.count == 4:
  guard let data = FileManager.default.contents(atPath: arguments[3]),
    let boxes = try? JSONSerialization.jsonObject(with: data) as? [[String: Double]]
  else { fail("cannot read the boxes \(arguments[3])", 1) }
  sample(load(arguments[2]), boxes)
default:
  fail("usage: swift screen-pixels.swift diff <a.png> <b.png> <threshold> | sample <png> <boxes.json>", 2)
}
