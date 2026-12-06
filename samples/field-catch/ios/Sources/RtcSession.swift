import AVFoundation
import CoreMotion
import UIKit
import WebRTC

/// One peer connection owned by the current Rust route. All bridge callbacks run on main.
final class RtcSession: NSObject, RTCPeerConnectionDelegate, RTCDataChannelDelegate, RTCVideoViewDelegate {
  private lazy var factory: RTCPeerConnectionFactory = {
    RTCInitializeSSL()
    let audio = RTCAudioSession.sharedInstance()
    audio.useManualAudio = true
    audio.isAudioEnabled = false
    return RTCPeerConnectionFactory(encoderFactory: RTCDefaultVideoEncoderFactory(),
                                    decoderFactory: RTCDefaultVideoDecoderFactory())
  }()
  private let signalingHTTP: URLSession = {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.waitsForConnectivity = true
    configuration.timeoutIntervalForResource = 25
    return URLSession(configuration: configuration)
  }()
  private let motion = CMMotionManager()
  private var pc: RTCPeerConnection?
  private var channel: RTCDataChannel?
  private var mic: RTCAudioTrack?
  private var peerMic = false
  private var camera: RTCVideoTrack?
  private var capturer: RTCCameraVideoCapturer?
  private var audioSender: RTCRtpSender?
  private var videoSender: RTCRtpSender?
  private weak var sharingMount: CatchArView?
  private var arShareTrack: RTCVideoTrack?
  private var arCapturer: RTCVideoCapturer?
  private var arVideoSource: RTCVideoSource?
  private weak var arSpectator: RTCMTLVideoView?
  private var remote: RTCVideoTrack?
  private weak var renderer: RTCMTLVideoView?
  weak var presenter:UIViewController?
  private var sheet:FieldCallSheet?
  private weak var preview:RTCMTLVideoView?
  private var facing:AVCaptureDevice.Position = .front
  private var mediaTicket=0
  var canFlip:Bool {
    let devices=RTCCameraVideoCapturer.captureDevices()
    return devices.contains{$0.position == .front} && devices.contains{$0.position == .back}
  }
  private func hideSheet(){
    sheet?.dismiss(animated:false); sheet=nil
    if let preview{camera?.remove(preview)};preview=nil
    if let renderer{remote?.remove(renderer)};renderer=nil
  }
  private func panel(_ cmd:Object){
    guard cmd["phase"] as? String != "idle" else{hideSheet();return}
    let panel=sheet ?? FieldCallSheet()
    if sheet==nil {
      let g=generation
      panel.action={[weak self] id,key in self?.emit(g,["kind":"call_panel","id":id,"action":key])}
      panel.modalPresentationStyle = .pageSheet
      sheet=panel;presenter?.present(panel,animated:true);panel.presentationController?.delegate=panel
    }
    panel.update(cmd,session:self)
  }
  private var candidates: [RTCIceCandidate] = []
  private var generation = -1
  private var callback: ((Object)->Void)?
  private let constraints = RTCMediaConstraints(mandatoryConstraints:nil,optionalConstraints:nil)
  private lazy var config: Object = {
    guard let url=Bundle.main.url(forResource:"field-catch",withExtension:"json"),
          let data=try? Data(contentsOf:url),let object=try? JSONSerialization.jsonObject(with:data) else{return [:]}
    return object as? Object ?? [:]
  }()
  private func emit(_ g:Int,_ msg:Object) {
    DispatchQueue.main.async { [weak self] in
      guard let self,self.generation==g else{return}
      self.callback?(["kind":"rtc","generation":g,"message":msg])
    }
  }
  private func fail(_ g:Int,_ msg:String){emit(g,["kind":"error","message":msg])}
  func close(){
    stopArShare()
    if let arSpectator {remote?.remove(arSpectator)};arSpectator=nil
    hideSheet();mediaTicket+=1;facing = .front
    generation = -1
    peerMic = false
    mic?.isEnabled = false
    audioSender?.track = nil
    applyAudioGate()
    motion.stopDeviceMotionUpdates()
    if let renderer {remote?.remove(renderer)}
    capturer?.stopCapture()
    channel?.delegate=nil;channel?.close();channel=nil
    pc?.delegate=nil;pc?.close();pc=nil
    camera=nil;mic=nil;capturer=nil;remote=nil;renderer=nil;audioSender=nil;videoSender=nil
    candidates.removeAll();callback=nil
  }
  func handle(_ effect:Object,send:@escaping(Object)->Void){
    if effect["kind"] as? String=="tilt" {
      motion.stopDeviceMotionUpdates()
      if effect["enabled"] as? Bool==true && motion.isDeviceMotionAvailable {
        motion.deviceMotionUpdateInterval=0.1
        motion.startDeviceMotionUpdates(to:.main){[weak self] value,_ in
          guard let self,self.generation>=0,let a=value?.attitude else{return}
          send(["kind":"tilt","roll":a.roll,"pitch":a.pitch])
        }
      }
      return
    }
    guard let g=effect["generation"] as? Int,let cmd=effect["command"] as? Object,let op=cmd["op"] as? String else{return}
    if op=="bind_field"{generation=g;callback=send;return}
    if op=="auth"{close();generation=g;callback=send;request(g,cmd);return}
    guard g==generation else{return}
    switch op {
    case "http":request(g,cmd)
    case "database":database(g,cmd)
    case "open":open(g,cmd)
    case "offer":describe(g,true)
    case "signal":signal(g,cmd)
    case "call_panel":panel(cmd)
    case "flip_camera":
      facing = facing == .front ? .back : .front
      media(g,["mic":mic?.isEnabled==true,"camera":true,"revision":cmd["revision"] ?? 0],switching:true)
    case "media":media(g,cmd)
    case "audio_playout":
      peerMic = cmd["enabled"] as? Bool == true
      applyAudioGate()
    case "send":
      if let body=cmd["body"],let data=try? JSONSerialization.data(withJSONObject:body){
        _=channel?.sendData(RTCDataBuffer(data:data,isBinary:false))
      }
    case "close":close()
    default:break
    }
  }
  private func brokerError(_ g: Int, _ message: String) {
    emit(g, ["kind":"broker_error", "message":message])
  }
  private func request(_ g:Int,_ cmd:Object){
    let auth=cmd["op"] as? String=="auth", name=(cmd["name"] as? String) ?? "auth"
    let project=config["projectId"] as? String ?? "", key=config["webApiKey"] as? String ?? ""
    var dev=config["localEndpoint"] as? String ?? ""
    if !dev.isEmpty, let broker = Bundle.main.object(forInfoDictionaryKey:"FieldCatchDeviceBroker") as? String,
       !broker.isEmpty { dev = broker }
    #if !targetEnvironment(simulator)
    if let host = URL(string:dev)?.host, ["127.0.0.1","localhost","::1"].contains(host) {
      brokerError(g,"This iPhone needs a reachable Field server. Configure FIELD_CATCH_DEVICE_BROKER or Firebase.")
      return
    }
    #endif
    let spark = dev.isEmpty && !(config["databaseUrl"] as? String ?? "").isEmpty
    guard !dev.isEmpty || (!key.isEmpty && (spark || !project.isEmpty)) else{brokerError(g,"Configure Firebase or the local signaling endpoint first.");return}
    let region=config["region"] as? String ?? "us-central1"
    let endpoint = !dev.isEmpty ? dev+"/"+name : auth ? "https://identitytoolkit.googleapis.com/v1/accounts:signUp?key="+key : "https://"+region+"-"+project+".cloudfunctions.net/"+name
    guard let url=URL(string:endpoint) else{brokerError(g,"Invalid signaling endpoint.");return}
    var r=URLRequest(url:url);r.httpMethod="POST";r.timeoutInterval=15
    r.setValue("application/json",forHTTPHeaderField:"Content-Type")
    if let token=cmd["token"] as? String{r.setValue("Bearer "+token,forHTTPHeaderField:"Authorization")}
    let body:Object=auth ? ["returnSecureToken":true] : ["data":cmd["data"] ?? [:]]
    r.httpBody=try? JSONSerialization.data(withJSONObject:body)
    signalingHTTP.dataTask(with:r){[weak self] data,response,error in
      guard let self else{return}
      if let error {self.brokerError(g,"Room server: \(error.localizedDescription)");return}
      guard let status=(response as? HTTPURLResponse)?.statusCode,(200..<300).contains(status),let data,
            let json=(try? JSONSerialization.jsonObject(with:data)) as? Object else{self.brokerError(g,name+" request failed.");return}
      var result=auth ? ["token":json["idToken"] ?? ""] : json["result"] as? Object ?? [:]
      if auth && spark { result["uid"] = json["localId"]; result["kind"] = "spark_auth" }
      else { result["kind"] = name }
      self.emit(g,result)
    }.resume()
  }
  private func database(_ generation: Int, _ command: Object) {
    guard let base = config["databaseUrl"] as? String,
          let parsed = URLComponents(string: base), parsed.scheme == "https",
          let host = parsed.host,
          host.hasSuffix(".firebaseio.com") || host.hasSuffix(".firebasedatabase.app"),
          let path = command["path"] as? String, let token = command["token"] as? String,
          let method = command["method"] as? String, let reply = command["reply"] as? String
    else { brokerError(generation, "Invalid Firebase Realtime Database configuration."); return }
    var endpoint = URLComponents()
    endpoint.scheme = "https"
    endpoint.host = host
    endpoint.path = "/" + path + ".json"
    endpoint.queryItems = [URLQueryItem(name: "auth", value: token)]
    guard let url = endpoint.url else { brokerError(generation, "Invalid Field database URL."); return }
    var request = URLRequest(url: url)
    request.httpMethod = method
    request.timeoutInterval = 15
    if method == "PUT" {
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
      request.httpBody = try? JSONSerialization.data(withJSONObject: command["body"] ?? NSNull(), options: .fragmentsAllowed)
    }
    signalingHTTP.dataTask(with: request) { [weak self] data, response, _ in
      guard let self else { return }
      guard let status = (response as? HTTPURLResponse)?.statusCode else {
        self.brokerError(generation, "Could not reach the Field database.")
        return
      }
      let body = data.flatMap { try? JSONSerialization.jsonObject(with: $0, options: .fragmentsAllowed) } ?? NSNull()
      self.emit(generation, ["kind":"database", "reply":reply, "status":status, "body":body])
    }.resume()
  }

