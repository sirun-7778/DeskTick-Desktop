#!/usr/bin/env python3
"""DeskTick 本地模拟 Agent。

演示内容：
  - Agent 状态 / 任务标题 / 进度 / 宠物情绪；
  - UI 覆盖（主题、强调色、布局）联动，以及恢复默认；
  - 可选触发一次聚焦倒计时。

用法：
    python scripts/mock_agent.py
    python scripts/mock_agent.py --interval 1 --port 18480
    python scripts/mock_agent.py --focus 25 --no-theme
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.request

DEFAULT_PORT = 18480

AGENT_TIMELINE = [
    {
        "agent": {
            "status": "working",
            "task_title": "解析 CalDAV 日历时间范围",
            "progress": 30,
            "pet_mood": "typing",
        }
    },
    {
        "agent": {
            "status": "working",
            "task_title": "渲染 1280x480 三栏视图",
            "progress": 75,
            "pet_mood": "typing",
        }
    },
    {
        "agent": {
            "status": "waiting_approval",
            "task_title": "请求确认修改配置文件",
            "progress": 90,
            "pet_mood": "alert",
        }
    },
    {
        "agent": {
            "status": "done",
            "task_title": "本轮任务已全部完成",
            "progress": 100,
            "pet_mood": "happy",
        }
    },
]

THEME_PAYLOAD = {
    "ui_override": {
        "theme": "night-focus",
        "accent_color": "#00E599",
        "layout_preset": "agent_wide",
    }
}

RESET_PAYLOAD = {
    "agent": {
        "status": "idle",
        "task_title": "",
        "progress": 0,
        "pet_mood": "sleep",
    },
    "ui_override": {},
}


def post_json(url: str, payload: dict, timeout: float = 3.0) -> tuple[int, str]:
    data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    request = urllib.request.Request(
        url,
        data=data,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read().decode("utf-8", errors="replace")
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", errors="replace")
    except urllib.error.URLError as exc:
        raise SystemExit(f"无法连接 {url}：{exc.reason}。请先启动 DeskTick 桌面端。") from exc


def main() -> int:
    parser = argparse.ArgumentParser(description="DeskTick 模拟 Agent 推送脚本")
    parser.add_argument("--port", type=int, default=DEFAULT_PORT, help="本地 HTTP 端口（默认 18480）")
    parser.add_argument("--interval", type=float, default=3.0, help="每一步之间的间隔秒数")
    parser.add_argument("--no-theme", action="store_true", help="不演示主题/布局覆盖")
    parser.add_argument("--no-reset", action="store_true", help="不发送最后的复位载荷")
    parser.add_argument("--focus", type=int, default=None, help="附带触发一次 N 分钟聚焦会话（1~120）")
    args = parser.parse_args()

    agent_url = f"http://127.0.0.1:{args.port}/api/agent"
    focus_url = f"http://127.0.0.1:{args.port}/api/focus/start"

    steps: list[dict] = [payload for payload in AGENT_TIMELINE]
    if not args.no_theme:
        steps.append(THEME_PAYLOAD)
    if not args.no_reset:
        steps.append(RESET_PAYLOAD)

    failed = False
    for index, payload in enumerate(steps, start=1):
        status, body = post_json(agent_url, payload)
        failed = failed or status >= 400
        print(f"[{index}/{len(steps)}] POST {agent_url} -> {status} {body[:200]}")
        if index < len(steps):
            time.sleep(args.interval)

    if args.focus is not None:
        if not 1 <= args.focus <= 120:
            print("--focus 必须在 1~120 之间", file=sys.stderr)
            return 2
        status, body = post_json(focus_url, {"minutes": args.focus, "autoStart": True})
        failed = failed or status >= 400
        print(f"[focus] POST {focus_url} -> {status} {body[:200]}")

    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
