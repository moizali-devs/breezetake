// Drags a file onto another app's window the way a person does: a small window of its own starts a real drag, and
// mouse events carry it over. Used by scripts/test-mac.sh: `swift drag-file.swift <file> <app name>`.
import AppKit

let file = URL(fileURLWithPath: CommandLine.arguments[1])
let owner = CommandLine.arguments[2]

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

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let window = NSWindow(contentRect: NSRect(x: 10, y: 10, width: 80, height: 80), styleMask: .borderless, backing: .buffered, defer: false)
window.level = .floating
window.contentView = Source()
window.orderFrontRegardless()

let height = NSScreen.screens[0].frame.height
let from = CGPoint(x: 50, y: height - 50)
let to = CGPoint(x: target.minX + target.width * 0.35, y: target.minY + target.height * 0.45)
func post(_ type: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}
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