  private func open(_ g:Int,_ cmd:Object) {
    let cfg=RTCConfiguration();cfg.sdpSemantics = .unifiedPlan
    cfg.iceServers=(cmd["servers"] as? [Object] ?? []).map { s in
      let urls=s["urls"] as? [String] ?? [s["urls"] as? String ?? ""]
      return RTCIceServer(urlStrings:urls,username:s["username"] as? String,credential:s["credential"] as? String)
    }
    guard let connection=factory.peerConnection(with:cfg,constraints:constraints,delegate:self) else{fail(g,"Could not create peer connection.");return}
    pc=connection
    applyAudioGate()
    if cmd["host"] as? Bool == true {
      audioSender=connection.addTransceiver(of:.audio,init:RTCRtpTransceiverInit())?.sender
      videoSender=connection.addTransceiver(of:.video,init:RTCRtpTransceiverInit())?.sender
      if let channel=connection.dataChannel(forLabel:"field-catch",configuration:RTCDataChannelConfiguration()){bind(channel)}
    }
    emit(g,["kind":"opened"])
  }
  private func describe(_ g:Int,_ offer:Bool) {
    guard let pc else{return}
    let done:(RTCSessionDescription?,Error?)->Void = {[weak self,weak pc] s,_ in
      guard let self, let pc else{return}
      guard let s else{self.fail(g,"Could not create session description.");return}
      pc.setLocalDescription(s){err in
        if err != nil{self.fail(g,"Cannot set local description.");return}
        self.emit(g,["kind":"local","type":offer ? "offer":"answer","body":s.sdp])
      }
    }
    if offer{pc.offer(for:constraints,completionHandler:done)}else{pc.answer(for:constraints,completionHandler:done)}
  }
  private func signal(_ g:Int,_ cmd:Object){
    guard let pc,let type=cmd["type"] as? String,let body=cmd["body"] as? String else{return}
    if type=="candidate" {
      guard let j=(try? JSONSerialization.jsonObject(with:Data(body.utf8))) as? Object,let s=j["sdp"] as? String else{return}
      let c=RTCIceCandidate(sdp:s,sdpMLineIndex:Int32(j["index"] as? Int ?? 0),sdpMid:j["mid"] as? String)
      if pc.remoteDescription==nil{candidates.append(c)}else{pc.add(c){_ in}}
      return
    }
    pc.setRemoteDescription(RTCSessionDescription(type:type=="offer" ? .offer:.answer,sdp:body)){[weak self] err in
      DispatchQueue.main.async {
        guard let self,self.generation==g else{return}
        if err != nil{self.fail(g,"Cannot apply peer description.");return}
        self.candidates.forEach{pc.add($0){_ in}};self.candidates.removeAll()
        for transceiver in pc.transceivers {
          if type == "offer" {
            var directionError: NSError?
            transceiver.setDirection(.sendRecv, error:&directionError)
            if directionError != nil { self.fail(g,"Cannot negotiate two-way media."); return }
            if transceiver.mediaType == .audio {self.audioSender = transceiver.sender}
            if transceiver.mediaType == .video {self.videoSender = transceiver.sender}
          }
          if let track = transceiver.receiver.track as? RTCVideoTrack { self.attach(track) }
        }
        if type=="offer"{self.describe(g,false)}
      }
    }
  }
  private var mediaTask: Task<Void,Never>?
  private func applyAudioGate() {
    let talk = mic?.isEnabled == true && audioSender?.track != nil
    if #available(iOS 17.0, *) {
      try? AVAudioApplication.shared.setInputMuted(!talk)
    }
    RTCAudioSession.sharedInstance().isAudioEnabled = talk || peerMic
  }

  private func media(_ g:Int,_ cmd:Object,switching:Bool=false){
    mediaTicket+=1;let ticket=mediaTicket
    let audio=cmd["mic"] as? Bool==true, video=cmd["camera"] as? Bool==true
    if !audio {
      mic?.isEnabled = false
      audioSender?.track = nil
      applyAudioGate()
    }
    let previous = mediaTask
    mediaTask = Task { @MainActor in
      await previous?.value
      guard self.generation == g && self.mediaTicket==ticket else {return}
      var allowAudio=false,allowVideo=false
      if audio{allowAudio=await AVCaptureDevice.requestAccess(for:.audio)}
      if video{allowVideo=await AVCaptureDevice.requestAccess(for:.video)}
      guard self.generation==g && self.mediaTicket==ticket else{return}
      allowAudio = allowAudio && self.audioSender != nil
      if allowAudio && self.mic==nil{self.mic=self.factory.audioTrack(withTrackId:"mic")}
      self.mic?.isEnabled=allowAudio;self.audioSender?.track=allowAudio ? self.mic:nil
      self.applyAudioGate()
      if switching || !allowVideo {
        if let preview=self.preview {self.camera?.remove(preview)}
        await self.capturer?.stopCapture();self.capturer=nil;self.camera=nil;self.videoSender?.track=self.arShareTrack
        if !allowVideo {self.facing = .front}
      }
      guard self.generation==g && self.mediaTicket==ticket else{return}
      if allowVideo && self.camera==nil {
        let source=self.factory.videoSource();let capture=RTCCameraVideoCapturer(delegate:source)
        let devices=RTCCameraVideoCapturer.captureDevices()
        if let device=devices.first(where:{$0.position == self.facing}) ?? devices.first,
           let format=RTCCameraVideoCapturer.supportedFormats(for:device).min(by:{
              abs(Int(CMVideoFormatDescriptionGetDimensions($0.formatDescription).width)-640)<abs(Int(CMVideoFormatDescriptionGetDimensions($1.formatDescription).width)-640)
           }) {
          self.camera=self.factory.videoTrack(with:source,trackId:"camera");self.capturer=capture
          do { try await capture.startCapture(with:device,format:format,fps:min(24,Int(format.videoSupportedFrameRateRanges.first?.maxFrameRate ?? 24))) }
          catch { self.camera=nil;self.capturer=nil }
        }
        if let preview=self.preview { self.camera?.add(preview) }
      }
      guard self.generation == g && self.mediaTicket==ticket else {return}
      self.videoSender?.track=self.camera ?? self.arShareTrack
      self.emit(g,["kind":"media","revision":cmd["revision"] ?? 0,"mic":allowAudio,"camera":self.camera != nil,
                   "message":video && self.camera==nil ? "Camera unavailable. The game and voice still work.":"Connected"])
    }
  }
  func stopArShare() {
    if let arShareTrack, videoSender?.track === arShareTrack { videoSender?.track = nil }
    arShareTrack = nil
    arCapturer = nil
    arVideoSource = nil
  }
  func sendArFrame(_ snapshot: UIImage) {
    guard camera == nil, let sender = videoSender, let image = snapshot.cgImage,
          image.width > 0, image.height > 0 else { return }
    let width = min(320, image.width) & ~1
    let height = min(640, Int(Double(image.height) * Double(width) / Double(image.width))) & ~1
    guard width > 0, height > 0 else { return }
    var buffer: CVPixelBuffer?
    guard CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_32BGRA, nil, &buffer) == kCVReturnSuccess,
          let buffer else { return }
    CVPixelBufferLockBaseAddress(buffer, [])
    if let context = CGContext(data: CVPixelBufferGetBaseAddress(buffer), width: width, height: height,
                               bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(buffer),
                               space: CGColorSpaceCreateDeviceRGB(),
                               bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue) {
      context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    }
    CVPixelBufferUnlockBaseAddress(buffer, [])
    if arShareTrack == nil {
      let source = factory.videoSource()
      let track = factory.videoTrack(with: source, trackId: "field-catch-ar")
      arVideoSource = source
      arCapturer = RTCVideoCapturer(delegate: source)
      arShareTrack = track
      sender.track = track
      emit(generation, ["kind":"ar_stream_started"])
    }
    guard let source = arVideoSource, let capturer = arCapturer else { return }
    source.capturer(capturer, didCapture: RTCVideoFrame(buffer: RTCCVPixelBuffer(pixelBuffer: buffer),
                rotation: ._0, timeStampNs: Int64(CACurrentMediaTime() * 1_000_000_000)))
  }
  func arSpectatorView() -> UIView {
    if let arSpectator { remote?.remove(arSpectator) }
    let view = RTCMTLVideoView(frame: .zero)
    view.backgroundColor = .black
    view.videoContentMode = .scaleAspectFit
    view.accessibilityLabel = "Catcherâ€™s AR view"
    arSpectator = view
    remote?.add(view)
    return view
  }
  func detachArSpectator(_ view: UIView) {
    if let arSpectator, arSpectator === view {remote?.remove(arSpectator); self.arSpectator=nil}
  }
  func view(local:Bool)->UIView{
    let v=RTCMTLVideoView(frame:.zero)
    v.videoContentMode = .scaleAspectFit
    v.isAccessibilityElement = true
    if local {preview=v;camera?.add(v);v.accessibilityLabel="Your camera";return v}
    if let renderer {remote?.remove(renderer)}
    v.accessibilityIdentifier="rtc_video/partner"
    v.accessibilityLabel = "Partner video"
    v.delegate = self
    renderer=v;remote?.add(v);return v
  }
  func videoView(_ videoView: RTCVideoRenderer, didChangeVideoSize size: CGSize) {
    DispatchQueue.main.async { [weak self] in
      guard let view = self?.renderer, view === videoView as AnyObject, size.width > 0, size.height > 0 else {return}
      view.accessibilityValue = "Receiving video"
    }
  }
  private func attach(_ track: RTCVideoTrack) {
    if let renderer {remote?.remove(renderer); track.add(renderer)}
    if let arSpectator { remote?.remove(arSpectator); track.add(arSpectator) }
    remote = track
  }
  private func bind(_ c:RTCDataChannel){channel=c;c.delegate=self;if c.readyState == .open{emit(generation,["kind":"connected"])}}
  func dataChannelDidChangeState(_ c:RTCDataChannel){DispatchQueue.main.async{[weak self] in
    guard let self,c===self.channel else{return};if c.readyState == .open{self.emit(self.generation,["kind":"connected"])}
    else if c.readyState == .closed{self.fail(self.generation,"Partner disconnected.")}
  }}
  func dataChannel(_ c:RTCDataChannel,didReceiveMessageWith buffer:RTCDataBuffer){
    guard !buffer.isBinary,buffer.data.count<=16384,let body=(try? JSONSerialization.jsonObject(with:buffer.data)) as? Object else{return}
    DispatchQueue.main.async{[weak self] in guard let self,c===self.channel else{return};self.emit(self.generation,["kind":"data","body":body])}
  }
  func peerConnection(_ p:RTCPeerConnection,didGenerate c:RTCIceCandidate){
    DispatchQueue.main.async{[weak self] in guard let self,p===self.pc else{return}
      let j:Object=["mid":c.sdpMid ?? "","index":Int(c.sdpMLineIndex),"sdp":c.sdp]
      if let data=try? JSONSerialization.data(withJSONObject:j){self.emit(self.generation,["kind":"local","type":"candidate","body":String(decoding:data,as:UTF8.self)])}
    }
  }
  func peerConnection(_ p:RTCPeerConnection,didOpen c:RTCDataChannel){DispatchQueue.main.async{[weak self] in if p===self?.pc{self?.bind(c)}}}
  func peerConnection(_ p:RTCPeerConnection,didStartReceivingOn transceiver:RTCRtpTransceiver){
    DispatchQueue.main.async{[weak self] in guard let self,p===self.pc,let t=transceiver.receiver.track as? RTCVideoTrack else{return}
      self.attach(t)
    }
  }
  func peerConnection(_ p:RTCPeerConnection,didChange state:RTCIceConnectionState){if state == .failed{DispatchQueue.main.async{[weak self] in if let self,p===self.pc{self.fail(self.generation,"Direct connection failed. Try another Wi-Fi or cellular network.")}}}}
  func peerConnection(_ p:RTCPeerConnection,didChange state:RTCSignalingState){}
  func peerConnection(_ p:RTCPeerConnection,didChange state:RTCIceGatheringState){}
  func peerConnection(_ p:RTCPeerConnection,didAdd stream:RTCMediaStream){}
  func peerConnection(_ p:RTCPeerConnection,didRemove stream:RTCMediaStream){}
  func peerConnectionShouldNegotiate(_ p:RTCPeerConnection){}
  func peerConnection(_ p:RTCPeerConnection,didRemove candidates:[RTCIceCandidate]){}
}

