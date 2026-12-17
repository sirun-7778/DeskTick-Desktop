import { describe, expect, it } from "vitest";
import type { WeatherSnapshot } from "@/types/protocol";
import {
  aqiLabel,
  aqiText,
  buildTemperatureCurve,
  temperaturePoints,
  weatherKeyForCode,
} from "./weather";

function snapshot(overrides: Partial<WeatherSnapshot> = {}): WeatherSnapshot {
  return {
    temperatureC: 18,
    tempMinC: 10,
    tempMaxC: 22,
    weatherCode: 0,
    description: "晴",
    updatedAt: new Date().toISOString(),
    fromCache: false,
    airQuality: 38,
    hourlyTemperature: [15, 17, 18, 20, 19],
    ...overrides,
  };
}

describe("weather helpers", () => {
  it("maps WMO weather codes to the five animation keys", () => {
    expect(weatherKeyForCode(0)).toBe("sunny");
    expect(weatherKeyForCode(3)).toBe("cloudy");
    expect(weatherKeyForCode(61)).toBe("rainy");
    expect(weatherKeyForCode(73)).toBe("snowy");
    expect(weatherKeyForCode(95)).toBe("storm");
  });

  it("uses the five-point hourly window and falls back to a flat current line", () => {
    expect(temperaturePoints(snapshot())).toEqual([15, 17, 18, 20, 19]);
    expect(temperaturePoints(snapshot({ hourlyTemperature: [1, 2] }))).toEqual([18, 18, 18, 18, 18]);
    expect(temperaturePoints(null)).toHaveLength(5);
  });

  it("builds a smooth 5-point temperature curve with the current point in the middle", () => {
    const curve = buildTemperatureCurve([15, 17, 18, 20, 19]);
    expect(curve.pts).toHaveLength(5);
    expect(curve.pts[2].label).toBe("现在");
    expect(curve.pts[2].isNow).toBe(true);
    expect(curve.nowPt).toBe(curve.pts[2]);
    expect(curve.minT).toBe(15);
    expect(curve.maxT).toBe(20);
    expect(curve.linePath).toContain(" C ");
    expect(curve.areaPath.endsWith(" Z")).toBe(true);
  });

  it("formats air quality labels and fallback text", () => {
    expect(aqiLabel(38)).toBe("优");
    expect(aqiLabel(80)).toBe("良");
    expect(aqiLabel(180)).toBe("中度污染");
    expect(aqiText(snapshot())).toBe("空气 优 38");
    expect(aqiText(snapshot({ airQuality: null }))).toBe("空气 未知");
    expect(aqiText(null)).toBe("空气 未知");
  });
});
