//! 移动端加密备份导入与导出（与桌面端 `.zip.age` 格式完全互通）。

use std::time::Duration;

use lanpath_client::backup::BackupService;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::app_state::MobileState;
use crate::platform::{PickedBackupFile, current_platform, latest_backup_pick_event};
use crate::runtime::run_async_in;
use crate::ui::{card, danger_button, primary_button, secondary_button, show_toast, text_field};
use crate::ui_overlays::mobile_modal;
use crate::vpn_service;

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackupPreviewView {
    version: u32,
    subscriptions: usize,
    profiles: usize,
    files: usize,
}

#[derive(Clone, Copy)]
pub struct BackupUiState {
    owner: Owner,
    picked_file: Signal<Option<PickedBackupFile>>,
    import_password: Signal<String>,
    preview: Signal<Option<BackupPreviewView>>,
    confirm_restore: Signal<bool>,
    export_password: Signal<String>,
    import_busy: Signal<bool>,
    export_busy: Signal<bool>,
    last_pick_seq: Signal<u64>,
}

impl BackupUiState {
    pub fn init() -> Self {
        let ui = Self {
            owner: Owner::current(),
            picked_file: signal(None),
            import_password: signal(String::new()),
            preview: signal(None),
            confirm_restore: signal(false),
            export_password: signal(String::new()),
            import_busy: signal(false),
            export_busy: signal(false),
            last_pick_seq: signal(latest_backup_pick_event().map_or(0, |e| e.seq)),
        };
        effect(move || {
            let _ = ui.import_password.get();
            ui.preview.set(None);
            ui.confirm_restore.set(false);
        });
        set_interval(Duration::from_millis(400), move || {
            if let Some(event) = latest_backup_pick_event()
                && event.seq > ui.last_pick_seq.get()
            {
                ui.last_pick_seq.set(event.seq);
                if let Some(err) = event.error {
                    show_toast(err);
                } else if let Some(file) = event.file {
                    ui.import_password.set(String::new());
                    ui.picked_file.set(Some(file));
                    ui.preview.set(None);
                    ui.confirm_restore.set(false);
                }
            }
        });
        ui
    }
}

pub fn backup_section(app: MobileState, ui: BackupUiState) -> AnyElement {
    let exporting = signal(false);
    let busy = move || ui.import_busy.get() || ui.export_busy.get();
    view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(crate::ui::segment_chip(
                    "mobile-backup-tab-import",
                    move || !exporting.get(),
                    || t!("more.backup.restore"),
                    move || {
                        if !busy() {
                            exporting.set(false)
                        }
                    },
                )))
                .child(view().flex_1().child(crate::ui::segment_chip(
                    "mobile-backup-tab-export",
                    move || exporting.get(),
                    || t!("more.backup.export"),
                    move || {
                        if !busy() {
                            exporting.set(true)
                        }
                    },
                ))),
        )
        .child(when(move || !exporting.get(), move || import_card(app, ui)))
        .child(when(move || exporting.get(), move || export_card(app, ui)))
        .into_element()
}

