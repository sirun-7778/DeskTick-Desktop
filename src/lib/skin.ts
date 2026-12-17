import type { SkinId, SourceKey, WeatherKey } from "@/types/protocol";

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
  mountainFar?: string;
  mountainMid?: string;
  mountainNear?: string;
}

export interface SkinDefinition {
  label: string;
  footerName: string;
  accentHex: string;
  accentSoft: string;
  accentGlow: string;
  onAccent: string;
  /** 国风山水系列：衬线中文、宣纸肌理、远山剪影、诗签与花瓣。 */
  guofeng?: boolean;
  poemTag?: string;
  footerPoem?: string;
  modeLabels?: { work: string; student: string };
  weatherCopy?: Record<WeatherKey, { desc: string; tip: string }>;
  stageBackground?: string;
  ui: SkinUi;
  sourceColors: Record<SourceKey, string>;
}

export const SKIN_ORDER: SkinId[] = ["eink", "braun", "cyber", "qinghua", "peach", "bamboo"];

const GUOFENG_WEATHER_COPY: Record<WeatherKey, { desc: string; tip: string }> = {
  sunny: { desc: "和风丽日", tip: "阳光温柔 · 宜静心专注" },
  rainy: { desc: "烟雨霏霏", tip: "微雨轻润 · 出门记得带伞" },
  snowy: { desc: "瑞雪轻扬", tip: "寒意渐浓 · 注意添衣保暖" },
  cloudy: { desc: "云卷云舒", tip: "天光柔和 · 护眼舒心时段" },
  storm: { desc: "风起云涌", tip: "暂避户外 · 静候雨过天晴" },
};

const GUOFENG_STAGE_BG =
  "radial-gradient(circle at 20% 10%, rgba(244, 184, 196, 0.18), transparent 45%), radial-gradient(circle at 80% 90%, rgba(167, 210, 203, 0.2), transparent 50%), #F2EFE9";

