# DeskTick

> 开箱即用、零折腾的 1280×480 桌面副屏时间与日程看板 — Tauri v2 + Vue 3 + TypeScript + Tailwind CSS + Rust

DeskTick 以 `1280×480`（8:3 超宽幅）为基准画布：**左栏 320px 实时时钟 + 动态天气 + ±2h 温度趋势**，**中栏 480px 所有日程全景**，**右栏 480px 今日日程执行视角**。只依赖公开天气数据与标准日历协议（CalDAV / ICS / Exchange ActiveSync），不要求开发者 API、OAuth、环境变量或本地钩子。

![DeskTick 1280×480 主界面](docs/screenshots/dashboard.png)

## 功能一览

- **三栏 320 / 480 / 480**：超大等宽数字时钟、Work / Student 双模式、动态天气 SVG 动画、±2h 平滑贝塞尔温度曲线（当前点呼吸高亮）。
- **六套 UI 皮肤**：纸感墨水护眼（E-Ink）、博朗工业极简（Braun）、赛博霓虹玻璃（Cyber），以及国风山水系列的 **天青烟雨（Qinghua）、十里桃源（Peach）、月白琉璃（Bamboo）**；设置里一键切换，整张看板、天气卡片、日程卡片与曲线同步换肤。
- **天气**：Open-Meteo 免 Key 接口；当前天气、今日最高/最低、空气质量（US AQI）和五个逐小时温度点（−2h / −1h / 现在 / +1h / +2h）；离线回退本地缓存。
- **所有日程**：飞书、企业微信、钉钉、滴答清单与其他 CalDAV/ICS 多源聚合；顶部来源筛选胶囊（全部 / 企微 / 飞书 / 钉钉 / 滴答清单，**个人/课表只在学生模式显示**）；按日期分组滚动，展开今天起 30 天；来源色条随皮肤映射。
- **今日日程**：正在进行项发光 + 实时进度条 + 剩余分钟数；已结束项弱化；即将开始项倒计时；顶部剩余场次与下一场统计徽章。
- **设置**：场景模式、界面皮肤选择器（六套）、天气城市（自动地理编码）、日历源（连接向导、编辑、启用、来源色标）、窗口与多屏。
- **托盘常驻**：关闭窗口隐藏到托盘，托盘可显示、打开设置、退出。
- **明确砍掉**：个人待办同步/待办列表、AI Agent HTTP 接口与 MCP（`/api/agent`、`--mcp`、`/health` 等）、聚焦倒计时、电子宠物、旧的主题/布局切换、夜间休眠/像素偏移与全局快捷键。

## 快速开始

前置条件：

- Node.js 20.19+（推荐 22 LTS）与 pnpm 11
- Rust stable（rustup 默认工具链）
- Tauri 系统依赖：Windows 需 MSVC Build Tools + WebView2 Runtime；macOS 需 Xcode Command Line Tools

```bash
pnpm install
pnpm tauri dev        # 启动完整桌面应用（Vue + Rust）
```

只想看界面可以 `pnpm dev`：不启动 Rust 后端，前端使用 mock 数据（存在 localStorage），方便调 UI。

```bash
pnpm test             # Vitest 前端单元/组件测试
pnpm test:rust        # cargo test（Rust 单元测试）
pnpm build            # vue-tsc + vite build
pnpm tauri build      # 生成安装包（本机平台；仅在你明确要打包时运行）
```

## 使用说明

- 点击左上角 **WORK MODE / STUDENT MODE** 模式胶囊切换场景（也可在设置里选默认值），立即保存到配置。
- 中栏来源筛选：工作模式显示 `全部 / 企微 / 飞书 / 钉钉 / 滴答清单` 五个按钮；切到学生模式才额外出现 `个人/课表`。若在学生模式选中了 `个人/课表` 再切回工作模式，筛选会自动回到「全部」。
- 设置 → **场景与界面皮肤 → 界面皮肤** 可以在六套皮肤之间切换：1. 纸感墨水护眼、2. 博朗工业极简、3. 赛博霓虹玻璃、4. 天青烟雨、5. 十里桃源、6. 月白琉璃；保存后立即换肤，并写入配置 `skin`（默认 `eink`）。
- 左上角 **DeskTick 旁边的小设置按钮**（或系统托盘 → 设置）打开设置。
- 天气卡片右上角「刷新天气」立即拉取当前天气、±2h 温度与空气质量。
- 中栏顶部可用「全部 / 企微 / 飞书 / 钉钉 / 个人/课表」筛选日程；某日历源失败时右上角显示 `⚠ N 源异常`，悬停可看原因。
- 右栏自动按当前时间计算今日日程状态（已结束 / 正在进行 / 即将开始）。
- 窗口默认无边框（`resizable: true`，可按画布 1280×480 等比缩放）；**按住左上品牌文字 / 时钟区 / 中右栏标题或其它非滚动空白区域即可拖动窗口**，在滚动列表内按住则保留列表滚动；可在设置中选择目标显示器全屏、窗口置顶。
- 关闭窗口默认隐藏到托盘，托盘菜单的“退出”才会结束进程。

