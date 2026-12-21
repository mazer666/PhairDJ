// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! PhairDJ desktop shell — plain Rust user interface (iced).
//!
//! Scope of this milestone (see ROADMAP.md, milestone M1):
//!   - the application window and its layout skeleton
//!   - reading the real local library database and listing its tracks
//!   - reading the real user settings
//!
//! Deliberately *not* in this milestone: the mixer surface and the audio
//! engine wiring. The audio engine is a separate milestone (M2); nothing in
//! this file simulates playback, waveforms or level meters.

use std::path::PathBuf;

use iced::widget::{button, column, container, horizontal_space, row, scrollable, slider, text};
use iced::{Center, Element, Fill, Length, Task};

use phairdj_core::config;
use phairdj_library::Library;

/// A single row in the library list.
#[derive(Clone, Debug)]
struct LibraryRow {
    title: String,
    artist: String,
    bpm: String,
}

struct Application {
    library_path: PathBuf,
    rows: Vec<LibraryRow>,
    status: String,
    crossfader: f32,
    master: f32,
}

#[derive(Clone, Debug)]
enum Message {
    RefreshLibrary,
    LibraryLoaded(Result<Vec<LibraryRow>, String>),
    CrossfaderChanged(f32),
    MasterChanged(f32),
}

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    iced::application("PhairDJ", Application::update, Application::view).run()
}

impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}

impl Application {
    fn new() -> Self {
        let library_path = match config::library_database_path() {
            Ok(path) => path,
            Err(error) => {
                tracing::error!(%error, "cannot determine the library database path");
                PathBuf::from("library.db")
            }
        };

        Self {
            library_path,
            rows: Vec::new(),
            status: String::from("Library not loaded yet."),
            crossfader: 0.0,
            master: 0.8,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshLibrary => {
                let path = self.library_path.clone();
                Task::perform(Self::load_library(path), Message::LibraryLoaded)
            }
            Message::LibraryLoaded(Ok(rows)) => {
                self.status = format!("{} tracks in the local library.", rows.len());
                self.rows = rows;
                Task::none()
            }
            Message::LibraryLoaded(Err(error)) => {
                tracing::warn!(%error, "library could not be read");
                self.status = format!("Library could not be read: {error}");
                self.rows.clear();
                Task::none()
            }
            Message::CrossfaderChanged(value) => {
                self.crossfader = value;
                Task::none()
            }
            Message::MasterChanged(value) => {
                self.master = value;
                Task::none()
            }
        }
    }

    /// Read the real library database. Errors are reported, never faked.
    async fn load_library(path: PathBuf) -> Result<Vec<LibraryRow>, String> {
        let library = Library::open(&path).map_err(|error| error.to_string())?;
        let tracks = library.recent(200).map_err(|error| error.to_string())?;

        Ok(tracks
            .into_iter()
            .map(|track| LibraryRow {
                title: track.title.unwrap_or_else(|| "(untitled)".to_string()),
                artist: track
                    .artist
                    .unwrap_or_else(|| "(unknown artist)".to_string()),
                bpm: track
                    .bpm
                    .map(|bpm| format!("{bpm:.1}"))
                    .unwrap_or_else(|| "—".to_string()),
            })
            .collect())
    }

    fn view(&self) -> Element<'_, Message> {
        let header = row![
            text("PhairDJ").size(28),
            horizontal_space(),
            text(self.status.as_str()).size(13),
        ]
        .spacing(12)
        .align_y(Center);

        let decks = row![deck_panel("Deck A"), deck_panel("Deck B")].spacing(16);

        let mixer = row![
            column![
                text("Crossfader").size(13),
                slider(0.0..=1.0, self.crossfader, Message::CrossfaderChanged).width(Fill),
            ]
            .spacing(6),
            column![
                text("Master").size(13),
                slider(0.0..=1.0, self.master, Message::MasterChanged).width(Fill),
            ]
            .spacing(6),
        ]
        .spacing(16);

        let library = column![
            row![
                text("Library").size(18),
                horizontal_space(),
                button("Reload library").on_press(Message::RefreshLibrary),
            ]
            .spacing(12)
            .align_y(Center),
            container(scrollable(library_rows(&self.rows))).height(Length::Fixed(220.0)),
        ]
        .spacing(8);

        container(column![header, decks, mixer, library].spacing(16))
            .padding(20)
            .width(Fill)
            .height(Fill)
            .into()
    }
}

/// One deck panel. The audio engine milestone (M2) fills this panel with the
/// real transport and mixer controls; until then it states its scope honestly.
fn deck_panel(name: &'static str) -> Element<'static, Message> {
    container(
        column![
            text(name).size(18),
            text("no track loaded").size(13),
            text("transport arrives with the audio engine milestone (M2)").size(11),
        ]
        .spacing(6)
        .align_x(Center),
    )
    .padding(16)
    .width(Fill)
    .height(Length::Fixed(180.0))
    .into()
}

fn library_rows(rows: &[LibraryRow]) -> Element<'_, Message> {
    if rows.is_empty() {
        return text("The library is empty — import music to see it here.")
            .size(13)
            .into();
    }

    column(rows.iter().map(|row| {
        row![
            text(row.title.as_str()).size(14),
            text(row.artist.as_str()).size(12),
            horizontal_space(),
            text(row.bpm.as_str()).size(12),
        ]
        .spacing(10)
        .align_y(Center)
        .into()
    }))
    .spacing(4)
    .into()
}
