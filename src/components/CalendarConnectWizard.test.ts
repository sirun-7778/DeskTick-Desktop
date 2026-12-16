import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import CalendarConnectWizard from "./CalendarConnectWizard.vue";
import type { CalendarSource } from "@/types/protocol";

function providerCard(wrapper: ReturnType<typeof mount>, name: string) {
  const card = wrapper.findAll(".provider-card").find((item) => item.text().includes(name));
  if (!card) throw new Error(`provider card not found: ${name}`);
  return card;
}

describe("CalendarConnectWizard", () => {
  it("adds a Feishu calendar with the generated CalDAV password", async () => {
    const wrapper = mount(CalendarConnectWizard);
    await providerCard(wrapper, "飞书日历").trigger("click");

    const inputs = wrapper.findAll(".wizard-input");
    expect(inputs).toHaveLength(4);
    expect((inputs[1].element as HTMLInputElement).value).toBe("https://caldav.feishu.cn");
    await inputs[2].setValue("user@example.com");
    await inputs[3].setValue("generated-app-password");
    await wrapper.find(".wizard-primary").trigger("click");

    const source = wrapper.emitted("add")?.[0]?.[0] as CalendarSource;
    expect(source.type).toBe("caldav");
    expect(source.name).toBe("飞书日历");
    expect(source.url).toBe("https://caldav.feishu.cn");
    expect(source.username).toBe("user@example.com");
    expect(source.password).toBe("generated-app-password");
    expect(source.enabled).toBe(true);
    expect(source.syncIntervalMinutes).toBe(10);
  });

  it("adds a Dida calendar using only its subscription link", async () => {
    const wrapper = mount(CalendarConnectWizard);
    await providerCard(wrapper, "滴答清单").trigger("click");

    const inputs = wrapper.findAll(".wizard-input");
    expect(inputs).toHaveLength(2);
    await inputs[1].setValue("webcal://feed.example.com/dida.ics");
    await wrapper.find(".wizard-primary").trigger("click");

    const source = wrapper.emitted("add")?.[0]?.[0] as CalendarSource;
    expect(source.type).toBe("ics");
    expect(source.name).toBe("滴答清单");
    expect(source.url).toBe("https://feed.example.com/dida.ics");
    expect(source.username).toBeNull();
    expect(source.password).toBeNull();
  });

  it("requires a username and password for CalDAV accounts", async () => {
    const wrapper = mount(CalendarConnectWizard);
    await providerCard(wrapper, "企业微信").trigger("click");

    const inputs = wrapper.findAll(".wizard-input");
    expect((inputs[1].element as HTMLInputElement).value).toBe("https://caldav.wecom.work");
    await wrapper.find(".wizard-primary").trigger("click");

    expect(wrapper.find(".wizard-error").text()).toContain("用户名");
    expect(wrapper.emitted("add")).toBeUndefined();
  });
});
