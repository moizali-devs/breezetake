// A person's hand for tests/mac/test.sh. `drag` carries a file onto another app's window with a real drag, which a
// small window of its own starts; `click` presses the mouse there; `key` brings the app forward and presses the key
// with the code x. x and y are points from the window's top left
// corner, or from its bottom right one when negative.
// `pull` presses at one place and lets go at another. `look` says which colour a screenshot has at a
// place on the screen.
// swift mouse.swift drag <app name> <x> <y> <file> | click <app name> <x> <y> | key <app name> <code> 0 [cmd]
//   | pull <app name> <x> <y> <to x> <to y> | look <screenshot> <x> <y>
// `frame` saves the picture a video shows at a full or half second. The next three look at a video every half second and print seconds:
// `cards` plays it through and prints where all four corners have the dark ground of a B-roll card, `differs` plays two
// videos through and prints where their pictures are not the same, and `jumps` goes to each second by itself, as somebody
// does who drags along the video, and prints where the Mac has no picture or not the one that plays there.
//   | frame <video> <second> <picture> | cards <video> | differs <video> <video> | jumps <video>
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
/// A picture in 16 by 28 averages of red, green and blue, and whether its corners are the ground of a card.
struct Look {
    let dots: [UInt8]
    let ground: Bool
    init(_ picture: CGImage) {
        func small(_ part: CGImage, _ w: Int, _ h: Int) -> [UInt8] {
            var bytes = [UInt8](repeating: 0, count: w * h * 4)
            bytes.withUnsafeMutableBytes { room in
                let paper = CGContext(data: room.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
                paper.interpolationQuality = .medium
                paper.draw(part, in: CGRect(x: 0, y: 0, width: w, height: h))
            }
            return bytes
        }
        dots = small(picture, 16, 28)
        // The ground is #111216. A few levels are lost in the making.
        let (w, h) = (picture.width, picture.height)
        ground = [(8, 8), (w - 12, 8), (8, h - 12), (w - 12, h - 12)].allSatisfy { (x: Int, y: Int) -> Bool in
            guard let part = picture.cropping(to: CGRect(x: x, y: y, width: 4, height: 4)) else { return false }
            let c = small(part, 1, 1)
            return abs(Int(c[0]) - 17) < 9 && abs(Int(c[1]) - 18) < 9 && abs(Int(c[2]) - 22) < 9
        }
    }
    /// How far the most different of the dots are apart.
    func apart(_ other: Look) -> Int { zip(dots, other.dots).map { abs(Int($0) - Int($1)) }.max() ?? 0 }
}
/// What a video shows at every half second when it plays from the start.
func played(_ path: String, _ each: (Double, CGImage) -> Void = { _, _ in }) -> [Double: Look] {
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard let track = asset.tracks(withMediaType: .video).first, let reader = try? AVAssetReader(asset: asset) else { print("no video in \(path)"); exit(2) }
    let pictures = AVAssetReaderTrackOutput(track: track, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
    reader.add(pictures); reader.startReading()
    var (seen, next) = ([Double: Look](), 0.0)
    let draw = CIContext()
    while let sample = pictures.copyNextSampleBuffer() {
        guard CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample)) >= next - 0.001, let buffer = CMSampleBufferGetImageBuffer(sample) else { continue }
        let picture = CIImage(cvPixelBuffer: buffer)
        if let made = draw.createCGImage(picture, from: picture.extent) { seen[next] = Look(made); each(next, made) }
        next += 0.5
    }
    guard reader.status == .completed, !seen.isEmpty else { print("\(path) does not play to its end: \(String(describing: reader.error))"); exit(2) }
    return seen
}
if given[1] == "frame" {
    var data: Data?
    _ = played(owner) { if $0 == Double(given[3])! { data = NSBitmapImageRep(cgImage: $1).representation(using: .png, properties: [:]) } }
    guard let data else { print("no picture"); exit(2) }
    try! data.write(to: URL(fileURLWithPath: given[4]))
    exit(0)
}
if ["cards", "differs", "jumps"].contains(given[1]) {
    let plays = played(owner)
    var found: [String] = []
    if given[1] == "cards" { found = plays.keys.sorted().filter { plays[$0]!.ground }.map { String($0) } }
    if given[1] == "differs" {
        let other = played(given[3])
        for second in plays.keys.sorted() {
            if let there = other[second], there.apart(plays[second]!) <= 40 { continue }
            found.append(String(second))
        }
    }
    if given[1] == "jumps" {
        let video = AVURLAsset(url: URL(fileURLWithPath: owner))
        for second in plays.keys.sorted() {
            guard let picture = still(video, second) else { found.append("\(second) nothing"); continue }
            let apart = Look(picture).apart(plays[second]!)
            if apart > 40 { found.append("\(second) another picture (\(apart))") }
        }
    }
    print(found.joined(separator: given[1] == "jumps" ? ", " : " "))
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
