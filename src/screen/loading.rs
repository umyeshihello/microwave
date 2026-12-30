use iced::{
    widget::{container, text},
    Element, Length,
};

use super::{error::Error, ready::Ready};
use crate::{
    microphone::{self, Microphone},
    poller::Connection,
    State,
};

#[derive(Debug, Clone)]
pub enum Message {
    Ready(Connection),
}

pub fn update(message: Message) -> State {
    let Message::Ready(connection) = message;

    let mics = match microphone::active() {
        Ok(mics) => mics,
        Err(error) => {
            return State::Error(Error {
                error: error.to_string(),
            })
        }
    };

    match preferred(&mics, connection.microphone_id.as_deref()) {
        Some(mic) => State::Ready(Box::new(Ready::new(connection, mic.clone(), &mics))),
        None => State::Error(Error {
            error: "No microphones found".to_string(),
        }),
    }
}

/// The headset's own microphone if it can be identified, otherwise the default.
fn preferred<'a>(mics: &'a [Microphone], headset_mic: Option<&str>) -> Option<&'a Microphone> {
    let by_id = |id: &str| mics.iter().find(|mic| mic.info.id.eq_ignore_ascii_case(id));

    headset_mic
        .and_then(by_id)
        // What the Oculus runtime calls it
        .or_else(|| {
            mics.iter()
                .find(|mic| mic.info.name.contains("Headset Microphone"))
        })
        .or_else(|| microphone::default_id().ok().and_then(|id| by_id(&id)))
        .or(mics.first())
}

pub fn view() -> Element<'static, Message> {
    container(text("Loading...")).center(Length::Fill).into()
}
