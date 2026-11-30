import UIKit

final class TestFixture: TestFixtureBindingsFactory, NativePlugin {
  func start(
    method: String, payload: Any?, presenter: UIViewController,
    complete: @escaping (Object) -> Void
  ) -> () -> Void {
    complete(["status": "plugin", "payload": "fixture"])
    return {}
  }
  func makeControl(_ events: TestFixtureBindings.Events) -> TestFixtureBindingsMount { Label() }
  private final class Label: TestFixtureBindingsMount {
    let label = UILabel()
    var view: UIView { label }
    func apply(_ props: TestFixtureBindings.Props, slots: [PluginControlSlot]) {
      label.text = String(props.count)
    }
    func dispose() {}
  }
}
