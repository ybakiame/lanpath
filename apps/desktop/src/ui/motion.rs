//! 动效 token：时长 instant/fast/base/slow/slower、距离
//! 4/8/16pt、press 缩放 0.97（按钮）/0.95（图标按钮）。组件层一律经
//! [`motion_duration`] 取时长——用户或系统要求减少动效（平台
//! `reduce_motion()` 或本应用偏好）时返回 0，过渡立即可读。

pub use shared_ui::motion::{
    BASE_MS, DIALOG_RISE_PT as DISTANCE_DIALOG_PT, FAST_MS, ICON_PRESS as PRESS_SCALE_ICON,
    INSTANT_MS, PRESS as PRESS_SCALE, SLOW_MS, duration as motion_duration, press_scale,
};

/// 页面首次列表进入（前 10 行错峰，之后不重复）。
pub const SLOWER_MS: f32 = 500.0;

/// 标签级位移。
pub const DISTANCE_LABEL_PT: f32 = 4.0;
/// 弹层位移。
pub const DISTANCE_POPOVER_PT: f32 = 4.0;
/// 页面内容位移。
pub const DISTANCE_PAGE_PT: f32 = 16.0;

/// 连续等待反馈只在前台窗口运行；静态状态文字始终保留。
pub(crate) fn window_active() -> bool {
    #[cfg(target_os = "windows")]
    {
        nsh_core::element::desktop::window_state().is_none_or(|s| s.focused && !s.minimized)
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}
