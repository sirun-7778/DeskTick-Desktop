# DeskTick

> 开源跨平台桌面效率看板与 AI Agent 伴侣 —— Tauri v2 + Vue 3 + TypeScript + Rust

DeskTick 以 `1280×480`（8:3 超宽幅）为基准画布设计：左侧时钟/天气/倒计时/电子宠物，中间今日日程与 Agent 任务进度，右侧焦点置顶与待办/DDL。支持置顶悬浮、全屏到指定显示器、三套主题、聚焦倒计时、夜间防残影，并通过本地 HTTP / MCP 与桌面 Agent 联动。

## 界面预览

> 以下为浏览器预览模式（`pnpm dev`，使用 mock 数据）的截图，实际桌面端数据来自日历/天气/Agent 同步。

| 主看板（Obsidian） | 聚焦倒计时 |
| --- | --- |
| ![主看板](docs/screenshots/overview.png) | ![聚焦倒计时](docs/screenshots/focus.png) |
| Agent 模式（Night Focus） | 设置中心 |
| ![Agent 模式](docs/screenshots/agent.png) | ![设置中心](docs/screenshots/settings.png) |

连接日历向导（设置 → 日历与日程 → 连接日历）：

| 选择日历应用 | 跟着步骤填写 |
| --- | --- |
| ![连接日历](docs/screenshots/calendar-connect.png) | ![飞书连接向导](docs/screenshots/calendar-connect-feishu.png) |

## 功能一览

- **三种场景模式**：上班 `work`、学生 `study`、Agent 模式 `agent`。
- **三套皮肤**：Obsidian（默认）/ Braun / Night Focus，支持 `#RRGGBB` 强调色覆盖与 Agent 受控覆盖。
- **三个布局预设**：`standard_3col`（340/500/440）、`agent_wide`（300/640/340）、`focus_minimal`（300/980，隐藏右栏）。
- **只读日历同步**：设置 → 连接日历，按向导接入飞书、企业微信、钉钉、滴答清单和其他 `.ics` / CalDAV 日历；不需要开发者账号或平台 API，支持基础 RRULE、本地缓存与失败回退。
- **待办自动同步**：设置 → 待办自动同步，粘贴滴答清单「订阅滴答清单」URL，后台按周期自动把有日期的任务合并到待办列表；只读、去重、失败保留旧数据。
- **天气**：Open-Meteo 或自定义 Open-Meteo 兼容接口，磁盘缓存离线回退。
- **聚焦倒计时**：1~120 分钟，`Space` 启停、方向键/滚轮/按钮调时、Shift ±5、归零呼吸提醒。
- **电子宠物 Tick**：`sleep / typing / alert / happy` 四态。
- **防残影**：夜间休眠降亮（鼠标/键盘临时唤醒）+ Pixel Shift 微像素偏移。
- **Agent 协议**：本地 `127.0.0.1:18480` HTTP 接口 + `--mcp` stdio MCP Server；心跳超时自动回落。
- **托盘常驻**：关闭窗口隐藏到托盘，托盘菜单可显示、聚焦、打开设置、退出。

## 快速开始

前置条件：

- Node.js 20.19+（推荐 22 LTS）与 pnpm 11
- Rust stable（rustup 默认工具链）
- Tauri 系统依赖：Windows 需 MSVC Build Tools + WebView2 Runtime；macOS 需 Xcode Command Line Tools

```bash
pnpm install
pnpm tauri dev        # 启动完整桌面应用（Vue + Rust）
```

只想看界面可以 `pnpm dev`：不启动 Rust 后端，前端会使用 Tauri mock 数据（存在 localStorage），方便调 UI。

测试与构建：

```bash
pnpm test             # Vitest 前端单元/组件测试
pnpm test:rust        # cargo test（Rust 单元测试）
pnpm build            # vue-tsc + vite build
pnpm tauri build      # 生成安装包（本机平台）
```

## 使用说明

### 看板与快捷操作

