use iced::{
    futures::{channel::mpsc, SinkExt, Stream, StreamExt},
    stream,
};

use crate::{
    binding::{Binding, Change},
    input::{self, InputError, Runtime},
};

#[derive(Debug, Clone)]
pub enum Event {
    Ready(Connection),
    Controller(ControllerEvent),
    Error(InputError),
}

#[derive(Debug, Clone)]
pub struct Connection {
    pub headset: String,
    /// Windows audio endpoint ID of the headset's microphone, if known.
    pub microphone_id: Option<String>,
    pub binding: String,
    pub poller: mpsc::Sender<Message>,
}

#[derive(Debug, Clone)]
pub enum ControllerEvent {
    Pressed,
    Released,
    BindingUpdate(String),
    BindingSet(String),
}

pub enum Message {
    SettingBind,
}

/// Connects to a headset and reports input until it fails. Dropping the stream
/// closes the connection.
pub fn poll() -> impl Stream<Item = Event> {
    stream::channel(64, async move |mut output: mpsc::Sender<Event>| {
        // `run` has disconnected by the time the error is shown, so retrying
        // starts from scratch
        if let Err(error) = run(&mut output).await {
            let _ = output.send(Event::Error(error)).await;
        }
    })
}

async fn run(output: &mut mpsc::Sender<Event>) -> input::Result<()> {
    let mut runtime = input::connect()?;
    let mut binding = Binding::default();
    let (sender, mut receiver) = mpsc::channel(64);

    let connection = Connection {
        headset: runtime.headset(),
        microphone_id: runtime.microphone_id(),
        binding: describe(&binding, runtime.as_ref()),
        poller: sender,
    };
    let _ = output.send(Event::Ready(connection)).await;

    let interval = runtime.poll_interval();

    loop {
        let change = tokio::select! {
            message = receiver.next() => match message {
                Some(Message::SettingBind) => binding.record(),
                // The UI is gone
                None => return Ok(()),
            },
            () = tokio::time::sleep(interval) => binding.update(runtime.poll()?),
        };

        let event = match change {
            Some(Change::Pressed) => ControllerEvent::Pressed,
            Some(Change::Released) => ControllerEvent::Released,
            Some(Change::Updated) => {
                ControllerEvent::BindingUpdate(describe(&binding, runtime.as_ref()))
            }
            Some(Change::Set) => ControllerEvent::BindingSet(describe(&binding, runtime.as_ref())),
            None => continue,
        };

        let _ = output.send(Event::Controller(event)).await;
    }
}

fn describe(binding: &Binding, runtime: &dyn Runtime) -> String {
    binding
        .inputs
        .iter()
        .map(|(hand, input)| runtime.input_name(hand, input))
        .collect::<Vec<_>>()
        .join(" + ")
}
