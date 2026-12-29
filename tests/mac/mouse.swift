// A person's hand for tests/mac/test.sh. `drag` carries a file onto another app's window with a real drag, which a
// small window of its own starts; `click` presses the mouse there; `key` brings the app forward and presses the key
// with the code x. x and y are points from the window's top left
// corner, or from its bottom right one when negative.
// `pull` presses at one place and lets go at another. `look` says which colour a screenshot has at a
// place on the screen.
// swift mouse.swift drag <app name> <x> <y> <file> | click <app name> <x> <y> | key <app name> <code> 0 [cmd]
//   | pull <app name> <x> <y> <to x> <to y> | look <screenshot> <x> <y>
// `frame` saves the picture a video has at a second, and `cards` prints which seconds of a video, looked at every half
// second, have the dark ground of a B-roll card in all four corners.
//   | frame <video> <second> <picture> | cards <video>
// `read` prints the text on a screenshot, `press` finds a text on the screen now and clicks it. With | between them,
// any of several texts will do.
//   | read <screenshot> | press <text>
import AVFoundation
import AppKit
import Vision

let given = CommandLine.arguments
let file = URL(fileURLWithPath: given.count > 5 ? given[5] : "/")
let owner = given[2]

final class Source: NSView, NSDraggingSource {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func draw(_ rect: NSRect) { NSColor.systemOrange.setFill(); rect.fill() }
    override func mouseDown(with event: NSEvent) {
        let item = NSDraggingItem(pasteboardWriter: file as NSURL)
        item.setDraggingFrame(bounds, contents: NSWorkspace.shared.icon(forFile: file.path))
        beginDraggingSession(with: [item], event: event, source: self)
        print("drag started")
    }
    func draggingSession(_ s: NSDraggingSession, sourceOperationMaskFor c: NSDraggingContext) -> NSDragOperation { .copy }
    func draggingSession(_ s: NSDraggingSession, endedAt p: NSPoint, operation: NSDragOperation) {
        print("drag ended, operation \(operation.rawValue)")  // 0: nobody took it
        exit(operation.rawValue == 0 ? 1 : 0)
    }
}

if given[1] == "look" {
    guard let data = FileManager.default.contents(atPath: owner), let picture = NSBitmapImageRep(data: data) else { print("no picture"); exit(2) }
    let dots = Double(picture.pixelsWide) / Double(NSScreen.screens[0].frame.width)
    guard let colour = picture.colorAt(x: Int(Double(given[3])! * dots), y: Int(Double(given[4])! * dots))?.usingColorSpace(.sRGB) else { print("no colour"); exit(2) }
    print(Int(colour.redComponent * 255), Int(colour.greenComponent * 255), Int(colour.blueComponent * 255))
    exit(0)
}

/// The picture of a video at a second.
func still(_ video: AVAsset, _ second: Double) -> CGImage? {
    let maker = AVAssetImageGenerator(asset: video)
    maker.appliesPreferredTrackTransform = true
    maker.requestedTimeToleranceBefore = .zero
    maker.requestedTimeToleranceAfter = .zero
    return try? maker.copyCGImage(at: CMTime(seconds: second, preferredTimescale: 600), actualTime: nil)
}
if given[1] == "frame" {
    guard let picture = still(AVURLAsset(url: URL(fileURLWithPath: owner)), Double(given[3])!),
        let data = NSBitmapImageRep(cgImage: picture).representation(using: .png, properties: [:]) else { print("no picture"); exit(2) }
    try! data.write(to: URL(fileURLWithPath: given[4]))
    exit(0)
}
if given[1] == "cards" {
    let video = AVURLAsset(url: URL(fileURLWithPath: owner))
    var found: [String] = []
    for half in 0..<Int(CMTimeGetSeconds(video.duration) * 2) {
        guard let picture = still(video, Double(half) / 2) else { continue }
        let (rep, w, h) = (NSBitmapImageRep(cgImage: picture), picture.width, picture.height)
        // The ground is #111216. A few levels are lost in the making.
        let corners: [(Int, Int)] = [(9, 9), (w - 10, 9), (9, h - 10), (w - 10, h - 10)]
        let dark = corners.allSatisfy { (x: Int, y: Int) -> Bool in
            guard let c = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { return false }
            let red: Double = abs(Double(c.redComponent) * 255 - 17)
            let green: Double = abs(Double(c.greenComponent) * 255 - 18)
            let blue: Double = abs(Double(c.blueComponent) * 255 - 22)
            return red < 9 && green < 9 && blue < 9
        }
        if dark { found.append(String(Double(half) / 2)) }
    }
    print(found.joined(separator: " "))
    exit(0)
}

