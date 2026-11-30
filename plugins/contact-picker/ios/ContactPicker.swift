import ContactsUI
import UIKit

final class ContactPicker: NativePlugin {
  private final class Selection: NSObject, CNContactPickerDelegate, UIAdaptivePresentationControllerDelegate {
    let complete: (Object) -> Void
    init(_ complete: @escaping (Object) -> Void) { self.complete = complete }
    func contactPicker(_ picker: CNContactPickerViewController, didSelect contact: CNContact) {
      guard let name = CNContactFormatter.string(from: contact, style: .fullName), !name.isEmpty else {
        complete(["status":"failed"]); return
      }
      complete(["status":"plugin", "payload":name])
    }
    func contactPickerDidCancel(_ picker: CNContactPickerViewController) { complete(["status":"canceled"]) }
    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) { complete(["status":"canceled"]) }
  }

  func start(method: String, payload: Any?, presenter: UIViewController,
             complete: @escaping (Object) -> Void) -> () -> Void {
    guard method == "pick" else { complete(["status":"unavailable"]); return {} }
    guard presenter.viewIfLoaded?.window != nil, presenter.presentedViewController == nil else {
      complete(["status":"busy"]); return {}
    }
    let picker = CNContactPickerViewController()
    let selection = Selection(complete)
    picker.delegate = selection
    presenter.present(picker, animated: true)
    picker.presentationController?.delegate = selection
    return { [weak picker, selection] in
      withExtendedLifetime(selection) { picker?.dismiss(animated: false) }
    }
  }
}
