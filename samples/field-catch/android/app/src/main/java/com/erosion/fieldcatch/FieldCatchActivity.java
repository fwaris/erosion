package com.erosion.fieldcatch;

import dev.erosion.host.ErosionActivity;

import android.Manifest;
import android.content.pm.PackageManager;
import android.hardware.*;
import android.view.View;
import android.widget.FrameLayout;
import org.json.*;
import org.webrtc.*;
import org.webrtc.audio.JavaAudioDeviceModule;
import java.io.*;
import java.net.*;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;

public final class FieldCatchActivity extends ErosionActivity implements SensorEventListener {
    private final ExecutorService net=Executors.newSingleThreadExecutor();
    private long generation,owner;
    private PeerConnectionFactory factory;
    private EglBase egl;
    private PeerConnection pc;
    private DataChannel channel;
    private VideoTrack remote,local;
    private VideoTrack arShareTrack;
    private VideoSource arShareSource;
    private SurfaceViewRenderer arSpectator;
    private AudioTrack audio;
    private AudioSource mic;
    private JavaAudioDeviceModule audioDevice;
    private volatile Object micAttempt;
    private VideoSource video;
    private CameraVideoCapturer capture;
    private SurfaceTextureHelper texture;
    private SurfaceViewRenderer renderer,preview;
    private FieldCallDialog callDialog;
    private boolean capturing;
    private long mediaRevision;
    private RtpSender audioSender,videoSender;
    private final List<IceCandidate> pending=new ArrayList<>();
    private boolean wantMic,wantCamera,remoteSet;
    private long permissionSession=-1;
    private SensorManager sensors;
    private final float[] tiltMatrix = new float[9], tiltAngles = new float[3];
    private long lastTiltSample, lastTiltDelivery;
    private double filteredRoll, filteredPitch;
    private boolean tiltListening;