const GUOFENG_SOURCE_COLORS: Record<SourceKey, string> = {
  wecom: "#6B9AB8",
  feishu: "#6BA38D",
  dingtalk: "#D49A6A",
  dida: "#5AA6A8",
  personal: "#A882B0",
};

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
  qinghua: {
    label: "4. 天青烟雨 · 青绿山水",
    footerName: "4. 天青烟雨 · 青绿山水",
    accentHex: "#4E827E",
    accentSoft: "rgba(78, 130, 126, 0.16)",
    accentGlow: "rgba(78, 130, 126, 0.35)",
    onAccent: "#F6F9F8",
    guofeng: true,
    poemTag: "天青烟雨",
    footerPoem: "天青色等烟雨 · 岁月静好",
    modeLabels: { work: "雅致办公", student: "静心研学" },
    weatherCopy: GUOFENG_WEATHER_COPY,
    stageBackground: GUOFENG_STAGE_BG,
    sourceColors: GUOFENG_SOURCE_COLORS,
    ui: {
      divider: "border-[#4E827E]/15",
      subDivider: "border-[#4E827E]/12",
      textMain: "text-[#213635]",
      textMuted: "text-[#5A7573]",
      clockText: "text-[#213635]",
      accentText: "text-[#3C736F]",
      accentHex: "#4E827E",
      brandDot: "bg-[#4E827E]",
      modePill: "bg-[#4E827E]/12 text-[#2E5E5B] border border-[#4E827E]/25",
      weatherCard: "bg-white/62 border-[#4E827E]/20 shadow-sm",
      chipBtn: "bg-[#4E827E]/10 hover:bg-[#4E827E]/18 text-[#2E5E5B]",
      listItem: "bg-white/60 border-[#4E827E]/12 hover:bg-white/75",
      activeCard: "bg-white/80 border-[#4E827E]/45",
      badge: "bg-[#4E827E]/12 text-[#2E5E5B]",
      sourceTag: "bg-[#4E827E]/10 text-[#356360]",
      progressTrack: "bg-[#4E827E]/15",
      progressBar: "bg-gradient-to-r from-[#5B948F] to-[#87B8B3]",
      sunColor: "#E5A952",
      cloudColor: "#8FB0AC",
      snowColor: "#FFFFFF",
      dotBg: "#FFFFFF",
      tempNowText: "#213635",
      tempSubText: "#4F6B69",
      tempLabelText: "#728C8A",
      mountainFar: "rgba(130, 174, 170, 0.22)",
      mountainMid: "rgba(98, 148, 144, 0.20)",
      mountainNear: "rgba(72, 122, 118, 0.16)",
    },
  },
  peach: {
    label: "5. 十里桃源 · 暖粉朝霞",
    footerName: "5. 十里桃源 · 暖粉朝霞",
    accentHex: "#D67D86",
    accentSoft: "rgba(214, 125, 134, 0.16)",
    accentGlow: "rgba(214, 125, 134, 0.35)",
    onAccent: "#FFF9F5",
    guofeng: true,
    poemTag: "十里桃源",
    footerPoem: "人面桃花相映红 · 温柔向暖",
    modeLabels: { work: "雅致办公", student: "静心研学" },
    weatherCopy: GUOFENG_WEATHER_COPY,
    stageBackground: GUOFENG_STAGE_BG,
    sourceColors: GUOFENG_SOURCE_COLORS,
    ui: {
      divider: "border-[#D67D86]/18",
      subDivider: "border-[#D67D86]/14",
      textMain: "text-[#4A2C2E]",
      textMuted: "text-[#8C6568]",
      clockText: "text-[#4A2C2E]",
      accentText: "text-[#C86670]",
      accentHex: "#D67D86",
      brandDot: "bg-[#D67D86]",
      modePill: "bg-[#D67D86]/14 text-[#A94E58] border border-[#D67D86]/28",
      weatherCard: "bg-white/65 border-[#D67D86]/22 shadow-sm",
      chipBtn: "bg-[#D67D86]/12 hover:bg-[#D67D86]/20 text-[#A94E58]",
      listItem: "bg-white/65 border-[#D67D86]/15 hover:bg-white/80",
      activeCard: "bg-white/85 border-[#D67D86]/48",
      badge: "bg-[#D67D86]/14 text-[#A94E58]",
      sourceTag: "bg-[#D67D86]/12 text-[#9E4E56]",
      progressTrack: "bg-[#D67D86]/16",
      progressBar: "bg-gradient-to-r from-[#D67D86] to-[#F0A89E]",
      sunColor: "#EDA16B",
      cloudColor: "#D6B6B8",
      snowColor: "#FFFFFF",
      dotBg: "#FFFFFF",
      tempNowText: "#4A2C2E",
      tempSubText: "#82585B",
      tempLabelText: "#A67C7F",
      mountainFar: "rgba(232, 174, 178, 0.24)",
      mountainMid: "rgba(218, 150, 158, 0.20)",
      mountainNear: "rgba(198, 126, 136, 0.14)",
    },
  },
  bamboo: {
    label: "6. 月白琉璃 · 清雅竹韵",
    footerName: "6. 月白琉璃 · 清雅竹韵",
    accentHex: "#6A8E6F",
    accentSoft: "rgba(106, 142, 111, 0.16)",
    accentGlow: "rgba(106, 142, 111, 0.35)",
    onAccent: "#F9FAF7",
    guofeng: true,
    poemTag: "月白琉璃",
    footerPoem: "清风徐来竹影动 · 宁静致远",
    modeLabels: { work: "雅致办公", student: "静心研学" },
    weatherCopy: GUOFENG_WEATHER_COPY,
    stageBackground: GUOFENG_STAGE_BG,
    sourceColors: GUOFENG_SOURCE_COLORS,
    ui: {
      divider: "border-[#6A8E6F]/16",
      subDivider: "border-[#6A8E6F]/12",
      textMain: "text-[#283B2B]",
      textMuted: "text-[#5C7560]",
      clockText: "text-[#283B2B]",
      accentText: "text-[#4F7855]",
      accentHex: "#6A8E6F",
      brandDot: "bg-[#6A8E6F]",
      modePill: "bg-[#6A8E6F]/14 text-[#3F6344] border border-[#6A8E6F]/26",
      weatherCard: "bg-white/64 border-[#6A8E6F]/20 shadow-sm",
      chipBtn: "bg-[#6A8E6F]/12 hover:bg-[#6A8E6F]/20 text-[#3F6344]",
      listItem: "bg-white/62 border-[#6A8E6F]/14 hover:bg-white/78",
      activeCard: "bg-white/82 border-[#6A8E6F]/45",
      badge: "bg-[#6A8E6F]/13 text-[#3F6344]",
      sourceTag: "bg-[#6A8E6F]/11 text-[#436848]",
      progressTrack: "bg-[#6A8E6F]/16",
      progressBar: "bg-gradient-to-r from-[#6A8E6F] to-[#9ABFA0]",
      sunColor: "#E2B45E",
      cloudColor: "#A3BAA6",
      snowColor: "#FFFFFF",
      dotBg: "#FFFFFF",
      tempNowText: "#283B2B",
      tempSubText: "#536B57",
      tempLabelText: "#778F7B",
      mountainFar: "rgba(154, 189, 158, 0.24)",
      mountainMid: "rgba(122, 162, 128, 0.20)",
      mountainNear: "rgba(92, 134, 98, 0.15)",
    },
  },
};

export function isSkinId(value: unknown): value is SkinId {
  return typeof value === "string" && SKIN_ORDER.includes(value as SkinId);
}