struct Line { let text: String; let find: (String) -> CGRect? }
/// The lines on a picture. Places are shares of its size, from the lower left corner.
func lines(_ path: String) -> [Line] {
    guard let data = FileManager.default.contents(atPath: path), let picture = NSBitmapImageRep(data: data)?.cgImage else { return [] }
    // Small letters are read better when they are larger.
    let (w, h) = (picture.width * 2, picture.height * 2)
    let paper = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    paper.interpolationQuality = .high
    paper.draw(picture, in: CGRect(x: 0, y: 0, width: w, height: h))
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    request.minimumTextHeight = 0.005
    try? VNImageRequestHandler(cgImage: paper.makeImage()!).perform([request])
    return (request.results ?? []).compactMap { $0.topCandidates(1).first }.map { best in
        Line(text: best.string) { text in
            guard let range = best.string.range(of: text, options: .caseInsensitive) else { return nil }
            return try? best.boundingBox(for: range)?.boundingBox
        }
    }
}
if given[1] == "read" {
    print(lines(owner).map(\.text).joined(separator: "\n"))
    exit(0)
}
if given[1] == "press" {
    let shot = NSTemporaryDirectory() + "press.png"
    let camera = Process()
    camera.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    camera.arguments = ["-x", shot]
    try! camera.run(); camera.waitUntilExit()
    let found = lines(shot)
    for text in owner.split(separator: "|").map(String.init) {
        // A line that is only this text is a button; the same words inside a sentence are not.
        let line = found.first { $0.text.caseInsensitiveCompare(text) == .orderedSame } ?? found.first { $0.find(text) != nil }
        guard let box = line?.find(text) else { continue }
        let screen = NSScreen.screens[0].frame
        let at = CGPoint(x: box.midX * screen.width, y: (1 - box.midY) * screen.height)
        for (type, pause) in [(CGEventType.mouseMoved, 300_000), (.leftMouseDown, 100_000), (.leftMouseUp, 300_000)] {
            CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
            usleep(useconds_t(pause))
        }
        print("pressed \(text) at \(at)")
        exit(0)
    }
    print("not on the screen: \(owner)")
    exit(1)
}

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
let sizes = windows.filter { $0[kCGWindowOwnerName as String] as? String == owner }
    .compactMap { CGRect(dictionaryRepresentation: $0[kCGWindowBounds as String] as! CFDictionary) }
guard let target = sizes.max(by: { $0.width * $0.height < $1.width * $1.height }) else { print("no window of \(owner)"); exit(2) }
print("target \(target), may post events: \(CGPreflightPostEventAccess())")

let (x, y) = (CGFloat(Double(given[3])!), CGFloat(Double(given[4])!))
func corner(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    CGPoint(x: x < 0 ? target.maxX + x : target.minX + x, y: y < 0 ? target.maxY + y : target.minY + y)
}
let to = corner(x, y)

func post(_ type: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}
if given[1] == "click" {
    let button = to
    post(.mouseMoved, button); usleep(300_000)
    post(.leftMouseDown, button); usleep(100_000)
    post(.leftMouseUp, button); usleep(300_000)
    print("clicked \(button)")
    exit(0)
}

if given[1] == "pull" {
    let end = corner(CGFloat(Double(given[5])!), CGFloat(Double(given[6])!))
    post(.mouseMoved, to); usleep(300_000)
    post(.leftMouseDown, to); usleep(200_000)
    for step in 1...30 {
        let t = CGFloat(step) / 30
        post(.leftMouseDragged, CGPoint(x: to.x + (end.x - to.x) * t, y: to.y + (end.y - to.y) * t)); usleep(20_000)
    }
    usleep(300_000)
    post(.leftMouseUp, end); usleep(300_000)
    print("pulled \(to) to \(end)")
    exit(0)
}

if given[1] == "key" {
    NSWorkspace.shared.runningApplications.first { $0.localizedName == owner }?.activate()
    usleep(500_000)
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(given[3])!, keyDown: down)
        event?.flags = given.count > 5 ? .maskCommand : []
        event?.post(tap: .cghidEventTap)
        usleep(80_000)
    }
    print("pressed key \(given[3]) \(given.dropFirst(5).joined())")
    exit(0)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let height = NSScreen.screens[0].frame.height
// Over the options, clear of the Dock and the menu bar.
let from = CGPoint(x: target.maxX - 100, y: target.minY + 250)
let window = NSWindow(contentRect: NSRect(x: from.x - 40, y: height - from.y - 40, width: 80, height: 80), styleMask: .borderless, backing: .buffered, defer: false)
window.level = .floating
window.contentView = Source()
window.orderFrontRegardless()

DispatchQueue.global().async {
    sleep(2)
    post(.mouseMoved, from); usleep(300_000)
    post(.leftMouseDown, from); usleep(300_000)
    for step in 1...40 {
        let t = CGFloat(step) / 40
        post(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t)); usleep(40_000)
    }
    usleep(500_000)
    post(.leftMouseUp, to)
    sleep(8)
    print("the drag never ended"); exit(3)
}
app.run()
