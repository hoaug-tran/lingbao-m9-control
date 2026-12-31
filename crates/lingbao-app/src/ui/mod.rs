// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

mod actions;
mod battery;
mod buttons;
mod controls;
mod diagnostics;
mod dpi;
mod editor;
mod header;
mod history_chart;
mod macros;
mod mouse;
mod performance;
mod profiles;
mod recording;
mod rows;
mod settings;
mod shell;
mod timeline;
mod toggle;
pub use actions::ButtonEditor;
pub use mouse::Motion;

use crate::{app::Control, state::*, strings::*, theme::*};
use controls::*;
use gpui::Focusable;
use gpui::{
    AnimationExt, Bounds, ClipboardItem, Context, Div, ElementId, FontWeight, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent, MouseButton, MouseDownEvent,
    NavigationDirection, PathBuilder, ScrollDelta, ScrollEvent, SharedString, Window, canvas, div, fill, point, prelude::*, px, relative, rgb, size,
};
use gpui_component::{
    button::{Button, ButtonVariants as _},
    input::Input,
};
use lingbao_i18n::{tr, trf};
use lingbao_protocol as protocol;
use rows::*;
use shell::*;