- 点击左上时钟或按 `Alt+F` 打开聚焦页（默认 `25:00`，IDLE 状态）。
- 聚焦页：`Space` / 点击中央计时器启停；`←` / `→` 或滚轮调时；按住 `Shift` 每次 5 分钟；`Esc` 退出并重置；倒计时归零进入 `FINISHED` 并呼吸提醒。
- 待办：输入标题回车添加；可填 DDL（`18:00` 或 `2026-12-20`）并标记紧急；单击选中，勾选完成；双击或 `Alt+P` 置顶；右上按钮删除。
- `Alt+↑` / `Alt+↓` 在待办之间选择（仅在 DeskTick 窗口聚焦时生效，避免劫持系统 Alt+↑/↓）。
- 中栏右上角按钮：立即同步日历、打开设置。
- 连接日历：设置 → 日历与日程 → 连接日历，选飞书 / 企业微信 / 钉钉 / 滴答清单，照着向导填写日历应用自己给出的用户名、专用密码或订阅链接即可；保存后会自动尝试读取今天的日程。
- 切换模式、主题、多屏、热键等都在设置中完成；保存后立即应用。
- 关闭窗口默认隐藏到托盘，托盘菜单的“退出”才会结束进程。
- 热键可在设置中修改；`聚焦`/`置顶`是系统级全局快捷键，`上一项`/`下一项`只在窗口内生效。注册失败会在保存时以提醒显示。

### 数据与缓存位置

- 配置：Windows `%APPDATA%\DeskTick\config.json`；macOS `~/Library/Application Support/DeskTick/config.json`；Linux `~/.config/desktick/config.json`
- 日程缓存 `cache_schedule.json`、天气缓存 `cache_weather.json` 与配置文件同目录
- 待办列表与完成/置顶状态保存在 WebView `localStorage`（键 `desktick.todos.v1`）
- 修改本地 HTTP 端口时：端口可用则立即重启本地服务，不可用则拒绝保存

## 日历与日程连接

设置 → 日历与日程 → **连接日历**。不需要开发者账号、AppID 或平台 API，按向导填日历应用自己给出的信息即可。可以连接多个来源，也可以随时暂停或删除。

| 应用 | 你只需要准备 | 在哪里获取 |
| --- | --- | --- |
| 飞书日历 | 用户名 + 专用密码（服务器地址已预填） | 飞书桌面端 头像 → 设置 → 日历 → CalDAV 同步 → 选择设备 → 生成 |
| 企业微信 | 账号 / 用户名 + 专用密码（服务器已预填 `wecom.work`） | 企业微信 头像 → 设置 → 日程 → 同步至其他日历 → 复制账号 → 点击「获取密码」（页面显示“选择 Exchange 账户”） |
| 钉钉日历 | 用户名 + 专用密码（服务器地址已预填 `calendar.dingtalk.com`） | 钉钉 日历 → 日历设置 → 同步 → CalDAV 同步 → 进入配置 → 选择设备 → 生成 |
| 滴答清单 | 「订阅滴答清单」生成的 URL | 滴答清单桌面端 头像 → 设置 → 关联与导入 → 其他 → 订阅滴答清单 → 获取 URL |
| 其他日历 | `.ics` 订阅链接，或 CalDAV 的服务器地址 + 账号 + 密码 | 对应日历应用的订阅 / 同步设置 |

- 飞书 / 钉钉使用日历应用自带的 CalDAV 同步：用户填写向导里的服务器地址、用户名和专用密码后，DeskTick 会用标准 CalDAV 自动发现（PROPFIND 查找账号下的日历）并读取全部支持 VEVENT 的日历，不需要普通用户再去找具体日历 URL。如果自动发现失败，也会兼容直接填完整的 CalDAV 日历地址。
- 企业微信当前客户端的「同步至其他日历」页面给出的是 **Exchange 账户**（服务器 `wecom.work`、账号、专用密码），不再走 CalDAV。DeskTick 已实现最小的 Exchange ActiveSync 只读客户端（Provision → FolderSync → Sync），按页面上的账号和专用密码连接即可，不需要开发者 API。旧版本保存的 `caldav.wecom.work` 来源会在加载配置时自动迁移为 Exchange（同一账号和密码，服务器改为 `wecom.work`）。
- 滴答清单走它自己生成的「订阅滴答清单」链接，作为 ICS 订阅只读拉取；不需要 OAuth 或开发者凭据。
- 只解析 `VEVENT`，按本地“今日 `[00:00, 24:00)`”过滤，重叠今日的跨夜/全天事件也会显示。
- 支持 `DTSTART` / `DTEND` / `DURATION`、`VALUE=DATE`、`TZID`、UTC 时间、`RRULE` 的 `FREQ`(DAILY/WEEKLY/MONTHLY/YEARLY)、`INTERVAL`、`COUNT`、`UNTIL`、`BYDAY`（含 MONTHLY/YEARLY 的序号写法如 `1MO`、`-1FR`）、`BYMONTHDAY`、`BYMONTH`，以及 `EXDATE`。
- 不支持的规则会退化为单次事件或按已支持部分展开；不支持 `RECURRENCE-ID` 覆盖、`BYSETPOS`、`BYWEEKNO` 等高级 RRULE。带 `TZID` 的重复事件在跨夏令时场景可能沿用首次偏移（中国时区无影响）。
- 缓存按源保存：某个源失败时保留它上一次成功的日程，并带错误提示；其余源继续更新。连接失败时设置页会直接显示原因。
- 需要用户先在自己已登录的日历应用里生成专用密码/订阅链接，然后填进 DeskTick；DeskTick 不保存用户的平台主密码。

