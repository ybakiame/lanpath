//! 移动端全局状态：底部导航、VPN 运行相位、订阅摘要、外观偏好与后台轮询。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lanpath_client::singbox_overwrite::SingboxSliceKind;
use lanpath_client::{RequestProxyMode, SubscriptionInfo};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::platform::{StartVpnOutcome, current_platform, latest_vpn_permission_event};
use crate::proxies_service;
use crate::runtime::{register_root_owner, run_async};
use crate::storage::{ensure_initialized, load_config, save_config};
use crate::subscriptions_view::load_subscription_rows;
use crate::telemetry::{self, TrafficSnapshot};
use crate::theme::{UiPrefs, apply_prefs, load_prefs, save_prefs};
use crate::ui::show_toast;
use crate::vpn_service;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileTab {
    Overview,
    Proxies,
    Overwrite,
    More,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoreSection {
    Subscriptions,
    AppRouting,
    Rules,
    RuleSets,
    Connections,
    Diagnostics,
    Backup,
    Logs,
    Appearance,
    About,
    Disclaimer,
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
    pub userinfo: Option<SubscriptionInfo>,
}

#[derive(Clone, Copy)]
pub struct MobileState {
    pub tab: Signal<MobileTab>,
    pub more_section: Signal<Option<MoreSection>>,
    pub more_return_tab: Signal<Option<MobileTab>>,
    pub overwrite_slice: Signal<Option<SingboxSliceKind>>,
    pub phase: Signal<VpnUiPhase>,
    pub last_error: Signal<Option<String>>,
    pub core_version: Signal<String>,
    pub notification_granted: Signal<bool>,
    pub subscriptions: Signal<Vec<SubscriptionRow>>,
    pub refreshing_sub_id: Signal<Option<Uuid>>,
    pub prefs: Signal<UiPrefs>,
    pub ipv6_enabled: Signal<bool>,
    pub dns_fakeip_enabled: Signal<bool>,
    pub request_proxy_mode: Signal<RequestProxyMode>,
    pub github_proxy_prefix: Signal<String>,
    pub uptime_secs: Signal<u64>,
    pub traffic: Signal<TrafficSnapshot>,
    pub live_mode: Signal<String>,
    pub live_proxy_summary: Signal<Option<String>>,
    pub busy_vpn: Signal<bool>,
    connected_since: Signal<Option<Instant>>,
    poll_ticks: Signal<u64>,
    last_perm_seq: Signal<u64>,
    replayed_for_session: Signal<bool>,
}

impl MobileState {
    pub fn init() -> Self {
        register_root_owner(Owner::current());
        let root = current_platform().data_dir();
        let _ = ensure_initialized(&root);
        crate::app_log::init(&root);
        let initial_prefs = load_prefs(&root);
        apply_prefs(&initial_prefs);
        let initial_cfg = load_config(&root).unwrap_or_default();
        let initial_mode = initial_cfg.normalized_rule_mode().to_owned();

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
            more_section: signal(None),
            more_return_tab: signal(None),
            overwrite_slice: signal(None),
            phase: signal(initial_phase),
            last_error: signal(initial_status.last_error),
            core_version: signal(initial_status.core_version),
            notification_granted: signal(initial_status.notification_granted),
            subscriptions: signal(load_subscription_rows(&root)),
            refreshing_sub_id: signal(None),
            prefs: signal(initial_prefs),
            ipv6_enabled: signal(initial_cfg.ipv6_enabled),
            dns_fakeip_enabled: signal(initial_cfg.dns_fakeip_enabled),
            request_proxy_mode: signal(initial_cfg.request_proxy_mode),
            github_proxy_prefix: signal(initial_cfg.github_proxy_prefix),
            uptime_secs: signal(0),
            traffic: signal(TrafficSnapshot::default()),
            live_mode: signal(initial_mode),
            live_proxy_summary: signal(None),
            busy_vpn: signal(false),
            connected_since: signal(initial_status.running.then(Instant::now)),
            poll_ticks: signal(0),
            last_perm_seq: signal(latest_vpn_permission_event().map_or(0, |e| e.seq)),
            replayed_for_session: signal(false),
        };

        state.refresh_traffic_db();
        state.start_polling();
        state
    }

    pub fn refresh_traffic_db(&self) {
        let root = self.data_dir();
        let state = *self;
        run_async(
            async move { telemetry::load_db_stats(&root).await },
            move |(today, recent_days)| {
                let mut snap = state.traffic.get();
                snap.today = today;
                snap.recent_days = recent_days;
                state.traffic.set(snap);
            },
        );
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
            self.request_proxy_mode.set(cfg.request_proxy_mode);
            self.github_proxy_prefix.set(cfg.github_proxy_prefix);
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
        if save_prefs(&root, &next).is_err() {
            show_toast(t!("more.appearance.toast.save_failed"));
            return;
        }
        apply_prefs(&next);
        self.prefs.set(next);
        haptic(Haptic::Selection);
        show_toast(t!("more.appearance.toast.saved"));
    }

    pub fn set_ipv6_enabled(&self, enabled: bool) {
        self.update_network_flag(
            |cfg| cfg.ipv6_enabled = enabled,
            || self.ipv6_enabled.set(enabled),
            || t!("more.appearance.toast.network_saved"),
        );
    }

    pub fn set_dns_fakeip_enabled(&self, enabled: bool) {
        self.update_network_flag(
            |cfg| cfg.dns_fakeip_enabled = enabled,
            || self.dns_fakeip_enabled.set(enabled),
            || t!("more.appearance.toast.network_saved"),
        );
    }

    pub fn open_more(&self, section: MoreSection) {
        let origin = self.tab.get();
        self.more_return_tab
            .set((origin != MobileTab::More).then_some(origin));
        self.more_section.set(Some(section));
        self.tab.set(MobileTab::More);
        haptic(Haptic::Selection);
    }

    pub fn close_subpage(&self) {
        self.more_section.set(None);
        if let Some(prev) = self.more_return_tab.get() {
            self.more_return_tab.set(None);
            self.tab.set(prev);
        }
        haptic(Haptic::Selection);
    }

    pub fn open_overwrite_slice(&self, kind: SingboxSliceKind) {
        self.overwrite_slice.set(Some(kind));
        haptic(Haptic::Selection);
    }

    pub fn close_overwrite_slice(&self) {
        self.overwrite_slice.set(None);
        haptic(Haptic::Selection);
    }

    pub fn switch_live_mode(&self, mode: &'static str) {
        let root = self.data_dir();
        let state = *self;
        run_async(
            async move { proxies_service::set_rule_mode(&root, mode).await },
            move |res| match res {
                Ok(normalized) => {
                    state.live_mode.set(normalized.clone());
                    haptic(Haptic::Selection);
                    show_toast(t!("proxies.toast.mode_changed", mode = normalized));
                }
                Err(err) => {
                    haptic(Haptic::Notification(HapticNotification::Error));
                    show_toast(err.to_string());
                }
            },
        );
    }

    pub fn set_request_proxy_mode(&self, mode: RequestProxyMode) {
        self.update_network_flag(
            |cfg| cfg.request_proxy_mode = mode,
            || self.request_proxy_mode.set(mode),
            || t!("more.settings.toast.saved"),
        );
    }

    pub fn set_github_proxy_prefix(&self, prefix: String) {
        let p_sig = prefix.clone();
        self.update_network_flag(
            move |cfg| cfg.github_proxy_prefix = prefix,
            move || self.github_proxy_prefix.set(p_sig),
            || t!("more.settings.toast.saved"),
        );
    }

    fn update_network_flag(
        &self,
        mutate: impl FnOnce(&mut lanpath_client::ClientConfig),
        apply_signal: impl FnOnce(),
        toast_msg: impl FnOnce() -> String,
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
                show_toast(toast_msg());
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
            self.open_more(MoreSection::Subscriptions);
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
                self.connected_since.set(Some(Instant::now()));
                self.uptime_secs.set(0);
                haptic(Haptic::Notification(HapticNotification::Success));
            }
            if let Some(since) = self.connected_since.get() {
                let elapsed = since.elapsed().as_secs();
                if self.uptime_secs.get() != elapsed {
                    self.uptime_secs.set(elapsed);
                }
            }
            let tick = self.poll_ticks.get().wrapping_add(1);
            self.poll_ticks.set(tick);
            let on_overview = self.tab.get() == MobileTab::Overview;
            if on_overview && (tick == 1 || tick.is_multiple_of(3)) {
                let root = self.data_dir();
                let state = *self;
                let prev = self.traffic.get();
                let refresh_db = tick == 1 || tick.is_multiple_of(12);
                let refresh_proxies = tick == 1 || tick.is_multiple_of(6);
                run_async(
                    async move {
                        let next_traffic = telemetry::poll_traffic(&root, &prev, refresh_db).await;
                        let (mode, summary) = if refresh_proxies {
                            let live = proxies_service::fetch_live_proxies(&root).await.ok();
                            let mode = live.as_ref().map(|s| s.mode.clone());
                            let summary = live.and_then(|s| {
                                s.groups
                                    .iter()
                                    .find(|g| g.name.eq_ignore_ascii_case("proxy"))
                                    .or_else(|| s.groups.first())
                                    .map(|g| format!("{} → {}", g.name, g.now))
                            });
                            (mode, summary)
                        } else {
                            (None, None)
                        };
                        (next_traffic, mode, summary, refresh_proxies)
                    },
                    move |(next_traffic, mode, summary, updated_proxies)| {
                        if state.traffic.get() != next_traffic {
                            state.traffic.set(next_traffic);
                        }
                        if updated_proxies {
                            if let Some(m) = mode
                                && state.live_mode.get() != m
                            {
                                state.live_mode.set(m);
                            }
                            if summary.is_some() && state.live_proxy_summary.get() != summary {
                                state.live_proxy_summary.set(summary);
                            }
                        }
                    },
                );
            }
            if !self.replayed_for_session.get() {
                self.replayed_for_session.set(true);
                let root = self.data_dir();
                run_async(
                    async move { vpn_service::replay_saved_selections(&root).await },
                    |_| {},
                );
            }
        } else if !self.busy_vpn.get()
            && current != VpnUiPhase::WaitingPermission
            && current != VpnUiPhase::Unauthorized
        {
            self.replayed_for_session.set(false);
            if self.connected_since.get().is_some() {
                self.connected_since.set(None);
                self.uptime_secs.set(0);
                self.live_proxy_summary.set(None);
                let mut snap = self.traffic.get();
                snap.up_bps = 0;
                snap.down_bps = 0;
                snap.active_count = 0;
                snap.active_upload_total = 0;
                snap.active_download_total = 0;
                self.traffic.set(snap);
                run_async(telemetry::stop_tracker(), |_| {});
                self.refresh_traffic_db();
            }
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
