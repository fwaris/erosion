import UIKit

final class CarouselPlugin: CarouselPluginBindingsFactory {
  func makeControl(_ events: CarouselPluginBindings.Events) -> CarouselPluginBindingsMount { Pager(events) }

  private final class SlideViewport: UIView {
    var updateOffsets: (() -> Void)?
    override func layoutSubviews() {
      super.layoutSubviews()
      updateOffsets?()
      layer.borderWidth = 1
      layer.borderColor = UIColor.separator.resolvedColor(with: traitCollection).cgColor
    }
  }

  private final class Pager: NSObject, CarouselPluginBindingsMount, UIGestureRecognizerDelegate {
    private let stack = UIStackView()
    private let pages = SlideViewport()
    private let position = UILabel()
    private let previous = UIButton(type: .system), next = UIButton(type: .system)
    private let events: CarouselPluginBindings.Events
    private var slots = [PluginControlSlot]()
    private var index = 0
    private var offset: CGFloat = 0
    private var dragOrigin: CGFloat?
    private var link: CADisplayLink?
    private var snapStart: CFTimeInterval = 0
    private var snapOrigin: CGFloat = 0
    private func place(_ value: CGFloat) {
      offset = max(0, min(CGFloat(slots.count - 1), value))
      for (i, slot) in slots.enumerated() {
        let delta = CGFloat(i) - offset
        slot.view.transform = CGAffineTransform(translationX: delta * pages.bounds.width, y: 0)
        slot.view.isHidden = abs(delta) >= 1
        slot.view.accessibilityElementsHidden = i != index
      }
    }
    private func stopSnap() {
      link?.invalidate()
      link = nil
    }
    private func settle() {
      stopSnap()
      guard offset != CGFloat(index), pages.bounds.width > 0,
            !UIAccessibility.isReduceMotionEnabled else { place(CGFloat(index)); return }
      snapOrigin = offset
      snapStart = CACurrentMediaTime()
      let timer = CADisplayLink(target: self, selector: #selector(frame))
      link = timer
      timer.add(to: .main, forMode: .common)
    }
    @objc private func frame() {
      let t = CGFloat(min(1, (CACurrentMediaTime() - snapStart) / 0.21))
      place(CGFloat(index) + (snapOrigin - CGFloat(index)) * (1 - t) * (1 - t))
      if t >= 1 { stopSnap() }
    }
    var view: UIView { stack }
    init(_ events: CarouselPluginBindings.Events) {
      self.events = events
      super.init()
      pages.updateOffsets = { [weak self] in
        guard let self else { return }; self.place(self.offset)
      }
      stack.axis = .vertical
      pages.backgroundColor = .secondarySystemGroupedBackground
      pages.layer.cornerRadius = 14
      pages.layer.cornerCurve = .continuous
      pages.clipsToBounds = true
      pages.accessibilityIdentifier = "carousel-viewport"
      pages.heightAnchor.constraint(equalToConstant: 220).isActive = true
      stack.addArrangedSubview(pages)
      position.font = .preferredFont(forTextStyle: .footnote)
      position.adjustsFontForContentSizeCategory = true
      position.textColor = .secondaryLabel
      let bar = UIStackView(arrangedSubviews: [previous, position, next])
      bar.alignment = .center
      let footer = UIView()
      footer.addSubview(bar)
      bar.translatesAutoresizingMaskIntoConstraints = false
      NSLayoutConstraint.activate([
        bar.centerXAnchor.constraint(equalTo: footer.centerXAnchor),
        bar.topAnchor.constraint(equalTo: footer.topAnchor),
        bar.bottomAnchor.constraint(equalTo: footer.bottomAnchor)
      ])
      stack.addArrangedSubview(footer)
      for (button, symbol, label) in [(previous,"chevron.left","Previous"),(next,"chevron.right","Next")] {
        button.setImage(UIImage(systemName: symbol), for: .normal)
        button.accessibilityLabel = label
        button.widthAnchor.constraint(equalToConstant: 48).isActive = true
        button.heightAnchor.constraint(equalToConstant: 48).isActive = true
      }
      previous.addAction(UIAction { [weak self] _ in self?.move(-1) }, for: .touchUpInside)
      next.addAction(UIAction { [weak self] _ in self?.move(1) }, for: .touchUpInside)
      let pan = UIPanGestureRecognizer(target: self, action: #selector(drag(_:)))
      pan.delegate = self
      pan.maximumNumberOfTouches = 1
      pages.addGestureRecognizer(pan)
    }
    func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
      guard let pan = recognizer as? UIPanGestureRecognizer else { return true }
      let velocity = pan.velocity(in: pages)
      return abs(velocity.x) > abs(velocity.y)
    }
    func gestureRecognizer(_ gesture: UIGestureRecognizer,
      shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
      other.view is UIScrollView
    }
    @objc private func drag(_ pan: UIPanGestureRecognizer) {
      let width = pages.bounds.width
      guard width > 0 else { return }
      let dx = pan.translation(in: pages).x
      switch pan.state {
      case .began:
        stopSnap()
        dragOrigin = offset
        place(offset - dx / width)
      case .changed:
        if let origin = dragOrigin { place(origin - dx / width) }
      case .ended:
        guard dragOrigin != nil else { return }
        dragOrigin = nil
        settle()
        if abs(dx) >= width * 0.25 || (abs(dx) >= 28 && abs(pan.velocity(in: pages).x) >= 500) {
          move(dx < 0 ? 1 : -1)
        }
      case .cancelled, .failed:
        dragOrigin = nil
        settle()
      default: break
      }
    }
    private func move(_ delta: Int) {
      let i = index + delta
      if slots.indices.contains(i) { events.emitSelectionChanged(slots[i].key) }
    }
    func apply(_ props: CarouselPluginBindings.Props, slots: [PluginControlSlot]) {
      let reordered = self.slots.map { $0.key } != slots.map { $0.key }
      let oldIndex = index
      self.slots = slots
      index = slots.firstIndex { $0.key == props.selected } ?? 0
      for old in pages.subviews where !slots.contains(where: { $0.view === old }) {
        old.removeFromSuperview()
      }
      for slot in slots {
        if slot.view.superview == nil {
          pages.addSubview(slot.view)
          slot.view.translatesAutoresizingMaskIntoConstraints = false
          NSLayoutConstraint.activate([
            slot.view.leadingAnchor.constraint(equalTo: pages.leadingAnchor, constant: 16),
            slot.view.trailingAnchor.constraint(equalTo: pages.trailingAnchor, constant: -16),
            slot.view.centerYAnchor.constraint(equalTo: pages.centerYAnchor),
            slot.view.heightAnchor.constraint(lessThanOrEqualTo: pages.heightAnchor)
          ])
        }
      }
      if reordered {
        dragOrigin = nil
        stopSnap()
        place(CGFloat(index))
      } else if oldIndex != index {
        dragOrigin = nil
        settle()
      } else { place(offset) }
      position.text = slots.isEmpty ? "No slides" : "\(index + 1) of \(slots.count)"
      previous.isEnabled = index > 0
      next.isEnabled = index + 1 < slots.count
    }
    func dispose() { stopSnap(); slots = [] }
  }
}
