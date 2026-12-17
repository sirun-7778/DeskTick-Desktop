import type { WeatherKey, WeatherSnapshot } from "@/types/protocol";

export interface WeatherMeta {
  name: string;
  desc: string;
  tip: string;
  glowClass: string;
  storm: boolean;
  curveColor: string;
  curveFillTop: string;
  curveFillBot: string;
}

export const WEATHER_META: Record<WeatherKey, WeatherMeta> = {
  sunny: {
    name: "晴朗",
    desc: "万里无云",
    tip: "阳光和煦 · 适合高效专注",
    glowClass: "bg-amber-400",
    storm: false,
    curveColor: "#FBBF24",
    curveFillTop: "rgba(251, 191, 36, 0.36)",
    curveFillBot: "rgba(251, 191, 36, 0.0)",
  },
  rainy: {
    name: "小雨",
    desc: "淅沥微雨",
    tip: "路面湿滑 · 出门记得带伞",
    glowClass: "bg-sky-500",
    storm: false,
    curveColor: "#38BDF8",
    curveFillTop: "rgba(56, 189, 248, 0.34)",
    curveFillBot: "rgba(56, 189, 248, 0.0)",
  },
  snowy: {
    name: "飘雪",
    desc: "小雪转阴",
    tip: "气温较低 · 注意防寒保暖",
    glowClass: "bg-indigo-300",
    storm: false,
    curveColor: "#BAE6FD",
    curveFillTop: "rgba(186, 230, 253, 0.30)",
    curveFillBot: "rgba(186, 230, 253, 0.0)",
  },
  cloudy: {
    name: "多云",
    desc: "云淡风轻",
    tip: "光线柔和 · 护眼舒适时段",
    glowClass: "bg-slate-400",
    storm: false,
    curveColor: "#CBD5E1",
    curveFillTop: "rgba(203, 213, 225, 0.28)",
    curveFillBot: "rgba(203, 213, 225, 0.0)",
  },
  storm: {
    name: "雷暴",
    desc: "强对流预警",
    tip: "避免户外 · 关注门窗与电源",
    glowClass: "bg-indigo-500",
    storm: true,
    curveColor: "#A78BFA",
    curveFillTop: "rgba(167, 139, 250, 0.36)",
    curveFillBot: "rgba(167, 139, 250, 0.0)",
  },
};

export function weatherKeyForCode(code: number): WeatherKey {
  if (code === 0 || code === 1) return "sunny";
  if (code === 2 || code === 3 || code === 45 || code === 48) return "cloudy";
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) return "rainy";
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return "snowy";
  if (code >= 95) return "storm";
  return "cloudy";
}

export function temperaturePoints(snapshot: WeatherSnapshot | null): number[] {
  if (!snapshot) return [16, 17, 18, 17, 16];
  const hourly = snapshot.hourlyTemperature?.filter((value) => Number.isFinite(value)) ?? [];
  if (hourly.length === 5) return hourly;
  const current = Number.isFinite(snapshot.temperatureC) ? snapshot.temperatureC : 16;
  return [current, current, current, current, current];
}

export function aqiLabel(value: number): string {
  if (value <= 50) return "优";
  if (value <= 100) return "良";
  if (value <= 150) return "轻度污染";
  if (value <= 200) return "中度污染";
  if (value <= 300) return "重度污染";
  return "严重污染";
}

export function aqiText(snapshot: WeatherSnapshot | null): string {
  const value = snapshot?.airQuality;
  if (value === null || value === undefined || !Number.isFinite(value)) return "空气 未知";
  return `空气 ${aqiLabel(value)} ${Math.round(value)}`;
}

export interface CurvePoint {
  x: number;
  y: number;
  t: number;
  label: string;
  isNow: boolean;
}

export interface TemperatureCurve {
  pts: CurvePoint[];
  linePath: string;
  areaPath: string;
  nowPt: CurvePoint;
  minT: number;
  maxT: number;
  botY: number;
  w: number;
  h: number;
}

/**
 * 平滑贝塞尔 ±2h 温度曲线（几何与参考 UI 完全一致）。
 * 输入为 [−2h, −1h, 现在, +1h, +2h] 五个温度点。
 */
export function buildTemperatureCurve(temps: number[]): TemperatureCurve {
  const values = temps.length === 5 ? temps : [16, 17, 18, 17, 16];
  const labels = ["-2h", "-1h", "现在", "+1h", "+2h"];
  const minT = Math.min(...values);
  const maxT = Math.max(...values);
  const range = Math.max(2, maxT - minT);
  const w = 252;
  const h = 68;
  const padX = 20;
  const topY = 18;
  const botY = 44;
  const stepX = (w - padX * 2) / 4;

  const pts: CurvePoint[] = values.map((t, index) => ({
    x: padX + index * stepX,
    y: botY - ((t - minT) / range) * (botY - topY),
    t,
    label: labels[index],
    isNow: index === 2,
  }));

  let linePath = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
  for (let index = 0; index < pts.length - 1; index++) {
    const p0 = pts[index];
    const p1 = pts[index + 1];
    const cx = ((p0.x + p1.x) / 2).toFixed(1);
    linePath += ` C ${cx} ${p0.y.toFixed(1)}, ${cx} ${p1.y.toFixed(1)}, ${p1.x.toFixed(1)} ${p1.y.toFixed(1)}`;
  }
  const areaPath = `${linePath} L ${pts[pts.length - 1].x.toFixed(1)} ${botY + 10} L ${pts[0].x.toFixed(1)} ${botY + 10} Z`;

  return { pts, linePath, areaPath, nowPt: pts[2], minT, maxT, botY, w, h };
}
