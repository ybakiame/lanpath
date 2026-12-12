# 版本约定

Lanpath 使用 [SemVer 2.0.0](https://semver.org/lang/zh-CN/)。当前处于 `0.2.x-rc.N` 候选阶段（`0.2.1-rc.1` 为首个 NSH 原生桌面候选版本）；桌面版本由根 `VERSION` 管理，Android 应用版本由 `mobile/VERSION` 管理。共享 Rust crates 使用根 Cargo workspace 的版本。

当前公共契约包括共享 Rust API、持久化配置格式、桌面命令及用户可见行为。`0.x` 阶段这些契约尚未稳定，不保留历史版本兼容分支或旧数据迁移路径，测试与验收均从新数据根开始。进入稳定公共契约时再发布 `1.0.0`。

同一候选目标的下一次交付递增 `rc.N`，例如 `0.2.1-rc.1` → `0.2.1-rc.2`；切换下一修订目标使用 `0.2.2-rc.1`。候选目标达到发布条件后去掉后缀为 `0.2.1`，同时调整版本脚本中的阶段约束。`rc.2` 小于 `rc.10`，所有候选版均小于同一目标的正式版；不按字符串排序版本。

Lanpath Panel 在 `services/panel` 使用独立的 Cargo 版本和发布标签 `panel/v版本`。面板标签只触发面板构建与发布，生产端从 Lanpath 仓库按 `panel/v版本` 获取制品。

## 更新与检查

从仓库根运行（Linux 先进入 `devenv shell`）：

```sh
python3 scripts/version.py --set 0.2.1-rc.1
python3 scripts/version.py --check
python3 scripts/version.py --check --tag v0.2.1-rc.1
```

桌面标签使用 `v版本`，移动端使用 `mobile/v版本`。移动端同步版本时加 `--product mobile`。脚本只更新所选应用清单和对应 Cargo 锁文件中的应用版本，不解析或升级第三方依赖，不更改 `devenv.lock`。`apps/desktop/nsh.json` 的 `build` 为平台构建序号，独立于语义版本，仅在平台分发需要时递增。

应用内版本、`--version` 和 Windows 文件详情来自编译时 Cargo 版本；Windows 字符串保留完整 `rc.N`，数值资源使用 `major.minor.patch.N`。构建时校验桌面 Cargo 版本与 `VERSION` 一致，清单与锁文件通过上述脚本检查。

## 交付记录

准备发布时，以同一产品的上一个标签为起点，根据 Git 历史整理面向用户的发布说明。桌面端核对 `apps/desktop/`、共享库、资源与构建相关变更，面板端按[面板发布步骤](services/panel/docs/contributing.md#发布步骤)整理。验证根共享库及桌面目标、检查 Windows 原生交互后再创建 `vVERSION` 标签。发布后的标签与制品不可覆盖，修复须递增候选号；常规提交不自动创建标签或发布制品。
