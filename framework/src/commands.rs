//! Attachment-owned native commands. Store Commands in the app adapter state, outside snapshots.
use crate::{
    capabilities::{Fix, Operation, Outcome},
    runtime::{next_capability, Effect},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub trait NativeOperation {
    type Reply;
    fn request(self) -> Operation;
    fn decode(outcome: Outcome) -> Self::Reply;
}

pub struct ReadClipboard;
impl NativeOperation for ReadClipboard {
    type Reply = Result<String, Outcome>;
    fn request(self) -> Operation {
        Operation::ClipboardRead
    }
    fn decode(outcome: Outcome) -> Self::Reply {
        match outcome {
            Outcome::Text { value } => Ok(value),
            other => Err(other),
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Latest,
    Ordered,
}

#[derive(Serialize)]
pub struct Source {
    pub library: &'static str,
    pub method: &'static str,
    pub payload: Value,
}

pub trait NativeSubscription {
    type Item: DeserializeOwned;
    type Error: DeserializeOwned;
    const POLICY: Policy;
    fn source(self) -> Source;
    fn decode_item(payload: Value) -> serde_json::Result<Self::Item> {
        serde_json::from_value(payload)
    }
    fn decode_error(payload: Value) -> serde_json::Result<Self::Error> {
        serde_json::from_value(payload)
    }
}

/// Continuous fixes from the host location provider. Declare the location capability in the app.
pub struct WatchLocation;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationError {
    Denied,
    Busy,
    Canceled,
    #[serde(other)]
    Failed,
}
impl NativeSubscription for WatchLocation {
    type Item = Fix;
    type Error = LocationError;
    const POLICY: Policy = Policy::Latest;
    fn source(self) -> Source {
        Source {
            library: "erosion.location",
            method: "watch",
            payload: Value::Null,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StreamError<E> {
    Source(E),
    Unavailable,
    InvalidPayload,
    Overflow,
}
#[derive(Clone, Debug, PartialEq)]
pub enum StreamEvent<I, E> {
    Next(I),
    Finished,
    Failed(StreamError<E>),
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Frame {
    Next(Value),
    Finished,
    Failed(Value),
    Overflow,
    Unavailable,
    InvalidPayload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle(u64);

type Mapper<M> = Box<dyn Fn(Frame) -> (M, bool) + Send>;
enum Pending<M> {
    Once(Box<dyn FnOnce(Outcome) -> M + Send>),
    Stream(Mapper<M>),
}
pub struct Commands<M> {
    pending: HashMap<u64, Pending<M>>,
    effects: Vec<Effect>,
}
impl<M> Default for Commands<M> {
    fn default() -> Self {
        Self {
            pending: HashMap::new(),
            effects: Vec::new(),
        }
    }
}
impl<M> Commands<M> {
    pub fn perform<O: NativeOperation>(
        &mut self,
        op: O,
        map: impl FnOnce(O::Reply) -> M + Send + 'static,
    ) -> Handle {
        let id = next_capability();
        self.pending.insert(
            id,
            Pending::Once(Box::new(move |outcome| map(O::decode(outcome)))),
        );
        self.effects.push(Effect::Perform {
            id,
            request: op.request(),
        });
        Handle(id)
    }
    pub fn subscribe<S: NativeSubscription>(
        &mut self,
        source: S,
        map: impl Fn(StreamEvent<S::Item, S::Error>) -> M + Send + 'static,
    ) -> Handle {
        let id = next_capability();
        let mapper = move |frame| {
            use StreamEvent::*;
            let event = match frame {
                Frame::Next(v) => S::decode_item(v)
                    .map(Next)
                    .unwrap_or(Failed(StreamError::InvalidPayload)),
                Frame::Failed(v) => Failed(
                    S::decode_error(v)
                        .map(StreamError::Source)
                        .unwrap_or(StreamError::InvalidPayload),
                ),
                Frame::Finished => Finished,
                Frame::Unavailable => Failed(StreamError::Unavailable),
                Frame::Overflow => Failed(StreamError::Overflow),
                Frame::InvalidPayload => Failed(StreamError::InvalidPayload),
            };
            let terminal = !matches!(event, Next(_));
            (map(event), terminal)
        };
        self.pending.insert(id, Pending::Stream(Box::new(mapper)));
        self.effects.push(Effect::Subscribe {
            id,
            source: source.source(),
            policy: S::POLICY,
        });
        Handle(id)
    }
    pub fn cancel(&mut self, handle: Handle) {
        if self.pending.remove(&handle.0).is_some() {
            self.effects.push(Effect::CancelCommand { id: handle.0 });
        }
    }
    pub(crate) fn receive(&mut self, id: u64, outcome: Outcome) -> Option<M> {
        match self.pending.get(&id)? {
            Pending::Stream(map) => {
                let frame = match outcome {
                    Outcome::Stream { event } => event,
                    _ => Frame::InvalidPayload,
                };
                let (msg, terminal) = map(frame);
                if terminal {
                    self.cancel(Handle(id));
                }
                Some(msg)
            }
            Pending::Once(_) => match self.pending.remove(&id)? {
                Pending::Once(map) => Some(map(outcome)),
                _ => unreachable!(),
            },
        }
    }
    pub(crate) fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Counter;
    impl NativeSubscription for Counter {
        type Item = u32;
        type Error = String;
        const POLICY: Policy = Policy::Ordered;
        fn source(self) -> Source {
            Source {
                library: "test.counter",
                method: "watch",
                payload: Value::Null,
            }
        }
    }
    fn reply(frame: Frame) -> Outcome {
        Outcome::Stream { event: frame }
    }

    #[test]
    fn independent_invocations_retire_once_and_ignore_late_events() {
        let mut commands = Commands::default();
        let a = commands.subscribe(Counter, |event| ("a", event));
        let b = commands.subscribe(Counter, |event| ("b", event));
        assert_ne!(a, b);
        assert_eq!(
            commands.receive(a.0, reply(Frame::Next(json!(1)))),
            Some(("a", StreamEvent::Next(1)))
        );
        commands.cancel(a);
        assert!(commands
            .receive(a.0, reply(Frame::Next(json!(2))))
            .is_none());
        assert_eq!(
            commands.receive(b.0, reply(Frame::Next(json!(3)))),
            Some(("b", StreamEvent::Next(3)))
        );
        assert_eq!(
            commands.receive(b.0, reply(Frame::Finished)),
            Some(("b", StreamEvent::Finished))
        );
        assert!(commands.receive(b.0, reply(Frame::Finished)).is_none());
    }

    #[test]
    fn invalid_payload_overflow_and_source_failures_are_distinct_and_terminal() {
        let mut commands = Commands::default();
        for (frame, error) in [
            (Frame::Next(json!("bad")), StreamError::InvalidPayload),
            (Frame::Failed(json!(3)), StreamError::InvalidPayload),
            (
                Frame::Failed(json!("denied")),
                StreamError::Source("denied".into()),
            ),
            (Frame::Unavailable, StreamError::Unavailable),
            (Frame::Overflow, StreamError::Overflow),
        ] {
            let h = commands.subscribe(Counter, |event| event);
            assert_eq!(
                commands.receive(h.0, reply(frame)),
                Some(StreamEvent::Failed(error))
            );
            assert!(commands
                .receive(h.0, reply(Frame::Next(json!(1))))
                .is_none());
        }
    }

    #[test]
    fn perform_consumes_completion_once_and_old_handles_cannot_cancel_new_calls() {
        let mut old = Commands::default();
        let a = old.perform(ReadClipboard, |result| result.unwrap());
        let mut current = Commands::default();
        let b = current.perform(ReadClipboard, |result| result.unwrap());
        current.cancel(a);
        assert_eq!(
            current.receive(
                b.0,
                Outcome::Text {
                    value: "text".into()
                }
            ),
            Some("text".into())
        );
        assert!(current.receive(b.0, Outcome::Failed).is_none());
    }
}
