//! 移动端全局状态：底部导航、VPN 运行相位、订阅摘要、外观偏好与后台轮询。

use std::path::PathBuf;
use std::time::Duration;

use lanpath_client::{Subscription, SubscriptionStore};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::platform::{StartVpnOutcome, current_platform, latest_vpn_permission_event};
use crate::runtime::{register_root_owner, run_async};
use crate::storage::{ensure_initialized, load_config, save_config};
use crate::theme::{UiPrefs, apply_prefs, load_prefs, save_prefs};
use crate::ui::show_toast;
use crate::vpn_service;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileTab {
    Overview,
    Proxies,
    Subscriptions,
    More,
}

impl MobileTab {
    pub fn index(self) -> u32 {
        match self {
            Self::Overview => 0,
            Self::Proxies => 1,
            Self::Subscriptions => 2,
            Self::More => 3,
        }
    }

    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::Proxies,
            2 => Self::Subscriptions,
            3 => Self::More,
            _ => Self::Overview,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoreSection {
    Backup,
    Logs,
    Appearance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnUiPhase {
    Disconnected,
    Connecting,
    WaitingPermission,
    Unauthorized,
    Connected,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionRow {
    pub id: Uuid,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub node_count: usize,
    pub is_active: bool,
}

#[derive(Clone, Copy)]
pub struct MobileState {
    pub tab: Signal<MobileTab>,
    pub more_section: Signal<MoreSection>,
    pub phase: Signal<VpnUiPhase>,
    pub last_error: Signal<Option<String>>,
    pub core_version: Signal<String>,
    pub notification_granted: Signal<bool>,
    pub subscriptions: Signal<Vec<SubscriptionRow>>,
    pub refreshing_sub_id: Signal<Option<Uuid>>,
    pub prefs: Signal<UiPrefs>,
    pub ipv6_enabled: Signal<bool>,
    pub dns_fakeip_enabled: Signal<bool>,
    pub busy_vpn: Signal<bool>,
    last_perm_seq: Signal<u64>,
    replayed_for_session: Signal<bool>,
}

impl MobileState {
    pub fn init() -> Self {
        register_root_owner(Owner::current());
        let root = current_platform().data_dir();
        let _ = ensure_initialized(&root);
        let initial_prefs = load_prefs(&root);
        apply_prefs(&initial_prefs);
        let initial_cfg = load_config(&root).unwrap_or_default();

        let initial_status = current_platform().vpn_status();
        let initial_phase = if initial_status.running {
            VpnUiPhase::Connected
        } else if initial_status.last_error.is_some() {
            VpnUiPhase::Error
        } else {
            VpnUiPhase::Disconnected
        };

        let state = Self {
            tab: signal(MobileTab::Overview),
            more_section: signal(MoreSection::Backup),
            phase: signal(initial_phase),
            last_error: signal(initial_status.last_error),
            core_version: signal(initial_status.core_version),
            notification_granted: signal(initial_status.notification_granted),
            subscriptions: signal(load_subscription_rows(&root)),
            refreshing_sub_id: signal(None),
            prefs: signal(initial_prefs),
            ipv6_enabled: signal(initial_cfg.ipv6_enabled),
            dns_fakeip_enabled: signal(initial_cfg.dns_fakeip_enabled),
            busy_vpn: signal(false),
            last_perm_seq: signal(latest_vpn_permission_event().map_or(0, |e| e.seq)),
            replayed_for_session: signal(false),
        };

        state.start_polling();
        state
    }

    pub fn data_dir(&self) -> PathBuf {
        current_platform().data_dir()
    }

    pub fn reload_subscriptions(&self) {
        let root = self.data_dir();
        self.subscriptions.set(load_subscription_rows(&root));
    }

    pub fn reload_all_after_restore(&self) {
        let root = self.data_dir();
        let _ = ensure_initialized(&root);
        let loaded_prefs = load_prefs(&root);
        apply_prefs(&loaded_prefs);
        self.prefs.set(loaded_prefs);
        if let Ok(cfg) = load_config(&root) {
            self.ipv6_enabled.set(cfg.ipv6_enabled);
            self.dns_fakeip_enabled.set(cfg.dns_fakeip_enabled);
        }
        self.reload_subscriptions();
    }

    pub fn active_subscription(&self) -> Option<SubscriptionRow> {
        let list = self.subscriptions.get();
        list.iter()
            .find(|s| s.is_active)
            .or_else(|| list.iter().find(|s| s.enabled))
            .cloned()
    }

    pub fn update_prefs(&self, next: UiPrefs) {
        let root = self.data_dir();
        save_prefs(&root, &next);
        apply_prefs(&next);
        self.prefs.set(next);
        haptic(Haptic::Selection);
        show_toast(t!("more.appearance.toast.saved"));
    }

    pub fn set_ipv6_enabled(&self, enabled: bool) {
        self.update_network_flag(
            |cfg| cfg.ipv6_enabled = enabled,
            || self.ipv6_enabled.set(enabled),
        );
    }

    pub fn set_dns_fakeip_enabled(&self, enabled: bool) {
        self.update_network_flag(
            |cfg| cfg.dns_fakeip_enabled = enabled,
            || self.dns_fakeip_enabled.set(enabled),
        );
    }

    fn update_network_flag(
        &self,
        mutate: impl FnOnce(&mut lanpath_client::ClientConfig),
        apply_signal: impl FnOnce(),
    ) {
        let root = self.data_dir();
        match load_config(&root) {
            Ok(mut cfg) => {
                mutate(&mut cfg);
                if let Err(err) = save_config(&cfg) {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                    return;
                }
                apply_signal();
                haptic(Haptic::Selection);
                show_toast(t!("more.appearance.toast.network_saved"));
            }
            Err(err) => {
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        }
    }

    pub fn start_vpn(&self) {
        if self.busy_vpn.get() {
            return;
        }
        if self.active_subscription().is_none() {
            haptic(Haptic::Notification(HapticNotification::Warning));
            show_toast(t!("overview.toast.no_subscription"));
            self.tab.set(MobileTab::Subscriptions);
            return;
        }
        haptic(Haptic::Impact(HapticImpact::Medium));
        self.busy_vpn.set(true);
        self.phase.set(VpnUiPhase::Connecting);
        self.last_error.set(None);
        self.replayed_for_session.set(false);
        let root = self.data_dir();
        let state = *self;
        run_async(
            async move { vpn_service::start_vpn(&root).await },
            move |result| {
                state.busy_vpn.set(false);
                match result {
                    Ok((StartVpnOutcome::Started, _)) => {
                        state.phase.set(VpnUiPhase::Connecting);
                        show_toast(t!("overview.toast.started"));
                    }
                    Ok((StartVpnOutcome::PermissionRequested, _)) => {
                        state.phase.set(VpnUiPhase::WaitingPermission);
                        show_toast(t!("overview.toast.permission_requested"));
                    }
                    Err(err) => {
                        state.phase.set(VpnUiPhase::Error);
                        state.last_error.set(Some(err.to_string()));
                        haptic(Haptic::Notification(HapticNotification::Error));
                        show_toast(err.to_string());
                    }
                }
            },
        );
    }

    pub fn stop_vpn(&self) {
        if self.busy_vpn.get() {
            return;
        }
        haptic(Haptic::Impact(HapticImpact::Medium));
        self.busy_vpn.set(true);
        self.replayed_for_session.set(false);
        match vpn_service::stop_vpn() {
            Ok(()) => {
                self.phase.set(VpnUiPhase::Disconnected);
                show_toast(t!("overview.toast.stopped"));
            }
            Err(err) => {
                self.last_error.set(Some(err.to_string()));
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(err.to_string());
            }
        }
        self.busy_vpn.set(false);
    }

    fn start_polling(self) {
        set_interval(Duration::from_millis(800), move || {
            self.sync_platform_status();
        });
    }

    pub fn sync_platform_status(&self) {
        if let Some(event) = latest_vpn_permission_event()
            && event.seq > self.last_perm_seq.get()
        {
            self.last_perm_seq.set(event.seq);
            if event.granted {
                self.phase.set(VpnUiPhase::Connecting);
                show_toast(t!("overview.toast.started"));
            } else {
                self.phase.set(VpnUiPhase::Unauthorized);
                haptic(Haptic::Notification(HapticNotification::Error));
                show_toast(t!("overview.toast.permission_denied"));
            }
        }

        let status = current_platform().vpn_status();
        if self.core_version.get() != status.core_version {
            self.core_version.set(status.core_version);
        }
        if self.notification_granted.get() != status.notification_granted {
            self.notification_granted.set(status.notification_granted);
        }
        if self.last_error.get() != status.last_error {
            self.last_error.set(status.last_error.clone());
        }

        let current = self.phase.get();
        if status.running {
            if current != VpnUiPhase::Connected {
                self.phase.set(VpnUiPhase::Connected);
                haptic(Haptic::Notification(HapticNotification::Success));
            }
            if !self.replayed_for_session.get() {
                self.replayed_for_session.set(true);
                let root = self.data_dir();
                run_async(
                    async move {
                        vpn_service::replay_saved_selections(&root).await;
                    },
                    |_| {},
                );
            }
        } else if !self.busy_vpn.get()
            && current != VpnUiPhase::WaitingPermission
            && current != VpnUiPhase::Unauthorized
        {
            self.replayed_for_session.set(false);
            if status.last_error.is_some() {
                if current != VpnUiPhase::Error {
                    self.phase.set(VpnUiPhase::Error);
                }
            } else if current == VpnUiPhase::Connected || current == VpnUiPhase::Error {
                self.phase.set(VpnUiPhase::Disconnected);
            }
        }
    }
}

pub fn load_subscription_rows(root: &std::path::Path) -> Vec<SubscriptionRow> {
    let store = SubscriptionStore::new(root.to_path_buf());
    let subs: Vec<Subscription> = store.load().unwrap_or_default();
    let active_id = load_config(root)
        .ok()
        .and_then(|cfg| cfg.active_subscription_id);
    subs.into_iter()
        .map(|sub| {
            let cached_nodes = store
                .load_cached_content(sub.id)
                .map(|c| c.singbox_nodes.len())
                .unwrap_or(sub.node_count as usize);
            SubscriptionRow {
                id: sub.id,
                name: sub.name,
                url: sub.url,
                enabled: sub.enabled,
                node_count: cached_nodes,
                is_active: active_id == Some(sub.id),
            }
        })
        .collect()
}
