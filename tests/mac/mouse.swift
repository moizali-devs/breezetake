// A person's hand for tests/mac/test.sh. `drag` carries a file onto another app's window with a real drag, which a
// small window of its own starts; `click` presses the mouse there; `key` brings the app forward and presses the key
// with the code x. x and y are points from the window's top left
// corner, or from its bottom right one when negative.
// swift mouse.swift drag <app name> <x> <y> <file> | click <app name> <x> <y> | key <app name> <code> 0 [cmd]
import AppKit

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

let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
let sizes = windows.filter { $0[kCGWindowOwnerName as String] as? String == owner }
    .compactMap { CGRect(dictionaryRepresentation: $0[kCGWindowBounds as String] as! CFDictionary) }
guard let target = sizes.max(by: { $0.width * $0.height < $1.width * $1.height }) else { print("no window of \(owner)"); exit(2) }
print("target \(target), may post events: \(CGPreflightPostEventAccess())")

let (x, y) = (CGFloat(Double(given[3])!), CGFloat(Double(given[4])!))
let to = CGPoint(x: x < 0 ? target.maxX + x : target.minX + x, y: y < 0 ? target.maxY + y : target.minY + y)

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
