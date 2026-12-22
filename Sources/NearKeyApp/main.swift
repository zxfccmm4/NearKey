import AppKit

if CommandLine.arguments.contains("--version") {
    print("NearKey 0.1.0")
    exit(0)
}

let application = NSApplication.shared
let appDelegate = AppDelegate()
application.delegate = appDelegate
application.setActivationPolicy(.accessory)
application.run()