fn import_card(app: MobileState, ui: BackupUiState) -> impl IntoElement {
    card()
        .test_id("mobile-backup-import-card")
        .child(
            text(|| t!("more.backup.import_title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.backup.import_hint"))
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(secondary_button(
            "mobile-backup-pick",
            || t!("more.backup.pick_file"),
            move || ui.import_busy.get(),
            || {
                if let Err(err) = current_platform().request_pick_backup() {
                    show_toast(err.to_string());
                }
            },
        ))
        .child(when(
            move || ui.picked_file.with(Option::is_some),
            move || {
                text(move || {
                    ui.picked_file.with(|file| {
                        file.as_ref()
                            .map(|f| {
                                t!(
                                    "more.backup.picked_file",
                                    name = &f.name,
                                    kb = (f.bytes.len() / 1024).max(1)
                                )
                            })
                            .unwrap_or_default()
                    })
                })
                .text_size(px(13.5))
                .text_color(move || theme().foreground)
            },
        ))
        .child(when(
            move || ui.picked_file.with(Option::is_some),
            move || {
                view()
                    .flex_col()
                    .gap_2()
                    .child(text_field(
                        "mobile-backup-import-password",
                        ui.import_password,
                        || t!("more.backup.password_placeholder"),
                        true,
                    ))
                    .child(primary_button(
                        "mobile-backup-decrypt",
                        move || {
                            if ui.import_busy.get() {
                                t!("common.loading")
                            } else {
                                t!("more.backup.decrypt_preview")
                            }
                        },
                        move || {
                            ui.import_busy.get()
                                || ui.picked_file.with(Option::is_none)
                                || ui.import_password.get().trim().is_empty()
                        },
                        move || decrypt_backup_preview(app, ui),
                    ))
            },
        ))
        .child(when(
            move || ui.preview.get().is_some(),
            move || preview_panel(app, ui),
        ))
}

fn preview_panel(app: MobileState, ui: BackupUiState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_3()
        .p_3()
        .rounded(crate::theme::small_radius)
        .bg(move || theme().muted)
        .child(
            text(move || {
                ui.preview
                    .get()
                    .map(|p| {
                        t!(
                            "more.backup.preview_summary",
                            version = p.version,
                            subs = p.subscriptions,
                            profiles = p.profiles,
                            files = p.files
                        )
                    })
                    .unwrap_or_default()
            })
            .text_size(px(14.0))
            .text_color(move || theme().foreground),
        )
        .child(danger_button(
            "mobile-backup-request-restore",
            || t!("more.backup.apply_restore"),
            move || ui.import_busy.get(),
            move || ui.confirm_restore.set(true),
        ))
        .child(when(
            move || ui.confirm_restore.get(),
            move || {
                let body = text(|| t!("more.backup.restore_confirm_body"))
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground);
                let footer = view()
                    .flex_row()
                    .gap_3()
                    .child(view().flex_1().child(secondary_button(
                        "mobile-backup-restore-cancel",
                        || t!("common.cancel"),
                        || false,
                        move || ui.confirm_restore.set(false),
                    )))
                    .child(view().flex_1().child(danger_button(
                        "mobile-backup-restore-confirm",
                        || t!("common.confirm"),
                        move || ui.import_busy.get(),
                        move || execute_restore(app, ui),
                    )))
                    .into_element();
                mobile_modal(
                    "mobile-backup-restore-modal",
                    || t!("more.backup.restore_confirm_title"),
                    move || ui.confirm_restore.set(false),
                    body,
                    Some(footer),
                )
            },
        ))
}

fn export_card(app: MobileState, ui: BackupUiState) -> impl IntoElement {
    card()
        .test_id("mobile-backup-export-card")
        .child(
            text(|| t!("more.backup.export_title"))
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(|| t!("more.backup.export_hint"))
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(text_field(
            "mobile-backup-export-password",
            ui.export_password,
            || t!("more.backup.export_password_placeholder"),
            false,
        ))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(view().flex_1().child(secondary_button(
                    "mobile-backup-gen-password",
                    || t!("more.backup.generate_password"),
                    move || ui.export_busy.get(),
                    move || {
                        let pw = generate_strong_password();
                        ui.export_password.set(pw);
                        haptic(Haptic::Selection);
                    },
                )))
                .child(when(
                    move || !ui.export_password.get().trim().is_empty(),
                    move || {
                        secondary_button(
                            "mobile-backup-copy-password",
                            || t!("more.backup.copy_password"),
                            move || ui.export_busy.get(),
                            move || {
                                drop(set_clipboard_text(ui.export_password.get()));
                                haptic(Haptic::Selection);
                                show_toast(t!("more.backup.toast.password_copied"));
                            },
                        )
                    },
                )),
        )
        .child(when(
            move || {
                ui.export_password
                    .with(|pw| !pw.is_empty() && pw.chars().count() < 12)
            },
            || {
                text(|| t!("more.backup.password_short"))
                    .test_id("mobile-backup-password-error")
                    .text_size(px(13.))
                    .text_color(move || theme().destructive)
            },
        ))
        .child(primary_button(
            "mobile-backup-export",
            move || {
                if ui.export_busy.get() {
                    t!("common.loading")
                } else {
                    t!("more.backup.export_btn")
                }
            },
            move || ui.export_busy.get() || ui.export_password.with(|pw| pw.chars().count() < 12),
            move || export_backup(app, ui),
        ))
}

