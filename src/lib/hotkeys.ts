/**
 * 前端侧的快捷键解析，用于窗口内快捷键（Alt+↑/↓ 选择）与浏览器预览模式。
 * 系统级全局快捷键由 Rust 注册，默认只有 Alt+F 与 Alt+P。
 */

export interface ParsedHotkey {
  alt: boolean;
  ctrl: boolean;
  shift: boolean;
  meta: boolean;
  key: string;
}

const KEY_ALIASES: Record<string, string> = {
  up: "arrowup",
  down: "arrowdown",
  left: "arrowleft",
  right: "arrowright",
  space: " ",
  esc: "escape",
  enter: "enter",
  tab: "tab",
  backspace: "backspace",
  delete: "delete",
  home: "home",
  end: "end",
  pageup: "pageup",
  pagedown: "pagedown",
};

function normalizeKey(raw: string): string {
  const key = raw.trim().toLowerCase();
  return KEY_ALIASES[key] ?? key;
}

export function normalizeEventKey(key: string): string {
  return key.toLowerCase();
}

export function parseHotkey(input: string): ParsedHotkey | null {
  const parts = input
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) return null;

  const rawKey = parts.pop() as string;
  const parsed: ParsedHotkey = {
    alt: false,
    ctrl: false,
    shift: false,
    meta: false,
    key: normalizeKey(rawKey),
  };

  for (const part of parts) {
    switch (part.toLowerCase()) {
      case "alt":
      case "option":
        parsed.alt = true;
        break;
      case "ctrl":
      case "control":
        parsed.ctrl = true;
        break;
      case "shift":
        parsed.shift = true;
        break;
      case "meta":
      case "cmd":
      case "command":
      case "super":
      case "win":
        parsed.meta = true;
        break;
      default:
        return null;
    }
  }
  return parsed;
}

export function matchesHotkeyEvent(event: KeyboardEvent, input: string): boolean {
  const parsed = parseHotkey(input);
  if (!parsed) return false;
  if (
    event.altKey !== parsed.alt ||
    event.ctrlKey !== parsed.ctrl ||
    event.shiftKey !== parsed.shift ||
    event.metaKey !== parsed.meta
  ) {
    return false;
  }
  return normalizeEventKey(event.key) === parsed.key;
}
