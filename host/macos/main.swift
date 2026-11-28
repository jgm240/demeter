// DiomedesOS Shell for macOS: shows the desktop in a normal window under the host's own window
// manager. This file owns the window, mouse, keyboard and macOS file icons; all desktop logic
// lives in the Rust core (de/crates/host). Nothing is copied from macOS.
import AppKit
import UniformTypeIdentifiers

// MARK: - Options

struct Options {
    var apps = ""
    var home = NSHomeDirectory()
    var width = 1280
    var height = 800
    var snapshot: String? = nil
    var pins: [String]? = nil   // apps added with --pin (none by default)
    var app_grid = false       // with --snapshot: show AppGrid
    var dark: Bool? = nil       // --dark / --light
    var accent: String? = nil   // --accent "#rrggbb"
    var open: [String] = []     // --open <app id> (built-in) to open at start
    var wallpaper: String? = nil // --wallpaper meadow|orbs|rings|dunes|blocks
}

func parseOptions() -> Options {
    var o = Options()
    var args = Array(CommandLine.arguments.dropFirst())
    while !args.isEmpty {
        let a = args.removeFirst()
        switch a {
        case "--apps": if let v = args.first { o.apps = v; args.removeFirst() }
        case "--home": if let v = args.first { o.home = v; args.removeFirst() }
        case "--snapshot": if let v = args.first { o.snapshot = v; args.removeFirst() }
        case "--size":
            if let v = args.first {
                args.removeFirst()
                let p = v.split(separator: "x").compactMap { Int($0) }
                if p.count == 2 { o.width = p[0]; o.height = p[1] }
            }
        case "--app_grid": o.app_grid = true
        case "--wallpaper": if let v = args.first { o.wallpaper = v; args.removeFirst() }
        case "--dark": o.dark = true
        case "--light": o.dark = false
        case "--accent": if let v = args.first { o.accent = v; args.removeFirst() }
        case "--open": if let v = args.first { o.open.append(v); args.removeFirst() }
        case "--pin": if let v = args.first { o.pins = (o.pins ?? []) + [v]; args.removeFirst() }
        default: FileHandle.standardError.write(Data("diomedes-host: ignoring unknown argument \(a)\n".utf8))
        }
    }
    if o.apps.isEmpty {
        if let env = ProcessInfo.processInfo.environment["DIOMEDES_APPS"] { o.apps = env }
        else {
            // build/host/diomedes-host -> <repo>/apps
            let exe = URL(fileURLWithPath: CommandLine.arguments[0]).resolvingSymlinksInPath()
            o.apps = exe.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("apps").path
        }
    }
    return o
}

// MARK: - Bridge to the Rust core

final class Desktop {
    let host: OpaquePointer
    private var buf: [UInt8]
    private(set) var width: Int
    private(set) var height: Int
    private let clockFormat: DateFormatter = {
        let f = DateFormatter(); f.dateFormat = "EEE h:mm a"; return f
    }()

    init?(width: Int, height: Int, apps: String, home: String, pins: [String]) {
        guard let h = diomedes_create(UInt32(width), UInt32(height), apps, home, pins.joined(separator: "\n")) else { return nil }
        host = h
        self.width = width
        self.height = height
        buf = [UInt8](repeating: 0, count: width * height * 4)
        loadExternalIcons()
    }

    deinit { diomedes_destroy(host) }

    var bundleCount: Int { Int(diomedes_bundle_count(host)) }

    func bundleInfo(_ i: Int) -> (path: String, external: Bool)? {
        var path = [CChar](repeating: 0, count: 4096)
        var ext: Int32 = 0
        guard diomedes_bundle_info(host, Int32(i), &path, path.count, &ext) == 0 else { return nil }
        return (String(cString: path), ext == 1)
    }

