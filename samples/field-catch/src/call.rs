use super::*;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub(super) enum Call {
    #[default]
    Idle,
    Outgoing(u64, u64),
    Incoming(u64, u64),
    Active(u64),
}

impl Call {
    fn id(self) -> Option<u64> {
        match self {
            Self::Idle => None,
            Self::Incoming(id, _) | Self::Outgoing(id, _) | Self::Active(id) => Some(id),
        }
    }
    fn phase(self) -> PanelPhase {
        match self {
            Self::Idle => PanelPhase::Idle,
            Self::Outgoing(..) => PanelPhase::Outgoing,
            Self::Incoming(..) => PanelPhase::Incoming,
            Self::Active(_) => PanelPhase::Active,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum CallSignal {
    Invite,
    Accept,
    Decline,
    Cancel,
    End,
}

impl Model {
    pub(super) fn panel(&self) -> (Call, bool, bool, bool) {
        (self.call, self.mic, self.camera, self.media_pending)
    }
    pub(super) fn render_call(&mut self) {
        self.rtc(RtcCommand::CallPanel {
            phase: self.call.phase(),
            id: self.call.id().unwrap_or(0),
            mic: self.mic,
            camera: self.camera,
            pending: self.media_pending,
        });
    }
    fn send_call(&mut self, id: u64, signal: CallSignal) {
        self.data(PeerMessage::Call { id, signal });
    }
    pub(super) fn dismiss_call(&mut self, notify: bool) {
        let previous = std::mem::take(&mut self.call);
        let Some(id) = previous.id() else { return };
        if notify {
            self.send_call(
                id,
                match previous {
                    Call::Incoming(..) => CallSignal::Decline,
                    Call::Outgoing(..) => CallSignal::Cancel,
                    _ => CallSignal::End,
                },
            );
        }
        if matches!(previous, Call::Active(_)) {
            let mic = if self.media_pending {
                self.requested_mic
            } else {
                self.mic
            };
            self.media_pending = true;
            self.media(mic, false);
        }
    }
    fn activate_call(&mut self, id: u64) {
        self.stop_ar_share();
        self.ar = ArMode::Map;
        self.call = Call::Active(id);
        self.media_pending = true;
        self.media(self.mic, true);
    }
    pub(super) fn invite_call(&mut self) {
        if self.call != Call::Idle {
            return;
        }
        if !self.peer_calls {
            self.status = "Update both apps to video call.".into();
            return;
        }
        self.call_serial += 1;
        let id = self.call_serial * 2 + u64::from(self.host);
        self.call = Call::Outgoing(id, self.now + 30_000);
        self.send_call(id, CallSignal::Invite);
    }
    pub(super) fn call_action(&mut self, action: PanelAction) {
        match (action, self.call) {
            (PanelAction::Accept, Call::Incoming(id, deadline)) if self.now < deadline => {
                self.send_call(id, CallSignal::Accept);
                self.activate_call(id);
            }
            (PanelAction::SwitchCamera, Call::Active(_)) if self.camera && !self.media_pending => {
                self.media_pending = true;
                self.media_revision += 1;
                self.rtc(RtcCommand::FlipCamera {
                    revision: self.media_revision,
                });
            }
            (PanelAction::EndVideo, _) => self.dismiss_call(true),
            (PanelAction::Mic, Call::Active(_)) => self.message(Msg::ToggleMic),
            (PanelAction::Camera, Call::Active(_)) => self.message(Msg::ToggleCamera),
            (
                PanelAction::Unknown
                | PanelAction::Accept
                | PanelAction::SwitchCamera
                | PanelAction::Mic
                | PanelAction::Camera,
                _,
            ) => {}
        }
    }
    pub(super) fn call_signal(&mut self, id: u64, signal: CallSignal) {
        if self.room != Room::Playing {
            return;
        }
        match signal {
            CallSignal::Invite if id > self.last_invite && id % 2 != u64::from(self.host) => {
                self.last_invite = id;
                if self.call == Call::Idle
                    || (matches!(self.call, Call::Outgoing(..)) && !self.host)
                {
                    self.dismiss_call(true);
                    self.call = Call::Incoming(id, self.now + 30_000);
                } else {
                    self.send_call(id, CallSignal::Decline);
                }
            }
            CallSignal::Accept if matches!(self.call,Call::Outgoing(n,d) if n==id && self.now<d) => {
                self.activate_call(id)
            }
            CallSignal::Cancel | CallSignal::Decline | CallSignal::End
                if self.call.id() == Some(id) =>
            {
                self.dismiss_call(false)
            }
            _ => {}
        }
    }
    pub(super) fn expire_call(&mut self) {
        if matches!(self.call,Call::Outgoing(_,d)|Call::Incoming(_,d) if self.now>=d) {
            self.dismiss_call(true);
        }
    }
    pub(super) fn panel_event(&mut self, id: u64, action: PanelAction) {
        if self.call.id() == Some(id) {
            self.call_action(action);
        }
    }
}