官方步骤参考：[飞书：设置本地系统日历与飞书日历之间的同步](https://www.feishu.cn/hc/zh-CN/articles/360043178673)、[企业微信：企业微信日程同步到其他日历](https://open.work.weixin.qq.com/help2/pc/20223)、[滴答清单：企业微信、钉钉、飞书等日历](https://help.dida365.com/articles/7190959806838996992)、[滴答清单：在第三方日历中订阅滴答清单](https://help.dida365.com/articles/6950000444106080256)。

## 待办自动同步

设置 → **待办自动同步** → 「+ 连接滴答清单待办」：

1. 在滴答清单桌面端：头像 → 设置 → 关联与导入 → 其他 → 订阅滴答清单 → 获取 URL，选择要同步的清单并复制链接。
2. 把链接粘贴到 DeskTick，设置显示名称和同步周期（默认 10 分钟）；保存后会立即尝试同步一次，之后后台自动定时同步。
3. 同步结果合并到右侧「待办 / DDL」，不需要手工导出或导入。

- 同步源支持滴答清单生成的订阅 URL（`webcal://` 会自动转为 `https://`），也接受其他含 `VTODO` 或 `VEVENT` 的 ICS 订阅链接。
- 映射：`SUMMARY` → 标题；`DUE`（或 `DTSTART`）→ 截止时间；`PRIORITY` 1~4 → 紧急；`STATUS:COMPLETED` / `PERCENT-COMPLETE:100` → 已完成；`CANCELLED` 跳过。
- 导入项使用 `import:<同步源 id>:<UID 哈希>` 作为 id，重复同步不会重复创建。成功同步会移除源里已经不存在的旧导入项；失败时保留上一次成功的待办，并在右侧待办区显示失败原因。
- 只读：本地勾选/置顶会保留，但不会写回滴答清单；滴答清单里的新增、修改、删除会在下一次成功同步时反映过来。
- **限制**：滴答清单的订阅 URL 只包含有日期的任务且不包含已完成任务，不能获得无日期任务、完整优先级或完成状态，也不是双向同步。完整待办同步/写回需要官方开放平台 OAuth（要注册开发者应用），不属于这一简单方案。
- 手工待办与自动同步结果都保存在本机 WebView 的 localStorage，不跨设备同步。

## 天气

- `provider: open-meteo` 使用 `https://api.open-meteo.com/v1/forecast`，默认城市北京。
- **城市名自动获取经纬度**：在设置里修改城市名后，失焦、回车或点「查找城市」都会调用 [Open-Meteo 官方 Geocoding API](https://open-meteo.com/en/docs/geocoding-api) 自动填入经纬度；重名时（如「朝阳」）会列出候选地点供点选，无需自己填写坐标。该接口免 API Key；网络失败或无结果时会提示，仍可手动改经纬度和城市名。
- 城市名与经纬度仍保存在 `AppConfig.weather` 中，保存后立即生效；如果城市名被改、但经纬度还是北京默认值，设置页会提示点击「查找城市」。
- 保存天气设置后后端会立即触发一次天气刷新（无需等下一次周期），界面通过 `weather://updated` 更新。
- `provider: custom` 可填写 Open-Meteo **兼容**接口地址（返回 `current.temperature_2m`、`current.weather_code`、`daily.temperature_2m_max/min`）；留空时回退 Open-Meteo。
- 独立刷新周期 `refreshMinutes`（默认 60）；失败时读取本地缓存并显示“缓存”标记，无缓存时界面显示占位。
- 没有实现 IP 网络定位或系统定位：Open-Meteo 天气接口只接受经纬度，IP 定位需要接第三方服务且受代理/VPN 影响，系统定位需要额外权限；当前采用无需权限、可复现的城市名解析。

## 本地 HTTP API

默认仅监听 `127.0.0.1:18480`（回环地址）。

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/health` | 服务状态、当前模式、版本、端口 |
| GET | `/api/state` | 当前模式、生效主题/布局/强调色、Agent 状态、UI 覆盖、聚焦状态 |
| POST | `/api/agent` | 更新 Agent 状态/进度/宠物/细节与 UI 覆盖；合法请求刷新心跳 |
| POST | `/api/focus/start` | 打开聚焦倒计时并设置分钟数（1~120） |

`POST /api/agent` 使用文档约定的 snake_case 载荷（字段均可选，出现才更新；`ui_override` 整体替换，传 `{}` 清空）：

```bash
curl -X POST http://127.0.0.1:18480/api/agent \
  -H "Content-Type: application/json" \
  -d '{"agent":{"status":"working","task_title":"解析 CalDAV","progress":30,"pet_mood":"typing"},"ui_override":{"theme":"braun","accent_color":"#EA4315","layout_preset":"agent_wide"}}'
```

- `status`: `idle | working | waiting_approval | done | error`
- `pet_mood`: `sleep | typing | alert | happy`
- `progress`: 0~100 整数
- `accent_color`: 必须 `#RRGGBB`
- `task_title` ≤ 200 字符、`detail` ≤ 2000 字符
- 非法枚举、越界进度、非法颜色等返回 `400`，不会修改状态
- 任何合法 POST（包括只带 `ui_override`）都会刷新心跳；超过 `agentTimeoutSeconds`（默认 600 秒）无心跳时自动回落 `idle + sleep` 并清空 UI 覆盖

聚焦触发：

```bash
curl -X POST http://127.0.0.1:18480/api/focus/start \
  -H "Content-Type: application/json" -d '{"minutes":25,"autoStart":true}'
```

`autoStart` 省略时默认为 `true`；`false` 时只打开聚焦页并停在 `IDLE`。聚焦状态在倒计时变化时由桌面端同步给后端，`GET /api/state` 可读到。

## MCP（stdio）

`desktick --mcp` 作为独立进程启动，通过 stdio JSON-RPC 与 MCP 客户端通信，并转发到正在运行的 DeskTick 本地 HTTP 服务（所以需要先启动桌面应用）。

MCP 客户端配置示例（路径替换为实际可执行文件）：

```json
{
  "mcpServers": {
    "desktick": {
      "command": "C:/Program Files/DeskTick/DeskTick.exe",
      "args": ["--mcp"]
    }
  }
}
```

暴露的工具：

| 工具 | 参数 | 说明 |
| --- | --- | --- |
| `set_agent_status` | `status`、`task_title`、`progress`、`pet_mood`、`detail`（至少一个） | 部分更新 Agent 状态并刷新心跳 |
| `set_display_theme` | `theme`、`accent_color`、`layout_preset`（至少一个，可传 `null` 清除） | 与当前覆盖合并后提交，不影响其他覆盖项 |
| `trigger_focus_session` | `minutes`（必填，1~120）、`auto_start`（默认 `true`） | 打开并（默认）开始聚焦倒计时 |

支持 `initialize`、`notifications/initialized`、`ping`、`tools/list`、`tools/call`。`desktick --mcp` 不会启动 WebView/Tauri 窗口。

## 模拟 Agent 脚本

```bash
python scripts/mock_agent.py                 # 默认端口 18480，每隔 3 秒推送一次
python scripts/mock_agent.py --interval 1 --focus 25
python scripts/mock_agent.py --no-theme --no-reset
```

脚本依次演示 working → waiting_approval → done、主题/布局覆盖，然后复位并可选触发聚焦（要求先启动 DeskTick）。

## 构建与发布

- 本地：`pnpm tauri build`。Windows 生成 MSI 安装包（由 `tauri.windows.conf.json` 限定为 `msi`）；macOS 生成 DMG/APP。原始 `desktick.exe` 即便携版。
- GitHub Actions：
  - `.github/workflows/ci.yml`：前端 build/test 与 Windows Rust 测试。
  - `.github/workflows/release.yml`：推送 `v*` tag 或手动触发，构建 Windows（MSI）与 macOS（Apple Silicon / Intel DMG）并创建 **draft** Release；Windows 便携 exe（原始 `desktick.exe`）作为 `desktick-windows-portable` artifact 上传。
- **不使用 NSIS 安装器**：Tauri 的 currentUser NSIS 安装器在检测到已有 MSI 安装时会尝试卸载旧 MSI 再迁移，容易在权限/运行中状态下报错；按原文档 Windows 交付为 `MSI` + 便携 exe，因此本项目只发布这两者。
- macOS 构建未签名：首次打开前执行 `xattr -cr /Applications/DeskTick.app`，或对下载的 dmg 执行 `xattr -cr ~/Downloads/DeskTick_*.dmg`。
- 便携 exe 依赖系统已有 WebView2 Runtime。

## 常见问题

- **在受限终端/命令沙箱里直接运行 `src-tauri/target/.../desktick.exe` 报 `拒绝访问 (os error 5)` 或 WebView2 初始化失败？**
  DeskTick 需要写入 `%APPDATA%\DeskTick`（配置/缓存）与 WebView2 数据目录（`%LOCALAPPDATA%\com.sirun.desktick`）。
  某些命令沙箱会限制位于工作区内的可执行文件访问 AppData。可改用安装包，或从普通桌面/资源管理器启动，或把可执行文件放到工作区外再运行。
- **启动后窗口不显示？** 检查系统托盘图标；关闭窗口默认隐藏到托盘，托盘菜单“退出”才会结束进程。

## 已知限制与安全说明

- 本地 HTTP 接口无鉴权，本机任意进程均可调用；这是按文档设计的取舍，仅绑定回环地址并严格校验字段。请在可信的本机环境运行。
- CalDAV 用户名/密码以明文保存在 `config.json`（按文档要求），请使用应用专用密码并保护好本机账号。
- 飞书 / 企业微信 / 钉钉 / 滴答清单连接按各平台自带 CalDAV、Exchange ActiveSync 或订阅链接实现，不涉及开发者 API / OAuth；均为只读。企业微信 Exchange 已用真实账号实测；飞书 / 钉钉 / 滴答清单真实账号未逐一联调。服务商页面路径可能变化，请以文内官方帮助链接为准。
- 手工待办和待办自动同步结果保存在本机 WebView 的 localStorage，不跨设备同步；同步源仅支持滴答清单等订阅 URL（只读、只含有日期的任务）。
- 详细文档审查结论与实现决策见 [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md)。

## 项目结构

```text
src/
├── assets/pets/            # 4 态电子宠物 SVG
├── themes/                 # obsidian / braun / night-focus CSS 变量
├── components/             # LeftPane / CenterPane / RightPane / FocusOverlay /
│                           # SettingsModal / CalendarConnectWizard / AntiBurnOverlay（含测试）
├── stores/                 # useBoardStore / useFocusStore / useAgentStore（含测试）
├── lib/                    # api 封装、默认值、校验、时间与热键工具（含测试）
├── types/protocol.ts       # 前后端共享类型
├── App.vue / main.ts
src-tauri/
├── src/
│   ├── main.rs             # 入口与 --mcp 分流
│   ├── lib.rs              # Tauri 启动、托盘、热键、后台任务
│   ├── commands.rs         # IPC 命令
│   ├── config.rs           # AppConfig 持久化与校验
│   ├── protocol.rs         # Agent/Focus 协议与校验
│   ├── state.rs            # 共享运行期状态
│   ├── calendar_sync.rs    # ICS / CalDAV 自动发现 / RRULE / 缓存
│   ├── eas_sync.rs         # Exchange ActiveSync 只读日历（流程同步/循环日程）
│   ├── todo_sync.rs        # 待办自动同步（ICS 订阅 → 本地待办）
│   ├── weather_service.rs  # 天气与缓存
│   ├── local_server.rs     # Axum 本地 HTTP 与心跳看门狗
│   ├── mcp_bridge.rs       # stdio MCP Server
│   ├── hotkeys.rs          # 全局快捷键
│   ├── window.rs           # 多屏/置顶窗口操作
│   ├── scheduler.rs        # 周期刷新
│   └── main.rs
├── Cargo.toml / tauri.conf.json / capabilities / icons
scripts/mock_agent.py
.github/workflows/ci.yml, release.yml
docs/IMPLEMENTATION_PLAN.md
```

## License

MIT © 2026 Sirun