    /// Icons for apps you pin with --pin, read from the running system when needed (never stored).
    private func loadExternalIcons() {
        let size = 192   // diomedes scales this down for the dock (64) and AppGrid (96)
        for i in 0..<bundleCount {
            guard let info = bundleInfo(i), info.external else { continue }
            let icon = NSWorkspace.shared.icon(forFile: info.path)
            var px = [UInt8](repeating: 0, count: size * size * 4)
            px.withUnsafeMutableBytes { raw in
                guard let ctx = CGContext(data: raw.baseAddress, width: size, height: size, bitsPerComponent: 8,
                                          bytesPerRow: size * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return }
                NSGraphicsContext.saveGraphicsState()
                NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: false)
                icon.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
                NSGraphicsContext.restoreGraphicsState()
            }
            diomedes_set_icon(host, Int32(i), px, UInt32(size), UInt32(size))
        }
    }

    func resizeIfNeeded(_ w: Int, _ h: Int) {
        guard w > 0, h > 0, w != width || h != height else { return }
        width = w; height = h
        buf = [UInt8](repeating: 0, count: w * h * 4)
        diomedes_resize(host, UInt32(w), UInt32(h))
    }

    func render() -> CGImage? {
        let want = diomedes_clock24() == 1 ? "EEE HH:mm" : "EEE h:mm a"
        if clockFormat.dateFormat != want { clockFormat.dateFormat = want }
        diomedes_set_clock(host, clockFormat.string(from: Date()))
        let ok = buf.withUnsafeMutableBufferPointer { diomedes_render(host, $0.baseAddress, $0.count) }
        guard ok == 0, let provider = CGDataProvider(data: Data(buf) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
                       space: CGColorSpace(name: CGColorSpace.sRGB)!,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    func launchExternal(_ index: Int) {
        guard let info = bundleInfo(index), info.external else { return }
        NSWorkspace.shared.openApplication(at: URL(fileURLWithPath: info.path), configuration: NSWorkspace.OpenConfiguration()) { _, err in
            if let err = err { FileHandle.standardError.write(Data("diomedes-host: could not open \(info.path): \(err.localizedDescription)\n".utf8)) }
        }
    }
}

// MARK: - The view

final class DiomedesView: NSView {
    let desktop: Desktop
    private var image: CGImage?
    private var ticks = 0
    var dirty = true

    init(desktop: Desktop) {
        self.desktop = desktop
        super.init(frame: NSRect(x: 0, y: 0, width: desktop.width, height: desktop.height))
    }
    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseMoved, .activeInKeyWindow, .inVisibleRect], owner: self))
    }

    func refresh() {
        desktop.resizeIfNeeded(Int(bounds.width), Int(bounds.height))
        image = desktop.render()
        needsDisplay = true
        dirty = false
    }

    /// Save a screenshot taken with the screenshot shortcut to the Pictures folder.
    func saveScreenshotIfAny() {
        let n = diomedes_screenshot_len(desktop.host)
        guard n > 0 else { return }
        var data = [UInt8](repeating: 0, count: n)
        guard diomedes_screenshot_read(desktop.host, &data, n) == n else { return }
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd 'at' HH.mm.ss"
        let dir = FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first ?? URL(fileURLWithPath: NSHomeDirectory())
        let url = dir.appendingPathComponent("diomedes Screenshot \(f.string(from: Date())).png")
        do { try Data(data).write(to: url); print("saved \(url.path)") }
        catch { FileHandle.standardError.write(Data("diomedes-host: could not save screenshot: \(error.localizedDescription)\n".utf8)) }
    }

    private func pushPasteboard() {
        if let s = NSPasteboard.general.string(forType: .string) { diomedes_clipboard_set(s) }
    }
    private func pullPasteboard() {
        var buf = [CChar](repeating: 0, count: 1 << 20)
        if diomedes_clipboard_get(&buf, buf.count) > 0 {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(String(cString: buf), forType: .string)
        }
    }
    /// 0 copy, 1 cut, 2 paste, 3 select all, 4 save, 5 close, 6 next, 7 previous, 8 AppGrid, 9 screenshot
    private func shortcut(_ code: Int32) {
        if code == 2 { pushPasteboard() }
        diomedes_shortcut(desktop.host, code)
        if code == 0 || code == 1 { pullPasteboard() }
        dirty = true
        saveScreenshotIfAny()
    }

    private var scrollRemainder: CGFloat = 0
    override func scrollWheel(with e: NSEvent) {
        let delta = e.hasPreciseScrollingDeltas ? e.scrollingDeltaY / 12 : e.scrollingDeltaY * 3
        scrollRemainder += -delta   // AppKit: positive = content moves down; diomedes: positive = later content
        let lines = Int(scrollRemainder.rounded(.towardZero))
        guard lines != 0 else { return }
        scrollRemainder -= CGFloat(lines)
        let p = convert(e.locationInWindow, from: nil)
        diomedes_scroll(desktop.host, Int32(p.x), Int32(p.y), Int32(lines))
        dirty = true
    }

    func tick() {
        saveScreenshotIfAny()
        ticks += 1
        // redraw on input, every frame while a window animation runs, and once a second for the clock
        if dirty || ticks % 30 == 0 || diomedes_animating(desktop.host) != 0 { refresh() }
    }

    override func draw(_ rect: NSRect) {
        guard let image = image, let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.interpolationQuality = .none            // crisp pixels when the system scales for high-DPI screens
        ctx.translateBy(x: 0, y: bounds.height)     // this view is flipped; CGImage draws y-up
        ctx.scaleBy(x: 1, y: -1)
        ctx.draw(image, in: bounds)
    }

    // MARK: input
    private func pointer(_ kind: Int32, _ e: NSEvent) {
        let p = convert(e.locationInWindow, from: nil)
        let r = diomedes_pointer(desktop.host, kind, Int32(p.x), Int32(p.y))
        if r >= 0 { desktop.launchExternal(Int(r)) }
        dirty = true
    }
    override func mouseDown(with e: NSEvent) { pointer(1, e) }
    override func mouseUp(with e: NSEvent) { pointer(2, e) }
    override func mouseMoved(with e: NSEvent) { pointer(0, e) }
    override func mouseDragged(with e: NSEvent) { pointer(0, e) }

    /// Report a modifier+key press the shell may have bound (Search, workspaces, snapping).
    private func combo(_ flags: NSEvent.ModifierFlags, _ e: NSEvent) {
        var mods: UInt8 = 0
        if flags.contains(.command) || flags.contains(.control) { mods |= 1 }
        if flags.contains(.option) { mods |= 2 }
        if flags.contains(.shift) { mods |= 4 }
        var cp: UInt32 = 0
        switch e.keyCode {
        case 123: cp = 0x2190
        case 126: cp = 0x2191
        case 124: cp = 0x2192
        case 125: cp = 0x2193
        case 49: cp = 32
        default: cp = (e.charactersIgnoringModifiers ?? "").lowercased().unicodeScalars.first?.value ?? 0
        }
        if cp != 0 { _ = diomedes_combo(desktop.host, mods, cp); dirty = true }
    }

    override func keyDown(with e: NSEvent) {
        let flags = e.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if flags.contains(.command) {
            switch (e.charactersIgnoringModifiers ?? "").lowercased() {
            case "c": shortcut(0)
            case "x": shortcut(1)
            case "v": shortcut(2)
            case "a": shortcut(3)
            case "s": shortcut(flags.contains(.shift) ? 9 : 4)
            case "w": shortcut(5)
            case "l": shortcut(8)
            default: combo(flags, e)
            }
            return
        }
        if flags.contains(.option) || flags.contains(.control) { combo(flags, e); return }
        if flags.contains(.control) && e.keyCode == 48 { shortcut(flags.contains(.shift) ? 7 : 6); return }  // Ctrl+Tab
        switch e.keyCode {
        case 51: diomedes_key(desktop.host, 0)           // delete
        case 36, 76: diomedes_key(desktop.host, 1)       // return, keypad enter
        case 123: diomedes_key(desktop.host, 2)
        case 124: diomedes_key(desktop.host, 3)
        case 126: diomedes_key(desktop.host, 4)
        case 125: diomedes_key(desktop.host, 5)
        case 53: diomedes_key(desktop.host, 6)           // escape
        case 48: diomedes_key(desktop.host, 7)           // tab
        default:
            for u in (e.characters ?? "").unicodeScalars where u.value >= 32 && u.value != 127 && !(0xF700...0xF8FF).contains(u.value) {
                diomedes_char(desktop.host, u.value)
            }
        }
        dirty = true
    }
}