fn decrypt_backup_preview(app: MobileState, ui: BackupUiState) {
    let Some(file) = ui.picked_file.get() else {
        return;
    };
    let password = ui.import_password.get();
    let original = password.clone();
    let pick_seq = ui.last_pick_seq.get();
    ui.import_busy.set(true);
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            tokio::task::spawn_blocking(move || {
                let svc = BackupService::new(root);
                let preview = svc.inspect(&file.bytes, password)?;
                Ok::<BackupPreviewView, lanpath_common::LanpathError>(BackupPreviewView {
                    version: preview.summary.version,
                    subscriptions: preview.summary.subscriptions,
                    profiles: preview.summary.profiles,
                    files: preview.summary.files,
                })
            })
            .await
            .map_err(|err| lanpath_common::LanpathError::Client(err.to_string()))?
        },
        move |res| {
            ui.import_busy.set(false);
            if ui.last_pick_seq.get() != pick_seq || ui.import_password.get() != original {
                return;
            }
            match res {
                Ok(view) => {
                    ui.preview.set(Some(view));
                    ui.confirm_restore.set(false);
                }
                Err(err) => {
                    ui.preview.set(None);
                    show_toast(err.to_string());
                }
            }
        },
    );
}

fn execute_restore(app: MobileState, ui: BackupUiState) {
    let Some(file) = ui.picked_file.get() else {
        return;
    };
    let password = ui.import_password.get();
    ui.import_busy.set(true);
    let _ = vpn_service::stop_vpn();
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            tokio::task::spawn_blocking(move || {
                let svc = BackupService::new(root.clone());
                let preview = svc.inspect(&file.bytes, password)?;
                let verified = svc.take_preview(&preview.preview_id)?;
                verified.prepare(&root, None)?;
                lanpath_client::backup::apply_pending_at_startup(&root)?;
                Ok::<(), lanpath_common::LanpathError>(())
            })
            .await
            .map_err(|err| lanpath_common::LanpathError::Client(err.to_string()))?
        },
        move |res| {
            ui.import_busy.set(false);
            match res {
                Ok(()) => {
                    ui.preview.set(None);
                    ui.confirm_restore.set(false);
                    ui.import_password.set(String::new());
                    app.reload_all_after_restore();
                    show_toast(t!("more.backup.toast.restored"));
                }
                Err(err) => show_toast(err.to_string()),
            }
        },
    );
}

fn export_backup(app: MobileState, ui: BackupUiState) {
    let password = ui.export_password.get();
    if password.chars().count() < 12 {
        return;
    }
    ui.export_busy.set(true);
    let root = app.data_dir();
    run_async_in(
        ui.owner,
        async move {
            tokio::task::spawn_blocking(move || {
                let svc = BackupService::new(root);
                let bytes = svc.export(&password, None)?;
                let id = uuid::Uuid::new_v4().hyphenated().to_string();
                let filename = format!("Lanpath-backup-{id}.zip.age");
                current_platform().export_backup(&filename, &bytes)
            })
            .await
            .map_err(|err| lanpath_common::LanpathError::Client(err.to_string()))?
        },
        move |res| {
            ui.export_busy.set(false);
            match res {
                Ok(path) => {
                    haptic(Haptic::Notification(HapticNotification::Success));
                    show_toast(t!("more.backup.toast.exported", path = path));
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            }
        },
    );
}

fn generate_strong_password() -> String {
    let raw = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    format!("{}-{}-{}", &raw[0..6], &raw[6..12], &raw[12..18])
}