private final class FieldCallSheet: UIViewController, UIAdaptivePresentationControllerDelegate {
  var action: ((Int,String)->Void)?
  private let stack = UIStackView()
  private let stage = UIView()
  private let controls = UIStackView()
  private var phase = ""
  private var callID = 0
  private weak var micButton: UIButton?, cameraButton: UIButton?, flipButton: UIButton?

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = UIColor(red: 0.125, green: 0.169, blue: 0.153, alpha: 1)
    stack.axis = .vertical
    stack.spacing = 12
    stack.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(stack)
    let safe = view.safeAreaLayoutGuide
    NSLayoutConstraint.activate([
      stack.topAnchor.constraint(equalTo: safe.topAnchor, constant: 18),
      stack.bottomAnchor.constraint(equalTo: safe.bottomAnchor, constant: -12),
      stack.leadingAnchor.constraint(equalTo: safe.leadingAnchor, constant: 16),
      stack.trailingAnchor.constraint(equalTo: safe.trailingAnchor, constant: -16)
    ])
    stage.layer.cornerRadius = 16
    stage.layer.cornerCurve = .continuous
    stage.clipsToBounds = true
    controls.spacing = 8
  }

  private func setIcon(_ button: UIButton?, _ symbol: String, _ label: String) {
    button?.setImage(UIImage(systemName: symbol, withConfiguration:
      UIImage.SymbolConfiguration(pointSize: 22, weight: .medium)), for: .normal)
    button?.accessibilityLabel = label
  }

  @discardableResult private func button(_ label: String, _ symbol: String, _ key: String, color: UIColor = UIColor(white: 0.26, alpha: 1)) -> UIButton {
    let button = UIButton(type: .system)
    button.tintColor = .white
    button.backgroundColor = color
    button.layer.cornerRadius = 26
    button.accessibilityIdentifier = "call/" + key
    setIcon(button, symbol, label)
    button.addAction(UIAction { [weak self] _ in
      guard let self else { return }
      self.action?(self.callID, key)
    }, for: .touchUpInside)
    controls.addArrangedSubview(button)
    NSLayoutConstraint.activate([button.widthAnchor.constraint(equalToConstant: 52),
                                button.heightAnchor.constraint(equalToConstant: 52)])
    return button
  }

  func update(_ state: Object, session: RtcSession) {
    loadViewIfNeeded()
    callID = state["id"] as? Int ?? 0
    let next = state["phase"] as? String ?? ""
    if next != phase {
      phase = next
      let active = phase == "active", incoming = phase == "incoming"
      if let sheet = sheetPresentationController {
        sheet.detents = active ? [.large()] : [.medium(), .large()]
        sheet.selectedDetentIdentifier = active ? .large : .medium
        sheet.preferredCornerRadius = 28
        sheet.prefersGrabberVisible = true
      }
      controls.removeFromSuperview()
      for view in stack.arrangedSubviews { view.removeFromSuperview() }
      for view in controls.arrangedSubviews { view.removeFromSuperview() }
      for view in stage.subviews { view.layer.removeAllAnimations(); view.removeFromSuperview() }

      let title = UILabel()
      title.font = .preferredFont(forTextStyle: .title2)
      title.adjustsFontForContentSizeCategory = true
      title.textAlignment = .center
      title.textColor = .white
      title.accessibilityTraits.insert(.header)
      title.text = active ? "Video call" : incoming ? "Incoming video call" : "Calling your partnerâ€¦"
      title.setContentHuggingPriority(.required, for: .vertical)
      stack.addArrangedSubview(title)
      stack.addArrangedSubview(stage)
      if active {
        stage.backgroundColor = .black
        let video = session.view(local: false), preview = session.view(local: true)
        for surface in [video, preview] {
          surface.translatesAutoresizingMaskIntoConstraints = false
          stage.addSubview(surface)
        }
        preview.layer.cornerRadius = 10
        preview.clipsToBounds = true
        NSLayoutConstraint.activate([
          video.leadingAnchor.constraint(equalTo: stage.leadingAnchor), video.trailingAnchor.constraint(equalTo: stage.trailingAnchor),
          video.topAnchor.constraint(equalTo: stage.topAnchor), video.bottomAnchor.constraint(equalTo: stage.bottomAnchor),
          preview.trailingAnchor.constraint(equalTo: stage.trailingAnchor, constant: -8),
          preview.topAnchor.constraint(equalTo: stage.topAnchor, constant: 8),
          preview.widthAnchor.constraint(equalToConstant: 80), preview.heightAnchor.constraint(equalToConstant: 100)
        ])
        micButton = button("Mute mic", "mic.fill", "mic")
        cameraButton = button("Turn camera off", "video.fill", "camera")
        flipButton = button("Switch camera", "camera.rotate.fill", "switch-camera")
      } else {
        stage.backgroundColor = .clear
        let icon = UIImageView(image: UIImage(systemName: "video.fill"))
        icon.contentMode = .scaleAspectFit
        icon.tintColor = .white
        icon.translatesAutoresizingMaskIntoConstraints = false
        stage.addSubview(icon)
        NSLayoutConstraint.activate([icon.centerXAnchor.constraint(equalTo: stage.centerXAnchor),
          icon.centerYAnchor.constraint(equalTo: stage.centerYAnchor), icon.widthAnchor.constraint(equalToConstant: 56),
          icon.heightAnchor.constraint(equalToConstant: 56)])
        if !UIAccessibility.isReduceMotionEnabled {
          UIView.animate(withDuration: 0.75, delay: 0, options: [.autoreverse,.repeat,.allowUserInteraction]) { icon.alpha = 0.45 }
        }
        if incoming { button("Accept call", "phone.fill", "accept", color: .systemGreen) }
      }
      button(active ? "End video" : incoming ? "Decline call" : "Cancel call",
             "phone.down.fill", "end-video", color: .systemRed)
      let bar = UIView()
      stack.addArrangedSubview(bar)
      controls.translatesAutoresizingMaskIntoConstraints = false
      bar.addSubview(controls)
      NSLayoutConstraint.activate([controls.centerXAnchor.constraint(equalTo: bar.centerXAnchor),
        controls.topAnchor.constraint(equalTo: bar.topAnchor), controls.bottomAnchor.constraint(equalTo: bar.bottomAnchor)])
    }
    let busy = state["pending"] as? Bool == true, on = state["camera"] as? Bool == true
    let audible = state["mic"] as? Bool == true
    setIcon(micButton, audible ? "mic.fill" : "mic.slash.fill", audible ? "Mute mic" : "Unmute mic")
    setIcon(cameraButton, on ? "video.fill" : "video.slash.fill", on ? "Turn camera off" : "Turn camera on")
    micButton?.isEnabled = !busy
    cameraButton?.isEnabled = !busy
    flipButton?.isEnabled = on && !busy && session.canFlip
  }
  func presentationControllerDidDismiss(_ presentationController:UIPresentationController){action?(callID,"end-video")}
}

final class FieldCatchScene: AppScene {
  override func makeHostExtension() -> NativeHostExtension? { RtcSession() }
}

extension RtcSession: NativeHostExtension, FieldArSharing {
  func configureControlFactory(_ factory: PluginControlFactory) -> PluginControlFactory {
    if factory is FieldArPlugin { return FieldArPlugin(sharing: self) }
    return factory
  }
  func share(_ frame: UIImage, from mount: CatchArView) {
    sharingMount = mount
    sendArFrame(frame)
  }
  func stopSharing(from mount: CatchArView) {
    guard sharingMount === mount else { return }
    sharingMount = nil
    stopArShare()
  }
  func videoView() -> UIView { arSpectatorView() }
  func detach(_ view: UIView) { detachArSpectator(view) }
  func handle(_ effect: Object, presenter: UIViewController?, send: @escaping (Object) -> Void) {
    self.presenter = presenter
    handle(effect, send: send)
  }
}