### 数据与缓存位置

- 配置：Windows `%APPDATA%\DeskTick\config.json`；macOS `~/Library/Application Support/DeskTick/config.json`；Linux `~/.config/desktick/config.json`
- 日程缓存 `cache_schedule.json`、天气缓存 `cache_weather.json` 与配置文件同目录；同步失败保留上次成功缓存
- 不再有 `localStorage` 待办数据，也不再启动本地 HTTP 服务

## 日历与日程连接

设置 → 日历与日程 → **连接日历**。不需要开发者账号、AppID 或平台 API，按向导填日历应用自己给出的信息即可。可以连接多个来源，也可以随时暂停或删除。

| 应用 | 你只需要准备 | 在哪里获取 |
| --- | --- | --- |
| 飞书日历 | 用户名 + 专用密码（服务器地址已预填） | 飞书桌面端 头像 → 设置 → 日历 → CalDAV 同步 → 选择设备 → 生成 |
| 企业微信 | 账号 / 用户名 + 专用密码（服务器已预填 `wecom.work`） | 企业微信 头像 → 设置 → 日程 → 同步至其他日历 → 复制账号 → 点击「获取密码」（页面显示 Exchange 账户） |
| 钉钉日历 | 用户名 + 专用密码（服务器地址已预填 `calendar.dingtalk.com`） | 钉钉 日历 → 日历设置 → 同步 → CalDAV 同步 → 进入配置 → 选择设备 → 生成 |
| 滴答清单 | 「订阅滴答清单」生成的 URL | 滴答清单桌面端 头像 → 设置 → 关联与导入 → 其他 → 订阅滴答清单 → 获取 URL |
| 其他日历 | `.ics` 订阅链接，或 CalDAV 的服务器地址 + 账号 + 密码 | 对应日历应用的订阅 / 同步设置 |

- 飞书 / 钉钉使用日历应用自带的 CalDAV 同步：用户填写向导里的服务器地址、用户名和专用密码后，DeskTick 会用标准 CalDAV 自动发现（PROPFIND 查找账号下的日历）并读取支持 VEVENT 的日历，不需要普通用户再去找具体日历 URL。自动发现失败时也兼容完整的 CalDAV 日历地址。
- 企业微信「同步至其他日历」页面给出的是 **Exchange 账户**（服务器 `wecom.work`、账号、专用密码）。DeskTick 实现了最小的 Exchange ActiveSync 只读客户端（Provision → FolderSync → Sync）；旧配置的 `caldav.wecom.work` 会自动迁移为 Exchange。
- 滴答清单走它自己生成的「订阅滴答清单」链接，作为 ICS 订阅只读拉取；不包含无日期条目或已完成条目。
- 所有日程从今天起读取 30 天；右栏只展示今天。
- 支持 `DTSTART` / `DTEND` / `DURATION`、`VALUE=DATE`、`TZID`、UTC 时间、`RRULE` 的 `FREQ`(DAILY/WEEKLY/MONTHLY/YEARLY)、`INTERVAL`、`COUNT`、`UNTIL`、`BYDAY`（含 MONTHLY/YEARLY 的序号写法如 `1MO`、`-1FR`）、`BYMONTHDAY`、`BYMONTH`，以及 `EXDATE`。不支持 `RECURRENCE-ID` 覆盖、`BYSETPOS`、`BYWEEKNO` 等高级 RRULE。
- 缓存按源保存：某个源失败时保留它上一次成功的日程并显示错误提示；其余源继续更新。连接失败时设置页会直接显示原因。
- 设置中可为每个日历源选择来源色标（企微 / 飞书 / 钉钉 / 滴答清单 / 个人课表），对应中栏筛选胶囊；旧配置会按名称/地址自动推断。
- 「日历来源色标」下拉现在**直接显示在每条日历源下方**，不需要先点「编辑」；点「编辑」只展开名称、同步周期、地址与账号密码。修改色标后点底部「保存」即可立即应用到主界面的筛选圆点与日程来源色条。
- 滴答清单的订阅来源固定归入「滴答清单」筛选；旧版本把滴答来源记为 personal 的配置会按名称自动迁移为滴答色标。
- 需要用户先在自己已登录的日历应用里生成专用密码/订阅链接，然后填进 DeskTick；DeskTick 不保存用户的平台主密码。

