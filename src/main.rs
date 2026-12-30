#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod audio;
mod binding;
mod input;
mod microphone;
mod poller;
mod screen;

use std::time::Duration;

use iced::{
    window::{icon, Settings},
    Element, Subscription, Theme,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

use poller::Event;
use screen::{
    error::{self, Error},
    loading,
    ready::{self, Ready},
};

struct Microwave {
    state: State,
}

enum State {
    Loading,
    Ready(Box<Ready>),
    Error(Error),
}

#[derive(Debug, Clone)]
enum Message {
    Errored(String),
    Loading(loading::Message),
    Ready(ready::Message),
    Error(error::Message),
}

fn main() -> iced::Result {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
    }

    let result = iced::application(Microwave::new, Microwave::update, Microwave::view)
        .title("Microwave")
        .theme(Microwave::theme)
        .subscription(Microwave::subscription)
        .window(Settings {
            size: (450.0, 600.0).into(),
            icon: icon::from_file_data(include_bytes!("../res/microwave.png"), None).ok(),
            ..Default::default()
        })
        .run();

    unsafe {
        CoUninitialize();
    }

    result
}

impl Microwave {
    fn new() -> Self {
        Self {
            state: State::Loading,
        }
    }

    fn theme(&self) -> Theme {
        Theme::Light
    }

    fn subscription(&self) -> Subscription<Message> {
        // Leaving this out drops the poller, which disconnects from the headset
        let poller = || {
            Subscription::run(poller::poll).map(|event| match event {
                Event::Ready(connection) => Message::Loading(loading::Message::Ready(connection)),
                Event::Controller(event) => Message::Ready(ready::Message::Controller(event)),
                Event::Error(error) => Message::Errored(error.to_string()),
            })
        };

        match &self.state {
            State::Loading => poller(),
            State::Ready(_) => Subscription::batch([
                poller(),
                iced::time::every(Duration::from_secs(1))
                    .map(|_| Message::Ready(ready::Message::Refresh)),
            ]),
            State::Error(_) => Subscription::none(),
        }
    }

    fn update(&mut self, message: Message) {
        let update = match message {
            Message::Errored(message) => Some(State::Error(Error { error: message })),
            Message::Loading(message) => {
                let State::Loading = self.state else { return };

                Some(loading::update(message))
            }
            Message::Ready(message) => {
                let State::Ready(ready) = &mut self.state else {
                    return;
                };

                ready.update(message);

                None
            }
            Message::Error(message) => {
                let State::Error(error) = &mut self.state else {
                    return;
                };

                Some(error.update(message))
            }
        };

        if let Some(state) = update {
            self.state = state;
        };
    }

    fn view(&self) -> Element<'_, Message> {
        match &self.state {
            State::Loading => loading::view().map(Message::Loading),
            State::Ready(ready) => ready.view().map(Message::Ready),
            State::Error(error) => error.view().map(Message::Error),
        }
    }
}
