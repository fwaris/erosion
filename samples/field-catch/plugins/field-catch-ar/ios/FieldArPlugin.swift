import UIKit

protocol FieldArSharing: AnyObject {
  func share(_ frame: UIImage, from mount: CatchArView)
  func stopSharing(from mount: CatchArView)
}

final class FieldArPlugin: FieldArPluginBindingsFactory {
  private weak var sharing: FieldArSharing?

  init(sharing: FieldArSharing? = nil) { self.sharing = sharing }

  func makeControl(_ events: FieldArPluginBindings.Events) -> FieldArPluginBindingsMount {
    let view = CatchArView()
    view.shareFrame = { [weak sharing, weak view] frame in
      if let view { sharing?.share(frame, from: view) }
    }
    view.stopSharing = { [weak sharing, weak view] in
      if let view { sharing?.stopSharing(from: view) }
    }
    return view
  }
}
