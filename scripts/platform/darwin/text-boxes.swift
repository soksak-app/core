// swift text-boxes.swift <png>: prints one JSON line {"text", "x", "y", "w", "h"} for each text line that the Vision text
// recognition of macOS finds in the image, the box in pixels from the top left corner (scripts/measure-room-hosts.mjs).
import AppKit
import Foundation
import Vision

let arguments = CommandLine.arguments
guard arguments.count == 2 else {
  FileHandle.standardError.write("usage: swift text-boxes.swift <png>\n".data(using: .utf8)!)
  exit(2)
}
guard let image = NSImage(contentsOfFile: arguments[1]),
  let picture = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
else {
  FileHandle.standardError.write("text-boxes: cannot read the image \(arguments[1])\n".data(using: .utf8)!)
  exit(1)
}
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = ["ko-KR", "en-US"]
request.usesLanguageCorrection = false
do {
  try VNImageRequestHandler(cgImage: picture).perform([request])
} catch {
  FileHandle.standardError.write("text-boxes: the text recognition failed: \(error)\n".data(using: .utf8)!)
  exit(1)
}
let width = Double(picture.width), height = Double(picture.height)
for observation in request.results ?? [] {
  guard let text = observation.topCandidates(1).first?.string else { continue }
  let box = observation.boundingBox
  let line: [String: Any] = [
    "text": text, "x": box.minX * width, "y": (1 - box.maxY) * height, "w": box.width * width, "h": box.height * height,
  ]
  let data = try! JSONSerialization.data(withJSONObject: line, options: [.sortedKeys])
  print(String(data: data, encoding: .utf8)!)
}
