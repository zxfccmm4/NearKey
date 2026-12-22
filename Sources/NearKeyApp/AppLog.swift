import Foundation

/// Append-only local log. Never write passwords or other secrets here.
enum AppLog {
    static let directory: URL = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Logs/NearKey", isDirectory: true)
    static let fileURL: URL = directory.appendingPathComponent("nearkey.log")
    private static let queue = DispatchQueue(label: "com.steve.nearkey.log")

    static func write(_ category: String, _ message: String) {
        let stamp = ISO8601DateFormatter().string(from: Date())
        let line = "\(stamp) [\(category)] \(message)\n"
        queue.async {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            if let data = line.data(using: .utf8) {
                if let handle = try? FileHandle(forWritingTo: fileURL) {
                    defer { try? handle.close() }
                    _ = try? handle.seekToEnd()
                    try? handle.write(contentsOf: data)
                } else {
                    try? data.write(to: fileURL, options: .atomic)
                }
            }
        }
    }
}
