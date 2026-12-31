// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;

impl Control {
    pub fn new(launch: Launch, instance: platform::Instance, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Launch {
            dir,
            preview,
            hidden,
            page,
            theme,
            language,
            quit: _,
        } = launch;
        let mut errors = Vec::new();
        let mut settings = Settings::load(&dir).unwrap_or_else(|e| {
            errors.push(e.to_string());
            Settings::default()
        });
        if let Some(language) = language {
            settings.language = language;
        }
        lingbao_i18n::set_language(settings.language);
        let settings_writable = errors.is_empty() || !dir.join("settings.json").try_exists().unwrap_or(true);
        let history = History::load(&dir).unwrap_or_else(|e| {
            errors.push(e.to_string());
            History::default()
        });
        let old_cells = settings.cells.clone();
        settings.remove_unused_default_cells(&history);
        if old_cells != settings.cells
            && settings_writable
            && let Err(e) = settings.save(&dir)
        {
            errors.push(e.to_string());
        }
        let history_writable = history.last().is_some() || !dir.join("battery.csv").try_exists().unwrap_or(true) || errors.is_empty();
        let recent = core::recent_log(&dir).unwrap_or_else(|e| {
            errors.push(e.to_string());
            Vec::new()
        });
        let store = ProfileStore::new(&dir);
        let profiles = store.list().unwrap_or_else(|e| {
            errors.push(e.to_string());
            Vec::new()
        });
        if let Some(theme) = theme {
            settings.theme = theme;
        }
        settings.autostart = platform::autostart::enabled().unwrap_or_else(|e| {
            errors.push(trf!("Could not read the startup entry. {}", e));
            false
        });
        let library = core::MacroLibrary::load(&dir).unwrap_or_else(|e| {
            errors.push(e.to_string());
            core::MacroLibrary::default()
        });
        if library.upload_pending {
            errors.push(tr("The last macro save was not confirmed. Assign the macro buttons again before saving new macros.").into());
        }
        let library_writable = !dir.join("macros.json").try_exists().unwrap_or(true) || !library.sequences.is_empty() || errors.is_empty();
        let draft = Profile {
            sequences: library.sequences.clone(),
            ..Profile::default()
        };
        let alerts = Alerts::new(settings.low, settings.full);
        let palette = Palette::new(settings.theme, window);
        palette.install(window, cx);
        let tray = platform::Tray::new(window)
            .map_err(|e| errors.push(trf!("No system tray. Closing the window will quit. {}", e)))
            .ok();
        let simulated = preview.is_some();
        let (commands, events) = device::spawn_worker(dir.join("backups"), preview);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.upgrade().is_none_or(|this| !this.read(cx).tray.as_ref().is_some_and(|tray| tray.hide()))
        });
        cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor().timer(UPDATE_INTERVAL).await;
                if !matches!(cx.update(|window, cx| weak.update(cx, |this, cx| this.tick(window, cx))), Ok(Ok(()))) {
                    break;
                }
            }
        })
        .detach();
        let record_focus = cx.focus_handle();
        let mut input = || cx.new(|cx| InputState::new(window, cx).validate(|s, _| s.len() <= MAX_INPUT_BYTES));
        let mut control = Self {
            page,
            tab_from: page,
            palette,
            animate: settings.animations.unwrap_or_else(platform::animations_enabled),
            motion: crate::ui::Motion::new(settings.mouse_color),
            focus,
            record_focus,
            scroll: ScrollHandle::new(),
            notice: (!errors.is_empty()).then(|| (true, errors.join(" "))),
            dir,
            settings,
            last: history.last().cloned(),
            history,
            recent,
            alerts,
            live: Snapshot::default(),
            preview: simulated,
            busy: false,
            pending: None,
            library,
            library_writable,
            notice_at: std::time::Instant::now(),
            profile_menu: false,
            pending_profile: None,
            selected_stage: 2,
            dragging_stage: None,
            renaming_macro: false,
            selected_block: None,
            deleted_macro: None,
            chart_hover: None,
            show_drops: false,
            week: false,
            cell_panel: false,
            cell_edit: None,
            cell_name: input(),
            base: draft.clone(),
            seen: draft.clone(),
            history_steps: Vec::new(),
            draft,
            loaded: None,
            store,
            profiles,
            profile_name: input(),
            macro_name: input(),
            recorder: Recorder::default(),
            selected_button: 3,
            hover_button: None,
            edit: None,
            value: input(),
            button_editor: Default::default(),
            meter: None,
            tester: Tester::default(),
            system: None,
            system_pending: false,
            system_checked: None,
            hung_notified: false,
            quitting: false,
            update: Update::Unknown,
            tray,
            instance,
            commands,
            events,
            history_writable,
            settings_writable,
        };
        cx.subscribe(&control.value, |s, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Blur) {
                s.finish_edit(cx);
            }
        })
        .detach();
        control.localize_inputs(window, cx);
        control.refresh_tray();
        control.read_system(cx);
        // Some pages start their probes on entry, so enter the start page properly.
        control.navigate(page, window, cx);
        platform::sharpen_icon(window);
        if control.settings.check_updates && !control.preview {
            control.check_for_updates(false, cx);
        }
        if hidden && control.tray.is_some() {
            let weak = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                if let Some(this) = weak.upgrade()
                    && let Some(tray) = &this.read(cx).tray
                {
                    tray.hide();
                }
            });
        }
        control
    }
}