    private JSONObject config() throws Exception {
        try(InputStream stream=getAssets().open("field-catch.json")){return new JSONObject(read(stream));}
    }
    private static String read(InputStream in) throws IOException {
        try(BufferedReader r=new BufferedReader(new InputStreamReader(in,StandardCharsets.UTF_8))){
            StringBuilder result=new StringBuilder();String s;
            while((s=r.readLine())!=null)result.append(s);
            return result.toString();
        }
    }
    private void report(long g,JSONObject message){
        getWindow().getDecorView().post(()->{if(g==generation) dispatch(owner,obj("kind","rtc","generation",g,"message",message));});
    }
    private void error(long g,String msg){report(g,obj("kind","error","message",msg));}
    private void request(long g,JSONObject cmd){
        net.execute(()->{
            HttpURLConnection c=null;
            try{
                JSONObject cfg=config();boolean auth="auth".equals(cmd.optString("op"));
                String project=cfg.optString("projectId"),key=cfg.optString("webApiKey"),name=auth?"auth":cmd.getString("name");
                String dev=cfg.optString("localEndpoint");
                boolean spark=dev.isEmpty()&&!cfg.optString("databaseUrl").isEmpty();
                if(dev.isEmpty()&&(key.isEmpty()||(!spark&&project.isEmpty())))throw new IOException("Configure Firebase or the local signaling endpoint first.");
                String url=!dev.isEmpty()?dev+"/"+name:auth?"https://identitytoolkit.googleapis.com/v1/accounts:signUp?key="+key:
                    "https://"+cfg.optString("region","us-central1")+"-"+project+".cloudfunctions.net/"+name;
                c=(HttpURLConnection)new URL(url).openConnection();c.setRequestMethod("POST");c.setConnectTimeout(10000);c.setReadTimeout(15000);
                c.setRequestProperty("Content-Type","application/json");c.setDoOutput(true);
                if(!auth)c.setRequestProperty("Authorization","Bearer "+cmd.getString("token"));
                JSONObject body=auth?obj("returnSecureToken",true):obj("data",cmd.getJSONObject("data"));
                try(OutputStream out=c.getOutputStream()){out.write(body.toString().getBytes(StandardCharsets.UTF_8));}
                int status=c.getResponseCode();if(status/100!=2)throw new IOException(name+" failed ("+status+")");
                JSONObject res=new JSONObject(read(c.getInputStream()));
                JSONObject result=auth?obj("token",res.getString("idToken")):res.getJSONObject("result");
                if(auth&&spark){result.put("uid",res.getString("localId"));name="spark_auth";}
                result.put("kind",name);
                report(g,result);
            }catch(Exception ex){report(g,obj("kind","broker_error","message","Field server request failed."));}finally{if(c!=null)c.disconnect();}
        });
    }
    private void database(long generation, JSONObject command) {
        net.execute(() -> {
            HttpURLConnection connection = null;
            try {
                URL base = new URL(config().getString("databaseUrl"));
                String host = base.getHost();
                if (!"https".equals(base.getProtocol())
                        || !(host.endsWith(".firebaseio.com") || host.endsWith(".firebasedatabase.app"))) {
                    throw new IOException("Invalid Firebase Realtime Database URL.");
                }
                String path = command.getString("path");
                String token = java.net.URLEncoder.encode(command.getString("token"), "UTF-8");
                URL url = new URL("https", host, "/" + path + ".json?auth=" + token);
                connection = (HttpURLConnection) url.openConnection();
                connection.setInstanceFollowRedirects(false);
                connection.setConnectTimeout(10000);
                connection.setReadTimeout(15000);
                String method = command.getString("method");
                connection.setRequestMethod(method);
                if ("PUT".equals(method)) {
                    connection.setDoOutput(true);
                    connection.setRequestProperty("Content-Type", "application/json");
                    Object body = command.get("body");
                    String json = body instanceof String ? JSONObject.quote((String) body) : body.toString();
                    try (OutputStream out = connection.getOutputStream()) {
                        out.write(json.getBytes(StandardCharsets.UTF_8));
                    }
                }
                int status = connection.getResponseCode();
                Object body = status / 100 == 2
                    ? new org.json.JSONTokener(read(connection.getInputStream())).nextValue()
                    : JSONObject.NULL;
                report(generation, obj("kind", "database", "reply", command.getString("reply"),
                    "status", status, "body", body));
            } catch (Exception ex) {
                // URL errors can contain the authentication token in the query.
                report(generation, obj("kind","broker_error","message","Could not reach the Field database."));
            } finally {
                if (connection != null) connection.disconnect();
            }
        });
    }