// MARK: - App

final class AppDelegate: NSObject, NSApplicationDelegate {
    let view: DiomedesView
    var window: NSWindow!
    var timer: Timer?

    init(view: DiomedesView) { self.view = view }

    func applicationDidFinishLaunching(_ n: Notification) {
        window = NSWindow(contentRect: view.frame, styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
        window.title = "DiomedesOS Shell"
        window.contentView = view
        window.acceptsMouseMovedEvents = true
        window.collectionBehavior = [.fullScreenPrimary]
        window.center()
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(view)
        NSApp.activate(ignoringOtherApps: true)
        view.refresh()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in self?.view.tick() }
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ s: NSApplication) -> Bool { true }
}

func buildMenu() {
    let main = NSMenu()
    let appItem = NSMenuItem(); main.addItem(appItem)
    let appMenu = NSMenu(); appItem.submenu = appMenu
    appMenu.addItem(withTitle: "Quit DiomedesOS Shell", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
    let viewItem = NSMenuItem(); main.addItem(viewItem)
    let viewMenu = NSMenu(title: "View"); viewItem.submenu = viewMenu
    let fs = viewMenu.addItem(withTitle: "Enter Full Screen", action: #selector(NSWindow.toggleFullScreen(_:)), keyEquivalent: "f")
    fs.keyEquivalentModifierMask = [.command, .control]
    NSApp.mainMenu = main
}

func writePNG(_ image: CGImage, to path: String) -> Bool {
    guard let dest = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil) else { return false }
    CGImageDestinationAddImage(dest, image, nil)
    return CGImageDestinationFinalize(dest)
}

// MARK: - main

let opts = parseOptions()
let app = NSApplication.shared
app.setActivationPolicy(.regular)

if let d = opts.dark { diomedes_set_dark(d ? 1 : 0) }
if let w = opts.wallpaper { diomedes_set_wallpaper(w) }
if let a = opts.accent, diomedes_set_accent(a) != 0 { FileHandle.standardError.write(Data("diomedes-host: ignoring --accent \(a) (not a hex colour)\n".utf8)) }
let pins = (opts.pins ?? []).map { URL(fileURLWithPath: $0).resolvingSymlinksInPath().path }
guard let desktop = Desktop(width: opts.width, height: opts.height, apps: opts.apps, home: opts.home, pins: pins) else {
    FileHandle.standardError.write(Data("diomedes-host: could not start (apps folder: \(opts.apps))\n".utf8))
    exit(1)
}
let view = DiomedesView(desktop: desktop)
for (i, id) in opts.open.enumerated() { diomedes_open(desktop.host, id, Int32(60 + i * 40), Int32(70 + i * 36)) }

if let path = opts.snapshot {
    // Headless check of the real view path: script some input, draw the NSView, save a PNG.
    func type(_ text: String) {
        for ch in text.unicodeScalars {
            if ch == "\n" { diomedes_key(desktop.host, 1) } else { diomedes_char(desktop.host, ch.value) }
        }
    }
    let scene: [(String, Int, Int, String)] = [
        ("grove", 20, 48, ""), ("sprout", 560, 48, "DiomedesOS Shell on macOS\nNow with a polished look"), ("calc", 1090, 48, "6*7="),
        ("settings", 20, 480, ""), ("tasks", 700, 480, "Ship DiomedesOS\nTest the new theme\nPick an accent\n"), ("about", 1080, 480, ""),
    ]
    for (id, x, y, text) in scene where opts.width > x + 200 {
        diomedes_open(desktop.host, id, Int32(x), Int32(y))
        type(text)
    }
    if opts.app_grid { diomedes_shortcut(desktop.host, 8) }
    let window = NSWindow(contentRect: view.frame, styleMask: [.titled], backing: .buffered, defer: false)
    window.contentView = view
    view.refresh()
    guard let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { exit(1) }
    view.cacheDisplay(in: view.bounds, to: rep)
    guard let png = rep.representation(using: .png, properties: [:]), (try? png.write(to: URL(fileURLWithPath: path))) != nil else {
        FileHandle.standardError.write(Data("diomedes-host: could not write \(path)\n".utf8)); exit(1)
    }
    print("wrote \(path) (\(rep.pixelsWide)x\(rep.pixelsHigh)), \(desktop.bundleCount) dock items")
    exit(0)
}

buildMenu()
let delegate = AppDelegate(view: view)
app.delegate = delegate
app.run()
