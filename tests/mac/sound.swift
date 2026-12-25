// Ears for tests/mac/test.sh.
//   sound under <video with a song> <the same video without>
//     The two differ only by the song, so taking one from the other leaves the song. Prints by how many dB it is under
//     the voice, in how many of the full seconds it is heard, how many there are, by how many dB the last quarter of a
//     second is quieter than the rest, and by how many milliseconds the lengths differ.
//   sound plays <song>
//     Plays a song like the app's page does, in the same web view, from an address of the app's own kind.
import AVFoundation
import WebKit

let given = CommandLine.arguments

func samples(_ path: String) -> [Float] {
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard let track = asset.tracks(withMediaType: .audio).first, let reader = try? AVAssetReader(asset: asset) else { print("no sound in \(path)"); exit(2) }
    let output = AVAssetReaderTrackOutput(track: track, outputSettings: [
        AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true,
        AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false, AVSampleRateKey: 48000, AVNumberOfChannelsKey: 1,
    ])
    reader.add(output)
    reader.startReading()
    var all: [Float] = []
    while let buffer = output.copyNextSampleBuffer() {
        guard let block = CMSampleBufferGetDataBuffer(buffer) else { continue }
        var part = [Float](repeating: 0, count: CMBlockBufferGetDataLength(block) / 4)
        CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: part.count * 4, destination: &part)
        all += part
    }
    return all
}
func level(_ some: ArraySlice<Float>) -> Double {
    let power = some.reduce(0.0) { $0 + Double($1) * Double($1) } / Double(max(1, some.count))
    return 10 * log10(power + 1e-12)
}

if given[1] == "under" {
    let (with, without) = (samples(given[2]), samples(given[3]))
    let long = min(with.count, without.count), second = 48000
    guard long > 5 * second else { print("too short: \(with.count) \(without.count)"); exit(2) }
    let song = (0..<long).map { with[$0] - without[$0] }
    // It fades out over the last 2.5 seconds.
    let whole = song[..<(long - second * 5 / 2)], usual = level(whole)
    let seconds = whole.count / second
    let heard = (0..<seconds).filter { level(song[($0 * second)..<(($0 + 1) * second)]) > usual - 10 }.count
    let end = usual - level(song[(long - second / 4)...])
    print(String(format: "%.1f %d %d %.1f %d", level(without[..<long]) - usual, heard, seconds, end, abs(with.count - without.count) / 48))
    exit(0)
}

final class Files: NSObject, WKURLSchemeHandler {
    let data = FileManager.default.contents(atPath: given[2])!
    func webView(_ view: WKWebView, start task: WKURLSchemeTask) {
        let url = task.request.url!
        if url.path == "/" {
            task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": "text/html"])!)
            task.didFinish()
            return
        }
        var (from, to, status) = (0, data.count - 1, 200)
        var headers = ["Content-Type": "audio/m4a", "Accept-Ranges": "bytes"]
        if let range = task.request.value(forHTTPHeaderField: "Range")?.dropFirst("bytes=".count).split(separator: "-") {
            from = Int(range[0])!
            to = min(to, range.count > 1 ? Int(range[1])! : to)
            status = 206
            headers["Content-Range"] = "bytes \(from)-\(to)/\(data.count)"
        }
        headers["Content-Length"] = String(to - from + 1)
        task.didReceive(HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!)
        task.didReceive(data.subdata(in: from..<(to + 1)))
        task.didFinish()
    }
    func webView(_ view: WKWebView, stop task: WKURLSchemeTask) {}
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let options = WKWebViewConfiguration()
options.mediaTypesRequiringUserActionForPlayback = []  // as Tauri has it
options.setURLSchemeHandler(Files(), forURLScheme: "asset")
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 100), styleMask: .titled, backing: .buffered, defer: false)
let view = WKWebView(frame: window.contentView!.bounds, configuration: options)
window.contentView!.addSubview(view)
window.orderFrontRegardless()
view.load(URLRequest(url: URL(string: "asset://localhost/")!))
Task { @MainActor in
    try? await Task.sleep(for: .seconds(2))
    // The app sets the place before the song is loaded, and the volume while it plays.
    let play = """
        const song = new Audio(); song.src = 'asset://localhost/song.m4a'; song.currentTime = 2; song.volume = 0.2;
        try { await song.play(); } catch (error) { return `refused: ${error}`; }
        const begun = song.currentTime; await new Promise((done) => setTimeout(done, 3000));
        const long = song.currentTime - begun;
        return `${begun >= 2 && long > 2 && long < 4 && song.volume === 0.2 && !song.error ? 'plays' : 'does not play'}: from ${begun} for ${long} s, volume ${song.volume}, ${song.duration} s long, ${song.error?.message ?? 'no error'}`;
        """
    let said = (try? await view.callAsyncJavaScript(play, contentWorld: .page)) as? String ?? "no answer"
    print(said)
    exit(said.hasPrefix("plays") ? 0 : 1)
}
DispatchQueue.main.asyncAfter(deadline: .now() + 30) { print("no answer in 30 s"); exit(1) }
app.run()
