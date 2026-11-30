import UIKit

import WebKit

final class WebviewPlugin: WebviewPluginBindingsFactory {
  func makeControl(_ events: WebviewPluginBindings.Events) -> WebviewPluginBindingsMount { Browser(events) }

  private final class NoRedirect: NSObject, URLSessionTaskDelegate {
    func urlSession(
      _ session: URLSession, task: URLSessionTask,
      willPerformHTTPRedirection response: HTTPURLResponse,
      newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void
    ) { completionHandler(nil) }
  }
  private final class Browser: NSObject, WebviewPluginBindingsMount, WKNavigationDelegate {
    let web: WKWebView
    let events: WebviewPluginBindings.Events
    let session = URLSession(configuration: .ephemeral, delegate: NoRedirect(), delegateQueue: nil)
    var origins = Set<String>()
    var generation = 0
    var task: URLSessionDataTask?
    var document: WKNavigation?
    var address = "about:blank"
    var requested: WebviewPluginBindings.Page?
    var view: UIView { web }
    init(_ events: WebviewPluginBindings.Events) {
      self.events = events
      let config = WKWebViewConfiguration()
      config.defaultWebpagePreferences.allowsContentJavaScript = false
      web = WKWebView(frame: .zero, configuration: config)
      super.init()
      web.navigationDelegate = self
      let size = web.heightAnchor.constraint(equalToConstant: 220)
      size.priority = .defaultHigh
      size.isActive = true
    }
    func origin(_ url: URL) -> String? {
      guard url.scheme?.lowercased() == "https", url.user == nil, url.password == nil,
        let host = url.host?.lowercased()
      else { return nil }
      return "https://" + host + (url.port.flatMap { $0 == 443 ? nil : ":\($0)" } ?? "")
    }
    func apply(_ props: WebviewPluginBindings.Props, slots: [PluginControlSlot]) {
      let previous = origins
      origins = Set(
        props.origins.compactMap { raw in
          guard let u = URL(string: raw), u.path.isEmpty || u.path == "/", u.query == nil,
            u.fragment == nil
          else { return nil }
          return origin(u)
        })
      let same = requested?.kind == props.page.kind && requested?.value == props.page.value
      requested = props.page
      if same && (previous == origins || (address == "about:blank" && props.page.kind == .Html)) {
        return
      }
      cancel()
      switch props.page.kind {
      case .Html: show(props.page.value, nil)
      case .Https: open(props.page.value, 0)
      }
    }
    func cancel() {
      generation += 1
      task?.cancel()
      web.stopLoading()
      document = nil
    }
    func show(_ html: String, _ url: URL?) {
      address = url?.absoluteString ?? "about:blank"
      let escaped = address.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(
        of: "\"", with: "&quot;")
      let base = url == nil ? "" : "<base href=\"\(escaped)\">"
      document = web.loadHTMLString(base + html, baseURL: nil)
    }
    func open(_ raw: String, _ redirects: Int) {
      guard let url = URL(string: raw), url.scheme != nil,
        url.scheme?.lowercased() != "https" || url.host != nil
      else {
        events.emitLoadFailed(.init(reason: "Invalid page address"))
        return
      }
      guard let o = origin(url), origins.contains(o) else {
        events.emitBlocked(.init(url: raw))
        return
      }
      guard redirects <= 10 else {
        events.emitLoadFailed(.init(reason: "Too many redirects"))
        return
      }
      let ticket = generation
      task = session.dataTask(with: url) { [weak self] data, response, error in
        DispatchQueue.main.async {
          guard let self, ticket == self.generation else { return }
          if let http = response as? HTTPURLResponse {
            if (300..<400).contains(http.statusCode),
              let loc = http.value(forHTTPHeaderField: "Location"),
              let next = URL(string: loc, relativeTo: url)?.absoluteString
            {
              self.open(next, redirects + 1)
              return
            }
            if (200..<300).contains(http.statusCode), let data, data.count <= 2_097_152 {
              self.show(String(decoding: data, as: UTF8.self), url)
              return
            }
          }
          self.events.emitLoadFailed(
            .init(reason: error?.localizedDescription ?? "Could not load document"))
        }
      }
      task?.resume()
    }
    func webView(
      _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
      decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
      if action.navigationType == .other && action.request.url?.absoluteString == "about:blank" {
        decisionHandler(.allow)
        return
      }
      decisionHandler(.cancel)
      if action.targetFrame?.isMainFrame != false, let url = action.request.url {
        cancel()
        open(url.absoluteString, 0)
      }
    }
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
      if navigation === document { events.emitLoaded(.init(url: address)) }
    }
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
      if navigation === document {
        events.emitLoadFailed(.init(reason: error.localizedDescription))
      }
    }
    func dispose() {
      cancel()
      web.navigationDelegate = nil
      session.invalidateAndCancel()
    }
  }
}
