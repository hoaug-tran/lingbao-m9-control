// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::platform;
use lingbao_core::StoreError;

impl Control {
    fn list_profiles(&mut self) {
        match self.store.list() {
            Ok(names) => self.profiles = names,
            Err(e) => self.error(e),
        }
        self.refresh_tray();
    }
    fn save_profile(&mut self, update: bool, cx: &Context<Self>) {
        if let Err(e) = self.draft.validate() {
            return self.error(e);
        }
        let name = if update {
            self.loaded.clone().unwrap_or_default()
        } else {
            self.profile_name.read(cx).value().trim().to_owned()
        };
        let result = if update {
            self.store.update(&name, &self.draft)
        } else {
            self.store.save(&name, &self.draft)
        };
        match result {
            Ok(()) => {
                self.loaded = Some(name);
                self.info(tr("Profile saved"));
                self.list_profiles();
            }
            Err(e) => self.error(e),
        }
    }
    pub fn load_profile(&mut self, name: &str) {
        if self.busy {
            return self.error(tr(SAVING));
        }
        if self.dirty() {
            self.pending_profile = Some(name.to_owned());
        } else {
            self.open_profile(name);
        }
    }
    pub fn open_profile(&mut self, name: &str) {
        match self.store.load::<CheckedProfile>(name) {
            Ok(CheckedProfile(mut profile)) => {
                let mut library = self.library.clone();
                library.sequences = self.draft.sequences.clone();
                let mut mapping = Vec::new();
                for seq in &profile.sequences {
                    match library.merge(seq) {
                        Ok(i) => mapping.push(i as u8),
                        Err(e) => return self.error(e),
                    }
                }
                for key in profile.keys.iter_mut().flatten() {
                    if let protocol::Action::Macro { slot, .. } | protocol::Action::Repeat { slot, .. } = key
                        && *slot != u8::MAX
                    {
                        *slot = mapping[usize::from(*slot)];
                    }
                }
                profile.sequences = library.sequences.clone();
                if let Err(e) = library.save(&self.dir) {
                    return self.error(e);
                }
                self.library = library;
                self.draft = profile;
                self.loaded = Some(name.to_owned());
                self.edit = None;
                self.recorder = Default::default();
                self.button_editor = Default::default();
                self.profile_menu = false;
                self.refresh_tray();
                self.apply();
            }
            Err(e) => {
                self.error(e);
                self.list_profiles();
            }
        }
    }
    fn transfer_profile(&mut self, export: Option<&str>, window: &Window) {
        let path = match platform::profile_path(window, export.is_some()) {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(e) => return self.error(e),
        };
        let result: Result<&str, StoreError> = match export {
            Some(name) => self.store.export::<CheckedProfile>(name, &path).map(|_| tr("Profile exported")),
            None => self.store.import::<CheckedProfile>(&path).map(|_| tr("Profile imported")),
        };
        match result {
            Ok(msg) => self.info(msg),
            Err(e) => self.error(e),
        }
        self.list_profiles();
    }
    fn rename_profile(&mut self, cx: &Context<Self>) {
        let Some(old) = self.loaded.clone() else { return };
        let next = self.profile_name.read(cx).value().trim().to_owned();
        match self.store.rename(&old, &next) {
            Ok(()) => {
                self.loaded = Some(next);
                self.list_profiles();
                self.info(tr("Profile renamed"));
            }
            Err(e) => self.error(e),
        }
    }
    fn delete_profile(&mut self, name: &str) {
        match self.store.delete(name) {
            Ok(()) => {
                if self.loaded.as_deref() == Some(name) {
                    self.loaded = None;
                }
                self.list_profiles();
                self.info(tr("Profile deleted"));
            }
            Err(e) => self.error(e),
        }
    }
    pub(super) fn profiles(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let list = self.profiles.iter().enumerate().map(|(i, name)| {
            let (open, export, delete) = (name.clone(), name.clone(), name.clone());
            let loaded = self.loaded.as_ref() == Some(name);
            row()
                .child(
                    div().flex_1().min_w_0().child(
                        list_row(cx, ("profile", i), loaded, move |s, _, _| s.load_profile(&open)).mr_0().child(
                            row()
                                .w_full()
                                .justify_between()
                                .child(div().truncate().child(name.clone()))
                                .when(loaded, |r| r.child(hint(p, tr("In use")))),
                        ),
                    ),
                )
                .child(quiet(cx, ("export", i), tr("Export"), move |s, w, _| s.transfer_profile(Some(&export), w)))
                .child(quiet(cx, ("delete-profile", i), tr("Delete"), move |s, _, _| s.delete_profile(&delete)))
        });
        column()
            .gap(px(PANEL_GAP))
            .child(
                row()
                    .justify_between()
                    .child(section(tr("Profiles")))
                    .child(button(cx, "import-profile", tr("Import file"), |s, w, _| s.transfer_profile(None, w))),
            )
            .child(hint(
                p,
                tr("A profile keeps your DPI, buttons and macros. Opening one saves its settings to the mouse."),
            ))
            .child(
                row()
                    .child(text_field(cx, &self.profile_name))
                    .when(self.loaded.is_some(), |r| {
                        r.child(button(cx, "rename-profile", tr("Rename"), |s, _, cx| s.rename_profile(cx)))
                    })
                    .child(button(cx, "save-new-profile", tr("Save as new"), |s, _, cx| s.save_profile(false, cx))),
            )
            .when_some(self.loaded.clone(), |v, name| {
                v.child(row().child(button(cx, "update-profile", trf!("Save current settings to {}", name), |s, _, cx| {
                    s.save_profile(true, cx)
                })))
            })
            .child(if self.profiles.is_empty() {
                hint(p, tr("No profiles yet"))
            } else {
                column().gap(px(4.)).children(list)
            })
    }
}
