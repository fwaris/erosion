import AVFoundation
import ImageIO
import PhotosUI
import UIKit
import UniformTypeIdentifiers

final class DeviceFiles: NSObject, UIDocumentPickerDelegate, UIImagePickerControllerDelegate,
  UINavigationControllerDelegate, PHPickerViewControllerDelegate,
  UIAdaptivePresentationControllerDelegate
{
  private final class Task {
    let id: Int
    let owner: Int
    let op: String
    weak var controller: UIViewController?
    init(_ id: Int, _ owner: Int, _ op: String) {
      self.id = id
      self.owner = owner
      self.op = op
    }
  }
  private var active: Task?
  var send: ((Int, Int, Object) -> Void)?
  private static let directory = FileManager.default.urls(
    for: .applicationSupportDirectory, in: .userDomainMask)[0]
    .appendingPathComponent("attachments", isDirectory: true)
  private static let io = DispatchQueue(label: "mrust.attachments", qos: .userInitiated)

  override init() {
    super.init()
    let fm = FileManager.default
    try? fm.createDirectory(at: Self.directory, withIntermediateDirectories: true)
    for file in (try? fm.contentsOfDirectory(at: Self.directory, includingPropertiesForKeys: nil))
      ?? [] where file.pathExtension == "part" || file.lastPathComponent.hasSuffix(".part.m4a")
    {
      try? fm.removeItem(at: file)
    }
  }
  static func resolve(_ id: String) -> URL? {
    let url = directory.appendingPathComponent(id)
    guard id == url.lastPathComponent,
      UUID(uuidString: url.deletingPathExtension().lastPathComponent) != nil,
      FileManager.default.fileExists(atPath: url.path)
    else { return nil }
    return url
  }
  private func finish(_ task: Task, _ outcome: Object) {
    guard active === task else { return }
    active = nil
    send?(task.owner, task.id, outcome)
  }
  func cancel(_ id: Int) {
    guard let task = active, task.id == id else { return }
    task.controller?.dismiss(animated: false)
    finish(task, ["status": "canceled"])
  }
  func close() { if let task = active { cancel(task.id) } }
  func start(_ req: Object, id: Int, owner: Int, host: UIViewController) {
    guard active == nil, host.presentedViewController == nil else {
      send?(owner, id, ["status": "busy"])
      return
    }
    let task = Task(id, owner, req["op"] as? String ?? "")
    active = task
    let capabilities =
      (Bundle.main.object(forInfoDictionaryKey: "MRustCapabilities") as? String ?? "").components(
        separatedBy: " ")
    let feature =
      [
        "capture_photo": "camera", "pick_photo": "photos", "import_document": "files",
        "export": "files",
      ][task.op] ?? task.op
    guard capabilities.contains(feature) else {
      finish(task, ["status": "unavailable"])
      return
    }
    let controller: UIViewController
    switch task.op {
    case "capture_photo":
      guard UIImagePickerController.isSourceTypeAvailable(.camera) else {
        finish(task, ["status": "unavailable"])
        return
      }
      guard AVCaptureDevice.authorizationStatus(for: .video) != .denied,
        AVCaptureDevice.authorizationStatus(for: .video) != .restricted
      else {
        finish(task, ["status": "denied"])
        return
      }
      if AVCaptureDevice.authorizationStatus(for: .video) == .notDetermined {
        AVCaptureDevice.requestAccess(for: .video) { [weak self, weak host] granted in
          DispatchQueue.main.async {
            guard let self, self.active === task else { return }
            guard granted else { self.finish(task, ["status":"denied"]); return }
            guard let host, host.viewIfLoaded?.window != nil else { self.finish(task, ["status":"canceled"]); return }
            let camera = UIImagePickerController()
            camera.sourceType = .camera
            camera.delegate = self
            self.present(camera, for: task, on: host)
          }
        }
        return
      }
      let camera = UIImagePickerController()
      camera.sourceType = .camera
      camera.delegate = self
      controller = camera
    case "pick_photo":
      var config = PHPickerConfiguration()
      config.filter = .images
      config.selectionLimit = 1
      let picker = PHPickerViewController(configuration: config)
      picker.delegate = self
      controller = picker
    case "import_document", "export":
      let picker: UIDocumentPickerViewController
      if task.op == "export" {
        guard let asset = req["asset"] as? Object,
          let url = Self.resolve(asset["id"] as? String ?? "")
        else {
          finish(task, ["status": "failed"])
          return
        }
        picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
      } else {
        picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
      }
      picker.delegate = self
      controller = picker
    case "share":
      var items: [Any] = []
      if let text = req["text"] as? String, !text.isEmpty { items.append(text) }
      for asset in req["assets"] as? [Object] ?? [] {
        guard let url = Self.resolve(asset["id"] as? String ?? "") else {
          finish(task, ["status": "failed"])
          return
        }
        items.append(url)
      }
      guard !items.isEmpty else {
        finish(task, ["status": "failed"])
        return
      }
      let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
      sheet.popoverPresentationController?.sourceView = host.view
      sheet.popoverPresentationController?.sourceRect = CGRect(
        x: host.view.bounds.midX, y: host.view.bounds.midY, width: 1, height: 1)
      sheet.completionWithItemsHandler = { _, done, _, error in
        self.finish(task, ["status": error != nil ? "failed" : done ? "completed" : "canceled"])
      }
      controller = sheet
    default:
      finish(task, ["status": "unavailable"])
      return
    }
    present(controller, for: task, on: host)
  }
  private func present(_ controller:UIViewController, for task:Task, on host:UIViewController) {
    task.controller = controller
    controller.presentationController?.delegate = self
    host.present(controller, animated: true)
  }
  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    guard let task = active, task.controller === presentationController.presentedViewController
    else { return }
    finish(task, ["status": "canceled"])
  }
  private func store(_ task: Task, name: String, type: UTType, write: (URL) throws -> Void) {
    let id = UUID().uuidString + (type.preferredFilenameExtension.map { "." + $0 } ?? "")
    let dest = Self.directory.appendingPathComponent(id)
    let part = dest.appendingPathExtension("part")
    do {
      defer { try? FileManager.default.removeItem(at: part) }
      try write(part)
      try FileManager.default.moveItem(at: part, to: dest)
      let asset: Object = [
        "id": id, "name": name, "mime": type.preferredMIMEType ?? "application/octet-stream",
      ]
      DispatchQueue.main.async {
        if self.active === task {
          self.finish(task, ["status": "asset", "asset": asset])
        } else {
          try? FileManager.default.removeItem(at: dest)
        }
      }
    } catch { DispatchQueue.main.async { self.finish(task, ["status": "failed"]) } }
  }
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    if let task = active, task.controller === controller { finish(task, ["status": "canceled"]) }
  }
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL])
  {
    guard let task = active, task.controller === controller, let url = urls.first else { return }
    if task.op == "export" {
      finish(task, ["status": "completed"])
      return
    }
    Self.io.async {
      self.store(
        task, name: url.lastPathComponent,
        type: UTType(filenameExtension: url.pathExtension) ?? .data
      ) {
        try FileManager.default.copyItem(at: url, to: $0)
      }
    }
  }
  func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
    picker.dismiss(animated: true)
    if let task = active, task.controller === picker { finish(task, ["status": "canceled"]) }
  }
  func imagePickerController(
    _ picker: UIImagePickerController,
    didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
  ) {
    picker.dismiss(animated: true)
    guard let task = active, task.controller === picker else { return }
    guard let image = info[.originalImage] as? UIImage else {
      finish(task, ["status": "failed"])
      return
    }
    Self.io.async {
      self.store(task, name: "Photo.jpg", type: .jpeg) { url in
        guard let bytes = image.jpegData(compressionQuality: 0.92) else {
          throw CocoaError(.fileWriteUnknown)
        }
        try bytes.write(to: url)
      }
    }
  }
  func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
    picker.dismiss(animated: true)
    guard let task = active, task.controller === picker else { return }
    guard let provider = results.first?.itemProvider else {
      finish(task, ["status": "canceled"])
      return
    }
    guard
      let type = provider.registeredTypeIdentifiers.compactMap({ UTType($0) }).first(where: {
        $0.conforms(to: .image)
      })
    else {
      finish(task, ["status": "failed"])
      return
    }
    provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, _ in
      guard let url else {
        DispatchQueue.main.async { self.finish(task, ["status": "failed"]) }
        return
      }
      self.store(task, name: provider.suggestedName ?? url.lastPathComponent, type: type) {
        try FileManager.default.copyItem(at: url, to: $0)
      }
    }
  }

  private static let bound = NSMapTable<UIImageView, NSString>.weakToStrongObjects()
  static func bind(_ view: UIImageView, asset: String) {
    guard bound.object(forKey: view) as String? != asset else { return }
    bound.setObject(asset as NSString, forKey: view)
    guard asset.hasPrefix("private:") else {
      view.image = UIImage(named: asset)
      return
    }
    view.image = nil
    io.async {
      guard let url = resolve(String(asset.dropFirst(8))),
        let source = CGImageSourceCreateWithURL(url as CFURL, nil),
        let image = CGImageSourceCreateThumbnailAtIndex(
          source, 0,
          [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 640,
          ] as CFDictionary)
      else { return }
      DispatchQueue.main.async {
        if bound.object(forKey: view) as String? == asset { view.image = UIImage(cgImage: image) }
      }
    }
  }
}
