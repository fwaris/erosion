import AVFoundation
import CoreLocation
import MapKit
import UIKit

final class DeviceSessions: NSObject, CLLocationManagerDelegate, AVAudioPlayerDelegate,
  AVAudioRecorderDelegate
{
  var send: ((Int, Int, Object) -> Void)?
  private let manager = CLLocationManager()
  private var location: (owner: Int, id: Int, watch: Bool)?
  private var audio: (owner: Int, id: Int)?
  private var timeout: Timer?
  private var tick: Timer?
  private var recorder: AVAudioRecorder?
  private var player: AVAudioPlayer?
  private let folder = FileManager.default.urls(
    for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("attachments")
  var usesMic: Bool { audio != nil && player == nil }
  override init() {
    super.init()
    manager.delegate = self
    NotificationCenter.default.addObserver(
      self, selector: #selector(interrupted(_:)), name: AVAudioSession.interruptionNotification,
      object: nil)
  }
  static func feature(_ op: String) -> String {
    switch op {
    case "locate", "directions": return "location"
    case "record", "stop_recording", "discard_recording", "play_audio", "pause_audio",
      "resume_audio", "seek_audio":
      return "audio"
    default: return op
    }
  }
  func start(_ req: Object, id: Int, owner: Int, speech: Bool) {
    let op = req["op"] as? String ?? ""
    let session = AVAudioSession.sharedInstance()
    func status(_ value: String) { send?(owner, id, ["status": value]) }
    do {
      switch op {
      case "permission":
        let f = req["feature"] as? String
        let granted =
          f == "location"
          ? [.authorizedWhenInUse, .authorizedAlways].contains(manager.authorizationStatus)
          : f == "camera"
            ? AVCaptureDevice.authorizationStatus(for: .video) == .authorized
            : session.recordPermission == .granted
        send?(owner, id, ["status": "permission", "granted": granted])
        return
      case "open_settings":
        UIApplication.shared.open(URL(string: UIApplication.openSettingsURLString)!, options: [:]) {
          status($0 ? "completed" : "unavailable")
        }
        return
      case "directions":
        guard let point = req["point"] as? [String: Double], let lat = point["latitude"],
          let lon = point["longitude"]
        else {
          status("failed")
          return
        }
        let item = MKMapItem(
          placemark: MKPlacemark(coordinate: CLLocationCoordinate2D(latitude: lat, longitude: lon)))
        status(
          item.openInMaps(launchOptions: [
            MKLaunchOptionsDirectionsModeKey: MKLaunchOptionsDirectionsModeDriving
          ]) ? "completed" : "unavailable")
        return
      case "locate":
        guard location == nil else {
          status("busy")
          return
        }
        location = (owner, id, req["watch"] as? Bool ?? false)
        manager.desiredAccuracy = location?.watch == true ? kCLLocationAccuracyBest : kCLLocationAccuracyHundredMeters
        if manager.authorizationStatus == .notDetermined {
          manager.requestWhenInUseAuthorization()
        } else {
          locationManagerDidChangeAuthorization(manager)
        }
        return
      case "record":
        guard audio == nil && !speech else {
          status("busy")
          return
        }
        audio = (owner, id)
        session.requestRecordPermission { granted in
          DispatchQueue.main.async {
            guard self.audio?.id == id, self.audio?.owner == owner else { return }
            guard granted else {
              self.endAudio(false, "denied")
              return
            }
            do {
              try session.setCategory(.record)
              try session.setActive(true)
              let url = self.folder.appendingPathComponent(UUID().uuidString + ".part.m4a")
              let settings: [String: Any] = [
                AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 44100,
                AVNumberOfChannelsKey: 1, AVEncoderBitRateKey: 64000,
              ]
              let r = try AVAudioRecorder(url: url, settings: settings)
              self.recorder = r
              r.delegate = self
              guard r.record() else {
                self.endAudio(false, "failed")
                return
              }
              status("recording")
            } catch { self.endAudio(false, "failed") }
          }
        }
        return
      case "stop_recording", "discard_recording":
        guard recorder != nil else {
          status("unavailable")
          return
        }
        endAudio(op == "stop_recording", "canceled")
      case "play_audio":
        guard audio == nil && !speech else {
          status("busy")
          return
        }
        guard let asset = req["asset"] as? Object, let key = asset["id"] as? String,
          let url = DeviceFiles.resolve(key)
        else {
          status("failed")
          return
        }
        audio = (owner, id)
        try session.setCategory(.playback)
        try session.setActive(true)
        player = try AVAudioPlayer(contentsOf: url)
        player?.delegate = self
        guard player?.play() == true else {
          endAudio(false, "failed")
          return
        }
        reportPlayback()
        tick = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in
          if self?.player?.isPlaying == true { self?.reportPlayback() }
        }
        return
      case "pause_audio", "resume_audio", "seek_audio":
        guard let player else {
          status("unavailable")
          return
        }
        if op == "pause_audio" {
          player.pause()
        } else if op == "resume_audio" {
          _ = player.play()
        } else {
          player.currentTime = min(player.duration, Double(req["millis"] as? Int ?? 0) / 1000)
        }
        reportPlayback()
      default:
        status("unavailable")
        return
      }
      status("completed")
    } catch { if audio?.id == id { endAudio(false, "failed") } else { status("failed") } }
  }
  private func reportPlayback() {
    guard let audio, let player else { return }
    send?(
      audio.owner, audio.id,
      [
        "status": "playback", "playing": player.isPlaying,
        "duration_ms": Int(1000 * player.duration), "position_ms": Int(1000 * player.currentTime),
      ])
  }
  @objc private func interrupted(_ note: Notification) {
    if note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
      == AVAudioSession.InterruptionType.began.rawValue
    {
      DispatchQueue.main.async { self.endAudio(true, "canceled") }
    }
  }
  func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
    if self.player === player { endAudio(false, flag ? "completed" : "failed") }
  }
  func audioRecorderEncodeErrorDidOccur(_ recorder: AVAudioRecorder, error: Error?) {
    if self.recorder === recorder { endAudio(false, "failed") }
  }
  private func endAudio(_ save: Bool, _ status: String) {
    guard let source = audio else { return }
    audio = nil
    tick?.invalidate()
    tick = nil
    var result: Object = ["status": status]
    if let r = recorder {
      recorder = nil
      r.delegate = nil
      r.stop()
      defer { try? FileManager.default.removeItem(at: r.url) }
      if save {
        let id = UUID().uuidString + ".m4a"
        do {
          try FileManager.default.moveItem(at: r.url, to: folder.appendingPathComponent(id))
          result = [
            "status": "asset", "asset": ["id": id, "name": "Memo.m4a", "mime": "audio/mp4"],
          ]
        } catch { result = ["status": "failed"] }
      }
    }
    player?.stop()
    player = nil
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    send?(source.owner, source.id, result)
  }
  func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
    guard location != nil else { return }
    switch manager.authorizationStatus {
    case .authorizedAlways, .authorizedWhenInUse:
      timeout?.invalidate()
      timeout = Timer.scheduledTimer(withTimeInterval: 20, repeats: false) { [weak self] _ in
        self?.endLocation("unavailable")
      }
      manager.startUpdatingLocation()
    case .restricted, .denied: endLocation("denied")
    default: break
    }
  }
  func locationManager(_ manager: CLLocationManager, didUpdateLocations fixes: [CLLocation]) {
    guard let state = location, let fix = fixes.last, fix.horizontalAccuracy >= 0 else { return }
    timeout?.invalidate()
    if !state.watch {
      manager.stopUpdatingLocation()
      location = nil
    }
    send?(
      state.owner, state.id,
      [
        "status": "location",
        "fix": [
          "point": ["latitude": fix.coordinate.latitude, "longitude": fix.coordinate.longitude],
          "timestamp_ms": Int(fix.timestamp.timeIntervalSince1970 * 1000),
          "accuracy_m": fix.horizontalAccuracy,
          "reduced": manager.accuracyAuthorization == .reducedAccuracy,
        ],
      ])
  }
  func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {
    if (error as NSError).code != CLError.locationUnknown.rawValue { endLocation("unavailable") }
  }
  private func endLocation(_ status: String) {
    guard let source = location else { return }
    location = nil
    manager.stopUpdatingLocation()
    timeout?.invalidate()
    send?(source.owner, source.id, ["status": status])
  }
  func cancel(_ id: Int) {
    if audio?.id == id { endAudio(false, "canceled") }
    if location?.id == id { endLocation("canceled") }
  }
  func background() {
    endAudio(true, "canceled")
    endLocation("canceled")
  }
}
