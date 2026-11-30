import LocalAuthentication
import Security
import UIKit

final class DeviceUtilities {
  var send: ((Int, Int, Object) -> Void)?
  private var auth: LAContext?
  private var pending = 0
  private var route = -1
  static func feature(_ op: String) -> String {
    if op.hasPrefix("clipboard_") { return "clipboard" }
    if op.hasPrefix("secret_") { return "secure" }
    return op == "authenticate" || op == "verify_device_owner" ? "biometrics" : op
  }
  func cancel(_ id: Int) {
    guard pending == id, let context = auth else { return }
    auth = nil
    context.invalidate()
    send?(route, id, ["status": "canceled"])
  }
  func close() { cancel(pending) }
  func start(_ req: Object, id: Int, owner: Int) {
    guard auth == nil else {
      send?(owner, id, ["status": "busy"])
      return
    }
    let op = req["op"] as? String ?? ""
    switch op {
    case "clipboard_read":
      send?(owner, id, ["status": "text", "value": UIPasteboard.general.string ?? ""])
      return
    case "clipboard_write": UIPasteboard.general.string = req["text"] as? String
    case "haptic":
      switch req["feedback"] as? String {
      case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
      case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
      case "firm": UIImpactFeedbackGenerator(style: .heavy).impactOccurred(intensity: 0.85)
      default: UISelectionFeedbackGenerator().selectionChanged()
      }
    default:
      let context = LAContext()
      auth = context
      pending = id
      route = owner
      let finish: (Object) -> Void = { outcome in
        DispatchQueue.main.async {
          guard self.auth === context else { return }
          self.auth = nil
          self.send?(owner, id, outcome)
        }
      }
      if op == "authenticate" || op == "verify_device_owner" {
        let policy: LAPolicy = op == "verify_device_owner" ? .deviceOwnerAuthentication : .deviceOwnerAuthenticationWithBiometrics
        var error: NSError?
        guard context.canEvaluatePolicy(policy, error: &error)
        else {
          finish(["status": op == "verify_device_owner" && error?.code == LAError.passcodeNotSet.rawValue ? "setup_required" : "unavailable"])
          return
        }
        context.evaluatePolicy(
          policy, localizedReason: "Confirm your identity"
        ) { ok, error in
          let canceled = [
            LAError.userCancel.rawValue, LAError.systemCancel.rawValue, LAError.appCancel.rawValue,
          ].contains((error as NSError?)?.code ?? 0)
          finish(["status": ok ? "completed" : canceled ? "canceled" : "denied"])
        }
      } else {
        DispatchQueue.global(qos: .userInitiated).async {
          let service = (Bundle.main.bundleIdentifier ?? "mrust") + ".secrets"
          var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
            kSecAttrAccount as String: req["key"] as? String ?? "",
            kSecUseAuthenticationContext as String: context,
          ]
          var status: OSStatus
          switch op {
          case "secret_get":
            query[kSecReturnData as String] = true
            var data: CFTypeRef?
            status = SecItemCopyMatching(query as CFDictionary, &data)
            if status == errSecSuccess, let data = data as? Data,
              let value = String(data: data, encoding: .utf8)
            {
              finish(["status": "text", "value": value])
              return
            }
          case "secret_delete":
            status = SecItemDelete(query as CFDictionary)
            if status == errSecItemNotFound { status = errSecSuccess }
          case "secret_set":
            var attrs: [String: Any] = [
              kSecValueData as String: Data((req["value"] as? String ?? "").utf8)
            ]
            let locked = req["protected"] as? Bool == true
            if locked
              && !context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
            {
              finish(["status": "unavailable"])
              return
            }
            guard
              let access = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                locked ? .biometryCurrentSet : [], nil)
            else {
              finish(["status": "unavailable"])
              return
            }
            attrs[kSecAttrAccessControl as String] = access
            status = SecItemAdd(query.merging(attrs) { _, new in new } as CFDictionary, nil)
            if status == errSecDuplicateItem {
              status = SecItemUpdate(query as CFDictionary, attrs as CFDictionary)
            }
          default:
            finish(["status": "unavailable"])
            return
          }
          let outcome: String
          switch status {
          case errSecSuccess: outcome = "completed"
          case errSecItemNotFound, errSecNotAvailable: outcome = "unavailable"
          case errSecUserCanceled: outcome = "canceled"
          case errSecInteractionNotAllowed, errSecAuthFailed: outcome = "denied"
          default: outcome = "failed"
          }
          finish(["status": outcome])
        }
      }
      return
    }
    send?(owner, id, ["status": "completed"])
  }
}
