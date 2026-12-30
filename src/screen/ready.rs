use iced::{
    alignment::{Horizontal, Vertical},
    color,
    futures::channel::mpsc,
    widget::{button, column, container, pick_list, radio, row, svg, text},
    Element, Length,
};

use crate::{
    audio::Audio,
    microphone::{self, Info, Microphone},
    poller::{self, Connection, ControllerEvent},
};

const MUTED_SVG: &[u8] = include_bytes!("../../res/muted.svg");
const UNMUTED_SVG: &[u8] = include_bytes!("../../res/unmuted.svg");

pub struct Ready {
    poller: mpsc::Sender<poller::Message>,
    headset: String,
    mic: Microphone,
    mics: Vec<Info>,
    mode: MicMode,
    /// Whether the microphone was muted before push to talk took over.
    muted_before: bool,
    binding: String,
    is_setting_binding: bool,
    audio: Audio,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicMode {
    MuteAndUnmute,
    PushToTalk,
}

#[derive(Debug, Clone)]
pub enum Message {
    Controller(ControllerEvent),
    MuteToggle,
    MicMode(MicMode),
    MicSelected(Info),
    MicListOpened,
    SettingControllerBind,
    Refresh,
}

impl Ready {
    pub fn new(connection: Connection, mic: Microphone, mics: &[Microphone]) -> Self {
        Self {
            poller: connection.poller,
            headset: connection.headset,
            muted_before: mic.muted,
            mic,
            mics: infos(mics),
            mode: MicMode::MuteAndUnmute,
            binding: connection.binding,
            is_setting_binding: false,
            audio: Audio::new(),
            error: None,
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Controller(event) => match (event, self.mode) {
                (ControllerEvent::Pressed, MicMode::PushToTalk) => self.set_mute(false, true),
                (ControllerEvent::Released, MicMode::PushToTalk) => self.set_mute(true, true),
                (ControllerEvent::Pressed, MicMode::MuteAndUnmute) => self.toggle_mute(true),
                (ControllerEvent::Released, MicMode::MuteAndUnmute) => {}
                (ControllerEvent::BindingUpdate(binding), _) => {
                    self.binding = binding;
                }
                (ControllerEvent::BindingSet(binding), _) => {
                    self.binding = binding;
                    self.is_setting_binding = false;
                }
            },
            Message::MuteToggle => self.toggle_mute(false),
            Message::MicMode(mode) => {
                if mode != self.mode {
                    self.release_mic();
                    self.mode = mode;
                    self.take_mic();
                }
            }
            Message::MicSelected(choice) => {
                if choice.id == self.mic.info.id {
                    return;
                }

                match find_mic(&choice.id) {
                    Some(mic) => {
                        self.release_mic();
                        self.mic = mic;
                        self.error = None;
                        self.take_mic();
                    }
                    None => self.error = Some(format!("{choice} is no longer available")),
                }
            }
            Message::MicListOpened => {
                if let Ok(mics) = microphone::active() {
                    self.mics = infos(&mics);
                }
            }
            Message::SettingControllerBind => {
                if self.poller.try_send(poller::Message::SettingBind).is_ok() {
                    self.binding = "Press the buttons to use...".to_string();
                    self.is_setting_binding = true;
                }
            }
            Message::Refresh => {
                let _ = self.mic.refresh();
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let header = row![
            text("Microwave").size(24),
            text!("Connected to {}", self.headset)
                .width(Length::Fill)
                .align_x(Horizontal::Right)
                .size(18)
                .color(color!(0x3FC661))
        ]
        .spacing(16)
        .align_y(Vertical::Center);

        let mic_mode = column![
            radio(
                "Mute / Unmute",
                MicMode::MuteAndUnmute,
                Some(self.mode),
                Message::MicMode,
            ),
            radio(
                "Push To Talk",
                MicMode::PushToTalk,
                Some(self.mode),
                Message::MicMode,
            )
        ]
        .spacing(8);

        let mic_toggle = button(
            row![
                text(if self.mic.muted { "Unmute" } else { "Mute" }).width(Length::Fill),
                svg(svg::Handle::from_memory(if self.mic.muted {
                    MUTED_SVG
                } else {
                    UNMUTED_SVG
                }))
                .width(40),
            ]
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding(16)
        .style(button::secondary)
        .on_press_maybe((self.mode == MicMode::MuteAndUnmute).then_some(Message::MuteToggle));

        let controller_binding = column![
            text("Controller Binding"),
            row![
                container(text(&self.binding))
                    .style(container::bordered_box)
                    .width(Length::Fill)
                    .padding(16),
                button("Set Bind")
                    .on_press_maybe(
                        (!self.is_setting_binding).then_some(Message::SettingControllerBind)
                    )
                    .padding(16)
            ]
            .spacing(8)
        ]
        .spacing(8);

        let mics = column![
            text("Microphone"),
            pick_list(
                self.mics.as_slice(),
                Some(&self.mic.info),
                Message::MicSelected,
            )
            .on_open(Message::MicListOpened)
            .width(Length::Fill)
            .padding(16),
            self.error
                .as_ref()
                .map(|error| text(error).style(text::danger))
        ]
        .spacing(8);

        let column = column![header, mic_mode, mic_toggle, controller_binding, mics].spacing(20);

        container(column)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([36, 16])
            .into()
    }

    fn toggle_mute(&mut self, sound: bool) {
        // Something else may have changed it since the last refresh
        let _ = self.mic.refresh();
        self.set_mute(!self.mic.muted, sound);
    }

    fn set_mute(&mut self, mute: bool, sound: bool) {
        let result = self.mic.set_mute(mute).or_else(|error| {
            // A microphone that was unplugged and plugged back in needs a new handle
            self.mic = find_mic(&self.mic.info.id).ok_or(error)?;
            self.mic.set_mute(mute)
        });

        match result {
            Ok(()) => {
                self.error = None;

                if sound {
                    self.audio.play(mute);
                }
            }
            Err(error) => {
                let action = if mute { "mute" } else { "unmute" };
                self.error = Some(format!("Couldn't {action} the microphone: {error}"));
            }
        }
    }

    /// Push to talk keeps the microphone muted until the binding is held.
    fn take_mic(&mut self) {
        if self.mode == MicMode::PushToTalk {
            let _ = self.mic.refresh();
            self.muted_before = self.mic.muted;
            self.set_mute(true, false);
        }
    }

    /// Undoes [`Self::take_mic`], so the microphone doesn't stay muted for other
    /// apps.
    fn release_mic(&mut self) {
        if self.mode == MicMode::PushToTalk {
            let _ = self.mic.set_mute(self.muted_before);
        }
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        self.release_mic();
    }
}

fn find_mic(id: &str) -> Option<Microphone> {
    microphone::active()
        .ok()?
        .into_iter()
        .find(|mic| mic.info.id == id)
}

fn infos(mics: &[Microphone]) -> Vec<Info> {
    mics.iter().map(|mic| mic.info.clone()).collect()
}
