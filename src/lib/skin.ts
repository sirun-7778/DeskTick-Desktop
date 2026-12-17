import type { SkinId, SourceKey } from "@/types/protocol";

export interface SkinUi {
  divider: string;
  subDivider: string;
  textMain: string;
  textMuted: string;
  clockText: string;
  accentText: string;
  accentHex: string;
  brandDot: string;
  modePill: string;
  weatherCard: string;
  chipBtn: string;
  listItem: string;
  activeCard: string;
  badge: string;
  sourceTag: string;
  progressTrack: string;
  progressBar: string;
  sunColor: string;
  cloudColor: string;
  snowColor: string;
  dotBg: string;
  tempNowText: string;
  tempSubText: string;
  tempLabelText: string;
}

export interface SkinDefinition {
  label: string;
  footerName: string;
  accentHex: string;
  accentSoft: string;
  accentGlow: string;
  onAccent: string;
  ui: SkinUi;
  sourceColors: Record<SourceKey, string>;
}

export const SKIN_ORDER: SkinId[] = ["eink", "braun", "cyber"];

/** 三套 UI 皮肤：样式来自用户提供的 desktick_3_ui.html。 */
export const SKINS: Record<SkinId, SkinDefinition> = {
  eink: {
    label: "1. 纸感墨水护眼 (E-Ink)",
    footerName: "风格 1：纸感墨水护眼 (E-Ink)",
    accentHex: "#4A7058",
    accentSoft: "rgba(74, 112, 88, 0.16)",
    accentGlow: "rgba(74, 112, 88, 0.35)",
    onAccent: "#F4F1EA",
    sourceColors: {
      wecom: "#3B6E8C",
      feishu: "#4A7058",
      dingtalk: "#B45309",
      dida: "#2A8C82",
      personal: "#6B4C7A",
    },
    ui: {
      divider: "border-[#C9C4B8]",
      subDivider: "border-[#1C1C1A]/15",
      textMain: "text-[#1C1C1A]",
      textMuted: "text-[#5A5952]",
      clockText: "text-[#1C1C1A]",
      accentText: "text-[#3F624D]",
      accentHex: "#4A7058",
      brandDot: "bg-[#4A7058]",
      modePill: "bg-[#4A7058]/15 text-[#2F4B3A] border border-[#4A7058]/30",
      weatherCard: "bg-[#E2DDD3] border-[#1C1C1A]/20",
      chipBtn: "bg-[#1C1C1A]/8 hover:bg-[#1C1C1A]/15 text-[#1C1C1A]",
      listItem: "bg-[#F4F1EA] border-[#1C1C1A]/15",
      activeCard: "bg-[#F9F7F2] border-[#4A7058]",
      badge: "bg-[#1C1C1A]/8 text-[#1C1C1A]",
      sourceTag: "bg-[#1C1C1A]/10 text-[#2E2D29]",
      progressTrack: "bg-[#1C1C1A]/15",
      progressBar: "bg-[#4A7058]",
      sunColor: "#C27803",
      cloudColor: "#5A5952",
      snowColor: "#4A7058",
      dotBg: "#E2DDD3",
      tempNowText: "#1C1C1A",
      tempSubText: "#4B4A44",
      tempLabelText: "#6A6860",
    },
  },
  braun: {
    label: "2. 博朗工业极简 (Braun)",
    footerName: "风格 2：博朗工业极简 (Braun)",
    accentHex: "#FF5A1F",
    accentSoft: "rgba(255, 90, 31, 0.16)",
    accentGlow: "rgba(255, 90, 31, 0.35)",
    onAccent: "#180B05",
    sourceColors: {
      wecom: "#60A5FA",
      feishu: "#34D399",
      dingtalk: "#FF5A1F",
      dida: "#22D3EE",
      personal: "#A1A1AA",
    },
    ui: {
      divider: "border-[#27292E]",
      subDivider: "border-white/10",
      textMain: "text-[#F4F4F5]",
      textMuted: "text-[#9CA3AF]",
      clockText: "text-white",
      accentText: "text-[#FF5A1F]",
      accentHex: "#FF5A1F",
      brandDot: "bg-[#FF5A1F]",
      modePill: "bg-[#FF5A1F]/15 text-[#FF7A47] border border-[#FF5A1F]/35",
      weatherCard: "bg-[#1A1C20] border-[#2C2F36]",
      chipBtn: "bg-white/10 hover:bg-white/15 text-zinc-200",
      listItem: "bg-[#1B1D21] border-[#282B32]",
      activeCard: "bg-[#211C1A] border-[#FF5A1F]",
      badge: "bg-[#262930] text-zinc-200",
      sourceTag: "bg-black/40 text-zinc-300",
      progressTrack: "bg-black/50",
      progressBar: "bg-[#FF5A1F]",
      sunColor: "#FF5A1F",
      cloudColor: "#71717A",
      snowColor: "#E4E4E7",
      dotBg: "#1A1C20",
      tempNowText: "#FFFFFF",
      tempSubText: "#D4D4D8",
      tempLabelText: "#71717A",
    },
  },
  cyber: {
    label: "3. 赛博霓虹玻璃 (Cyber)",
    footerName: "风格 3：赛博霓虹玻璃 (Cyber)",
    accentHex: "#22D3EE",
    accentSoft: "rgba(34, 211, 238, 0.16)",
    accentGlow: "rgba(34, 211, 238, 0.35)",
    onAccent: "#06131F",
    sourceColors: {
      wecom: "#38BDF8",
      feishu: "#34D399",
      dingtalk: "#FBBF24",
      dida: "#A78BFA",
      personal: "#E879F9",
    },
    ui: {
      divider: "border-cyan-400/20",
      subDivider: "border-cyan-400/15",
      textMain: "text-slate-50",
      textMuted: "text-slate-400",
      clockText: "text-cyan-200",
      accentText: "text-cyan-300",
      accentHex: "#22D3EE",
      brandDot: "bg-fuchsia-400 shadow-[0_0_10px_#E879F9]",
      modePill: "bg-cyan-400/15 text-cyan-200 border border-cyan-400/40",
      weatherCard: "bg-indigo-950/45 border-cyan-400/30",
      chipBtn: "bg-cyan-400/15 hover:bg-cyan-400/25 text-cyan-200",
      listItem: "bg-white/[0.04] border-cyan-400/15",
      activeCard: "bg-gradient-to-br from-cyan-500/15 to-fuchsia-500/15 border-cyan-300/70",
      badge: "bg-fuchsia-500/20 text-fuchsia-200 border border-fuchsia-400/30",
      sourceTag: "bg-cyan-400/15 text-cyan-200",
      progressTrack: "bg-black/50",
      progressBar: "bg-gradient-to-r from-cyan-400 to-fuchsia-400",
      sunColor: "#FDE047",
      cloudColor: "#94A3B8",
      snowColor: "#67E8F9",
      dotBg: "#0D0924",
      tempNowText: "#FFFFFF",
      tempSubText: "#CBD5E1",
      tempLabelText: "#64748B",
    },
  },
};

export function isSkinId(value: unknown): value is SkinId {
  return typeof value === "string" && SKIN_ORDER.includes(value as SkinId);
}