官方步骤参考：[飞书：设置本地系统日历与飞书日历之间的同步](https://www.feishu.cn/hc/zh-CN/articles/360043178673)、[企业微信：企业微信日程同步到其他日历](https://open.work.weixin.qq.com/help2/pc/20223)、[滴答清单：企业微信、钉钉、飞书等日历](https://help.dida365.com/articles/7190959806838996992)、[滴答清单：在第三方日历中订阅滴答清单](https://help.dida365.com/articles/6950000444106080256)。

## 天气

- 来源为 [Open-Meteo](https://open-meteo.com/) 的免 Key 接口：
  - `api.open-meteo.com/v1/forecast`：当前气温、天气代码、今日最高/最低、逐小时温度
  - `air-quality-api.open-meteo.com/v1/air-quality`：当前 US AQI（失败时不阻挡天气）
- 城市名通过 Open-Meteo Geocoding 自动解析经纬度：输入城市名后失焦、回车或点「查找城市」，同名候选可点选；也可手动改经纬度、刷新周期。
- 天气代码映射为五种动画：`sunny / rainy / snowy / cloudy / storm`（WMO 0–99）。
- 五个温度点取当前小时前后各 2 个整点（−2h…+2h）；数据来自 Open-Meteo 返回的小时序列；缺失时曲线退化为当前温度水平线。
- 天气缓存写入 `cache_weather.json`；接口失败时回退上次缓存（`fromCache` 标记）。

## 六套 UI 皮肤

| `skin` | 名称 | 风格 |
| --- | --- | --- |
| `eink`（默认） | 1. 纸感墨水护眼（E-Ink） | 暖纸底色 + 墨绿强调色，适合白天/护眼 |
| `braun` | 2. 博朗工业极简（Braun） | 深灰机身 + 博朗橙强调色，工业仪器感 |
| `cyber` | 3. 赛博霓虹玻璃（Cyber） | 深紫渐变 + 青/品红霓虹，玻璃质感 |
| `qinghua` | 4. 天青烟雨 · 青绿山水 | 青绿山水渐变、宣纸肌理、远山剪影、瑞雪/和风天气文案与诗签 |
| `peach` | 5. 十里桃源 · 暖粉朝霞 | 暖粉朝霞渐变、桃花飘落动画、远山剪影与国风衬线字体 |
| `bamboo` | 6. 月白琉璃 · 清雅竹韵 | 月白竹青渐变、宣纸肌理、远山剪影与诗签页脚 |

| 纸感墨水 E-Ink | 博朗工业 Braun | 赛博霓虹 Cyber |
| --- | --- | --- |
| ![E-Ink](docs/screenshots/dashboard.png) | ![Braun](docs/screenshots/skin-braun.png) | ![Cyber](docs/screenshots/skin-cyber.png) |

国风山水系列来自 `desktick_3_ui (1).html`：

| 天青烟雨 Qinghua | 十里桃源 Peach | 月白琉璃 Bamboo |
| --- | --- | --- |
| ![Qinghua](docs/screenshots/skin-qinghua.png) | ![Peach](docs/screenshots/skin-peach.png) | ![Bamboo](docs/screenshots/skin-bamboo.png) |

前 3 套来自 `desktick_3_ui.html`；后 3 套具有宣纸微肌理、远山 SVG、国风衬线标题（Noto Serif SC → 系统宋体 fallback）、诗签与天气文案（如「和风丽日 / 云卷云舒」），十里桃源额外有桃花飘落动画。全部共用同一套 1280×480 结构和真实数据逻辑：
色板、分隔线、天气卡片、天气 SVG 颜色、温度曲线、日程/活动卡片、进度条、来源色条和徽章都随 `skin` 变化；
左下角显示当前皮肤名，设置中可随时切换，旧配置没有 `skin` 字段时自动使用 E-Ink。

## 测试与构建

- 前端：`pnpm test`（Vitest）；`pnpm build`（`vue-tsc --noEmit` + Vite + Tailwind 4）
- 后端：`cargo test --manifest-path src-tauri/Cargo.toml`
- 本地开发：`pnpm dev`（Vite，端口 1420）；完整桌面：`pnpm tauri dev`
- GitHub Actions：`.github/workflows/ci.yml`（前端 build/test；Windows Rust tests）；`.github/workflows/release.yml`（tag/手动触发的 draft Release）
- Tauri 窗口：`1280×480`、`decorations: false`，内容在可用区域内按 8:3 等比缩放；设置可选目标显示器全屏 / 窗口置顶。

## 常见问题

- **在受限终端/命令沙箱里直接运行 `src-tauri/target/.../desktick.exe` 报拒绝访问或 WebView2 初始化失败？**
  DeskTick 需要写入 `%APPDATA%\DeskTick`（配置/缓存）与 WebView2 数据目录（`%LOCALAPPDATA%\com.sirun.desktick`）。某些命令沙箱会限制位于工作区内的可执行文件访问 AppData；可改用安装包、从普通桌面启动，或把可执行文件放到工作区外再运行。
- **启动后窗口不显示？** 检查系统托盘图标；关闭窗口默认隐藏到托盘，托盘菜单“退出”才会结束进程。
- **无边框窗口怎么移动？** 按住左上 `DeskTick` 品牌文字、时钟区域、中栏/右栏标题或其它非滚动空白处拖动（鼠标会变成抓手）。日程滚动列表内部用于滚动，不会触发窗口拖动。也可直接在设置中选目标显示器全屏定位；窗口仍可拖动边缘缩放。

## 已知限制与安全说明

- CalDAV / Exchange 的用户名与专用密码以明文保存在 `config.json`，请使用应用专用密码并保护好本机账号。
- 飞书 / 企业微信 / 钉钉 / 滴答清单连接按各平台自带 CalDAV、Exchange ActiveSync 或订阅链接实现，不涉及开发者 API / OAuth；均为只读。企业微信 Exchange 已用真实账号实测；飞书 / 钉钉 / 滴答清单真实账号未逐一联调，服务商页面路径可能变化。
- 滴答清单订阅只包含有日期的任务；所有平台的日历连接只读取 `VEVENT`，不会读取平台待办/任务，也不会写回。
- 详细历史决策见 [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md)。

## 项目结构

```text
src/
├── App.vue                 # 1280×480 三栏主界面（Tailwind + 参考 UI）
├── style.css               # Tailwind 入口、字体与天气/进度动画
├── components/
│   ├── SettingsModal.vue   # 场景模式 / 六套界面皮肤 / 天气 / 日历源 / 窗口与多屏
│   └── CalendarConnectWizard.vue  # 飞书、企业微信、钉钉、滴答清单、ICS、CalDAV
├── stores/useBoardStore.ts # 配置 + 日程缓存 + 天气
├── lib/
│   ├── api.ts              # Tauri invoke / 事件 / 浏览器 mock
│   ├── schedule.ts         # 来源色标、日期分组、今日状态与进度/倒计时
│   ├── weather.ts          # 天气代码映射、AQI、±2h 曲线
│   ├── skin.ts             # 六套皮肤（E-Ink / Braun / Cyber / Qinghua / Peach / Bamboo）的类名与色板
│   ├── defaults.ts         # 默认配置
│   └── validation.ts       # 设置校验
├── themes/obsidian.css     # 设置弹窗沿用的深色 CSS 变量
└── types/protocol.ts       # 前后端共享类型
src-tauri/src/
├── config.rs               # AppConfig、SourceKey、旧 mode 迁移、校验/缓存
├── calendar_sync.rs        # CalDAV / ICS / 30 天日程聚合、RRULE、来源色标
├── eas_sync.rs             # 企业微信 Exchange ActiveSync 只读客户端
├── weather_service.rs      # Open-Meteo 天气 + 逐小时窗口 + AQI + 缓存
├── commands.rs             # Tauri 命令
├── scheduler.rs            # 启动后每 60 秒按周期刷新
├── state.rs / window.rs    # 运行态与多屏/置顶
└── lib.rs / main.rs        # Tauri 启动、托盘
docs/IMPLEMENTATION_PLAN.md # 历史方案与决策记录
```

## License

MIT