    @Override protected void rtcEffect(long route,JSONObject effect){
        if("tilt".equals(effect.optString("kind"))){tilt(effect.optBoolean("enabled"));return;}
        long g=effect.optLong("generation");JSONObject cmd=effect.optJSONObject("command");
        try{
            String op=cmd.getString("op");
            if(op.equals("bind_field")){generation=g;owner=route;return;}
            if(op.equals("auth")){closeRtc();generation=g;owner=route;request(g,cmd);return;}
            if(g!=generation)return;
            switch(op){
                case "http":request(g,cmd);break;
                case "database":database(g,cmd);break;
                case "open":open(cmd,g);break;
                case "offer":pc.createOffer(new HandlerSdp(),new MediaConstraints());break;
                case "signal":signal(cmd);break;
                case "send":if(channel!=null&&channel.state()==DataChannel.State.OPEN)channel.send(new DataChannel.Buffer(ByteBuffer.wrap(cmd.getString("body").getBytes(StandardCharsets.UTF_8)),false));break;
                case "call_panel":panel(cmd);break;
                case "flip_camera":mediaRevision=cmd.optLong("revision");flipCamera();break;
                case "media":
                    mediaRevision=cmd.optLong("revision");
                    try{media(cmd);}catch(Exception ex){cameraFailed();}
                    break;
                case "close":closeRtc();break;
            }
        }catch(Exception ex){error(g,ex.getMessage());}
    }
    private void open(JSONObject cmd,long g) throws Exception{
        if(factory==null){
            PeerConnectionFactory.initialize(PeerConnectionFactory.InitializationOptions.builder(getApplicationContext()).createInitializationOptions());
            egl=EglBase.create();
            audioDevice=JavaAudioDeviceModule.builder(getApplicationContext())
                .setAudioRecordErrorCallback(new JavaAudioDeviceModule.AudioRecordErrorCallback() {
                    public void onWebRtcAudioRecordInitError(String error) { microphoneFailed(); }
                    public void onWebRtcAudioRecordStartError(JavaAudioDeviceModule.AudioRecordStartErrorCode code, String error) { microphoneFailed(); }
                    public void onWebRtcAudioRecordError(String error) { microphoneFailed(); }
                }).createAudioDeviceModule();
            // WebRTC can initialize its send stream while negotiating a muted call.
            // Leave the hardware closed until the player has explicitly unmuted.
            audioDevice.setAudioRecordEnabled(false);
            factory=PeerConnectionFactory.builder().setAudioDeviceModule(audioDevice).setVideoEncoderFactory(new DefaultVideoEncoderFactory(egl.getEglBaseContext(),true,true))
                .setVideoDecoderFactory(new DefaultVideoDecoderFactory(egl.getEglBaseContext())).createPeerConnectionFactory();
        }
        List<PeerConnection.IceServer> servers=new ArrayList<>();JSONArray list=cmd.getJSONArray("servers");
        for(int i=0;i<list.length();i++){
            JSONObject s=list.getJSONObject(i);JSONArray urls=s.optJSONArray("urls");if(urls==null)urls=new JSONArray().put(s.getString("urls"));
            for(int j=0;j<urls.length();j++)servers.add(PeerConnection.IceServer.builder(urls.getString(j)).setUsername(s.optString("username")).setPassword(s.optString("credential")).createIceServer());
        }
        PeerConnection.RTCConfiguration cfg=new PeerConnection.RTCConfiguration(servers);
        cfg.sdpSemantics=PeerConnection.SdpSemantics.UNIFIED_PLAN;
        pc=factory.createPeerConnection(cfg,new PeerConnection.Observer(){
            public void onIceCandidate(IceCandidate c){report(g,obj("kind","local","type","candidate","body",obj("mid",c.sdpMid,"index",c.sdpMLineIndex,"sdp",c.sdp).toString()));}
            public void onDataChannel(DataChannel c){runOnUiThread(()->{if(g==generation)bind(c,g);});}
            public void onAddTrack(RtpReceiver r,MediaStream[] streams){MediaStreamTrack track=r.track();if(track instanceof VideoTrack)runOnUiThread(()->{if(g==generation){attachRemote((VideoTrack)track);}});}
            public void onIceConnectionChange(PeerConnection.IceConnectionState s){if(s==PeerConnection.IceConnectionState.FAILED)error(g,"Direct connection failed. Try another Wi-Fi or cellular network.");}
            public void onSignalingChange(PeerConnection.SignalingState s){} public void onIceConnectionReceivingChange(boolean b){}
            public void onIceGatheringChange(PeerConnection.IceGatheringState s){} public void onIceCandidatesRemoved(IceCandidate[] cs){}
            public void onAddStream(MediaStream s){} public void onRemoveStream(MediaStream s){} public void onRenegotiationNeeded(){}
        });
        if(pc==null)throw new IOException("Could not create peer connection.");
        pc.setAudioRecording(false);
        if(cmd.optBoolean("host")){
            audioSender=pc.addTransceiver(MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO).getSender();
            videoSender=pc.addTransceiver(MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO).getSender();
            bind(pc.createDataChannel("field-catch",new DataChannel.Init()),g);
        }
        report(g,obj("kind","opened"));
    }
    private void bind(DataChannel c,long g){
        channel=c;c.registerObserver(new DataChannel.Observer(){
            public void onBufferedAmountChange(long amount){}
            public void onStateChange(){if(c.state()==DataChannel.State.OPEN)report(g,obj("kind","connected"));else if(c.state()==DataChannel.State.CLOSED)error(g,"Partner disconnected.");}
            public void onMessage(DataChannel.Buffer b){if(b.binary||b.data.remaining()>16384)return;byte[] bytes=new byte[b.data.remaining()];b.data.get(bytes);
                // Keep peer JSON opaque across the platform bridge. JSONObject
                // rounds unsigned 64-bit integers that do not fit a Java long.
                report(g,obj("kind","data_json","body",new String(bytes,StandardCharsets.UTF_8)));}
        });if(c.state()==DataChannel.State.OPEN)report(g,obj("kind","connected"));
    }
    private class HandlerSdp implements SdpObserver {
        private final long session = generation;
        public void onCreateSuccess(SessionDescription s){
            final long g=session;runOnUiThread(()->{if(g!=generation||pc==null)return;
                pc.setLocalDescription(new HandlerSdp(){public void onSetSuccess(){report(g,obj("kind","local","type",s.type.canonicalForm(),"body",s.description));}},s);
            });
        }
        public void onSetSuccess(){} public void onCreateFailure(String s){error(session,"Could not create session description.");}
        public void onSetFailure(String s){error(session,"Could not apply session description.");}
    }
    private void signal(JSONObject cmd)throws JSONException{
        String type=cmd.getString("type"),body=cmd.getString("body");long g=generation;
        if(type.equals("candidate")){JSONObject j=new JSONObject(body);IceCandidate c=new IceCandidate(j.optString("mid"),j.getInt("index"),j.getString("sdp"));if(remoteSet)pc.addIceCandidate(c);else pending.add(c);return;}
        pc.setRemoteDescription(new HandlerSdp(){public void onSetSuccess(){runOnUiThread(()->{
            if(g!=generation||pc==null)return;remoteSet=true;for(IceCandidate c:pending)pc.addIceCandidate(c);pending.clear();
            if(type.equals("offer")){
                for(RtpTransceiver transceiver:pc.getTransceivers()){
                    if(!transceiver.setDirection(RtpTransceiver.RtpTransceiverDirection.SEND_RECV)){
                        error(g,"Cannot negotiate two-way media.");return;
                    }
                    if(transceiver.getMediaType()==MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO)videoSender=transceiver.getSender();
                    if(transceiver.getMediaType()==MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO)audioSender=transceiver.getSender();
                }
                pc.createAnswer(new HandlerSdp(),new MediaConstraints());
            }
        });}},new SessionDescription(SessionDescription.Type.fromCanonicalForm(type),body));
    }
    private void media(JSONObject cmd)throws Exception{
        wantMic=cmd.optBoolean("mic");wantCamera=cmd.optBoolean("camera");List<String> need=new ArrayList<>();
        if (!wantMic) applyMicrophone();
        if(wantCamera&&checkSelfPermission(Manifest.permission.CAMERA)!=PackageManager.PERMISSION_GRANTED)need.add(Manifest.permission.CAMERA);
        if(wantMic&&checkSelfPermission(Manifest.permission.RECORD_AUDIO)!=PackageManager.PERMISSION_GRANTED)need.add(Manifest.permission.RECORD_AUDIO);
        if(!need.isEmpty()){permissionSession=generation;requestPermissions(need.toArray(new String[0]),2105);}else applyMedia();
    }
    @Override public void onRequestPermissionsResult(int code,String[] names,int[] grants){
        super.onRequestPermissionsResult(code,names,grants);
        if (code == AR_CAMERA_PERMISSION) {
            cameraPromptOpen = false;
            java.util.List<CatchArView> waiters = new java.util.ArrayList<>(cameraWaiters);
            cameraWaiters.clear();
            for (CatchArView mount : waiters) mount.permissionResult(grants.length > 0 && grants[0] == PackageManager.PERMISSION_GRANTED);
            return;
        }
        if(code!=2105||generation!=permissionSession||pc==null)return;
        wantMic &= checkSelfPermission(Manifest.permission.RECORD_AUDIO)==PackageManager.PERMISSION_GRANTED;
        wantCamera &= checkSelfPermission(Manifest.permission.CAMERA)==PackageManager.PERMISSION_GRANTED;
        try{applyMedia();}catch(Exception e){cameraFailed();}
    }
    private void applyMicrophone() {
        if (pc == null || wantMic == (micAttempt != null)) return;
        if (!wantMic) {
            micAttempt = null;
            audio.setEnabled(false);
            pc.setAudioRecording(false);
            audioDevice.setAudioRecordEnabled(false);
            audioSender.setTrack(null, false);
            return;
        }
        if (audio == null) {
            mic = factory.createAudioSource(new MediaConstraints());
            audio = factory.createAudioTrack("mic", mic);
        }
        if (audioSender == null || !audioSender.setTrack(audio, false)) {
            wantMic = false;
            return;
        }
        micAttempt = new Object();
        audio.setEnabled(true);
        // Start the WebRTC stream before letting its audio thread open AudioRecord.
        pc.setAudioRecording(true);
        audioDevice.setAudioRecordEnabled(true);
    }
    private void microphoneFailed() {
        Object attempt = micAttempt;
        if (attempt == null) return;
        getWindow().getDecorView().post(() -> {
            if (attempt != micAttempt) return;
            wantMic = false;
            applyMicrophone();
            report(generation,obj("kind","media","revision",mediaRevision,"mic",false,"camera",wantCamera,
                    "message","Microphone unavailable. Check microphone access and tap Unmute mic to retry."));
        });
    }
    private void applyMedia()throws Exception{
        applyMicrophone();
        if(wantCamera && capture==null){
            Camera2Enumerator cameras=new Camera2Enumerator(this);String[] names=cameras.getDeviceNames();
            if(names.length==0)wantCamera=false;
            else{String selected=names[0];for(String name:names)if(cameras.isFrontFacing(name)){selected=name;break;}
                capture=cameras.createCapturer(selected,null);video=factory.createVideoSource(false);
                texture=SurfaceTextureHelper.create("FieldCatchCamera",egl.getEglBaseContext());
                capture.initialize(texture,this,video.getCapturerObserver());local=factory.createVideoTrack("camera",video);}
        }
        if(wantCamera && !capturing && capture!=null){capture.startCapture(640,480,24);capturing=true;if(preview!=null)local.addSink(preview);}
        if(!wantCamera){videoSender.setTrack(arShareTrack,false); releaseCamera();}
        if(!videoSender.setTrack(wantCamera?local:arShareTrack,false)){wantCamera=false;releaseCamera();report(generation,obj("kind","media","revision",mediaRevision,"mic",wantMic,"camera",false,"message","Camera could not be attached to the call."));return;}
        report(generation,obj("kind","media","revision",mediaRevision,"mic",wantMic,"camera",wantCamera));
    }
    private static final int AR_CAMERA_PERMISSION = 2106;
    private final java.util.Set<CatchArView> cameraWaiters = new java.util.HashSet<>();
    private boolean cameraPromptOpen;
    private CatchArView sharingMount;
    private final FieldArPlugin.Services arServices = new FieldArPlugin.Services() {
        public void requestCamera(CatchArView mount) {
            cameraWaiters.add(mount);
            if (cameraPromptOpen) return;
            cameraPromptOpen = true;
            requestPermissions(new String[]{Manifest.permission.CAMERA}, AR_CAMERA_PERMISSION);
        }
        public void frame(CatchArView mount, android.graphics.Bitmap bitmap) {
            sharingMount = mount;
            VideoFrame video = new VideoFrame(asVideoBuffer(bitmap), 0, System.nanoTime());
            try { sendArFrame(video); } finally { video.release(); }
        }
        public void stopSharing(CatchArView mount) {
            if (sharingMount != mount) return;
            sharingMount = null;
            stopArShare();
        }
        public void disposed(CatchArView mount) {
            cameraWaiters.remove(mount);
            stopSharing(mount);
        }
    };
    @Override protected dev.erosion.host.PluginControls.Factory configureControlFactory(dev.erosion.host.PluginControls.Factory factory) {
        return factory instanceof FieldArPlugin ? new FieldArPlugin(arServices) : super.configureControlFactory(factory);
    }
    private static org.webrtc.NV21Buffer asVideoBuffer(android.graphics.Bitmap frame) {
        int width = frame.getWidth(), height = frame.getHeight(), area = width * height;
        int[] pixels = new int[area];
        frame.getPixels(pixels, 0, width, 0, 0, width, height);
        byte[] yuv = new byte[area * 3 / 2];
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                int i = y * width + x, pixel = pixels[i];
                int r = pixel >> 16 & 255, g = pixel >> 8 & 255, b = pixel & 255;
                yuv[i] = (byte)(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16);
                if ((x & 1) == 0 && (y & 1) == 0) {
                    int uv = area + y / 2 * width + x;
                    yuv[uv] = (byte)(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128);
                    yuv[uv + 1] = (byte)(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128);
                }
            }
        }
        return new org.webrtc.NV21Buffer(yuv, width, height, null);
    }
    void callAction(long id,String action){report(generation,obj("kind","call_panel","id",id,"action",action));}
    boolean canFlip(){
        Camera2Enumerator cameras=new Camera2Enumerator(this);boolean front=false,back=false;
        for(String n:cameras.getDeviceNames()){front|=cameras.isFrontFacing(n);back|=cameras.isBackFacing(n);}
        return front&&back;
    }
    private void flipCamera(){
        final long g=generation;final CameraVideoCapturer current=capture;
        if(current==null){report(g,obj("kind","media","revision",mediaRevision,"mic",wantMic,"camera",false));return;}
        current.switchCamera(new CameraVideoCapturer.CameraSwitchHandler(){
            public void onCameraSwitchDone(boolean front){done(null);}
            public void onCameraSwitchError(String msg){done("Camera switch unavailable.");}
            private void done(String msg){runOnUiThread(()->{if(generation==g&&capture==current)report(g,obj("kind","media","revision",mediaRevision,"mic",wantMic,"camera",wantCamera,"message",msg));});}
        });
    }
    private void cameraFailed(){
        wantCamera=false;if(videoSender!=null)videoSender.setTrack(null,false);releaseCamera();
        report(generation,obj("kind","media","revision",mediaRevision,"mic",wantMic,"camera",false,"message","Camera unavailable. You can still watch your partner."));
    }
    private void releaseCamera(){
        if(capture!=null){try{if(capturing)capture.stopCapture();}catch(InterruptedException e){Thread.currentThread().interrupt();}capture.dispose();capture=null;}
        capturing=false;
        if(local!=null){if(preview!=null)local.removeSink(preview);local.dispose();local=null;}
        if(video!=null){video.dispose();video=null;}if(texture!=null){texture.dispose();texture=null;}
    }
    private void hidePanel(){
        if(callDialog!=null){callDialog.dismiss();callDialog=null;}
        if(renderer!=null){if(remote!=null)remote.removeSink(renderer);renderer.release();renderer=null;}
        if(preview!=null){if(local!=null)local.removeSink(preview);preview.release();preview=null;}
    }
    private void panel(JSONObject state){
        String phase=state.optString("phase");
        if(callDialog!=null&&callDialog.callId==state.optLong("id")&&callDialog.phase.equals(phase)){callDialog.update(state);return;}
        hidePanel();
        if(!phase.equals("idle")&&!isFinishing()){callDialog=new FieldCallDialog(this,state);callDialog.show();}
    }
    private void attachRemote(VideoTrack track) {
        if (remote == track) return;
        if (remote != null) {
            if (renderer != null) remote.removeSink(renderer);
            if (arSpectator != null) remote.removeSink(arSpectator);
        }
        remote = track;
        if (renderer != null) track.addSink(renderer);
        if (arSpectator != null) track.addSink(arSpectator);
    }
    @Override protected View inlineRtcView(boolean local) {
        if (local) return rtcView(true);
        SurfaceViewRenderer view = new SurfaceViewRenderer(this) {
            @Override protected void onAttachedToWindow() {
                super.onAttachedToWindow();
                init(egl.getEglBaseContext(), null);
                arSpectator = this;
                if (remote != null) remote.addSink(this);
            }
            @Override protected void onDetachedFromWindow() {
                if (remote != null) remote.removeSink(this);
                if (arSpectator == this) arSpectator = null;
                release();
                super.onDetachedFromWindow();
            }
        };
        view.setContentDescription("Catcher’s AR view");
        return view;
    }
    void sendArFrame(VideoFrame frame) {
        if (generation < 0 || videoSender == null || wantCamera) return;
        if (arShareTrack == null) {
            arShareSource = factory.createVideoSource(true);
            arShareTrack = factory.createVideoTrack("field-catch-ar", arShareSource);
            arShareSource.getCapturerObserver().onCapturerStarted(true);
            if (!videoSender.setTrack(arShareTrack, false)) {
                stopArShare();
                return;
            }
            report(generation, obj("kind", "ar_stream_started"));
        }
        arShareSource.getCapturerObserver().onFrameCaptured(frame);
    }
    void stopArShare() {
        if (arShareTrack == null) return;
        if (videoSender != null && !wantCamera) videoSender.setTrack(null, false);
        arShareTrack.dispose();
        arShareSource.getCapturerObserver().onCapturerStopped();
        arShareSource.dispose();
        arShareTrack = null;
        arShareSource = null;
    }
    @Override protected View rtcView(boolean self){
        SurfaceViewRenderer v=new SurfaceViewRenderer(this);v.init(egl.getEglBaseContext(),null);
        if(self){preview=v;v.setZOrderMediaOverlay(true);if(local!=null)local.addSink(v);}
        else{renderer=v;if(remote!=null)remote.addSink(v);}
        return v;
    }
    private void tilt(boolean enabled){
        if(sensors==null)sensors=(SensorManager)getSystemService(SENSOR_SERVICE);sensors.unregisterListener(this);
        lastTiltSample = lastTiltDelivery = 0;
        tiltListening = false;
        if (enabled) {
            Sensor sensor = sensors.getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR);
            if (sensor != null) tiltListening = sensors.registerListener(this, sensor, SensorManager.SENSOR_DELAY_GAME);
        }
    }
    public void onAccuracyChanged(Sensor s,int acc){}
    public void onSensorChanged(SensorEvent e) {
        if (!tiltListening || e.timestamp <= lastTiltSample) return;
        SensorManager.getRotationMatrixFromVector(tiltMatrix, e.values);
        SensorManager.getOrientation(tiltMatrix, tiltAngles);
        double roll = tiltAngles[2], pitch = -tiltAngles[1];
        if (lastTiltSample == 0) {
            filteredRoll = roll;
            filteredPitch = pitch;
        } else {
            // A 55 ms time constant gives the same response across sensor sampling rates.
            double weight = -Math.expm1(-(e.timestamp - lastTiltSample) / 55_000_000.0);
            double delta = roll - filteredRoll;
            filteredRoll += weight * Math.atan2(Math.sin(delta), Math.cos(delta));
            filteredPitch += weight * (pitch - filteredPitch);
        }
        lastTiltSample = e.timestamp;
        if (lastTiltDelivery != 0 && e.timestamp - lastTiltDelivery < 33_333_333L) return;
        lastTiltDelivery = e.timestamp;
        dispatch(owner, obj("kind", "tilt", "roll", filteredRoll, "pitch", filteredPitch));
    }
    @Override protected void closeRtc(){
        micAttempt=null;
        if(audioDevice!=null)audioDevice.setAudioRecordEnabled(false);
        stopArShare();
        if(remote!=null&&arSpectator!=null)remote.removeSink(arSpectator);
        generation=-1;hidePanel();capturing=false;tilt(false);if(remote!=null&&renderer!=null)remote.removeSink(renderer);remote=null;
        if(renderer!=null){renderer.release();renderer=null;}
        if(capture!=null){try{capture.stopCapture();}catch(InterruptedException e){Thread.currentThread().interrupt();}capture.dispose();capture=null;}
        if(channel!=null){channel.unregisterObserver();channel.close();channel.dispose();channel=null;}
        if(pc!=null){pc.setAudioRecording(false);pc.close();pc.dispose();pc=null;}
        audioSender=null;videoSender=null;
        if(local!=null){local.dispose();local=null;}if(video!=null){video.dispose();video=null;}
        if(texture!=null){texture.dispose();texture=null;}if(audio!=null){audio.dispose();audio=null;}if(mic!=null){mic.dispose();mic=null;}
        pending.clear();remoteSet=false;wantMic=false;wantCamera=false;
    }
    @Override protected void onDestroy(){closeRtc();net.shutdownNow();if(factory!=null)factory.dispose();if(audioDevice!=null)audioDevice.release();if(egl!=null)egl.release();super.onDestroy();}
}
