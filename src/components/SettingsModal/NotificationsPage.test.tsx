import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import "@/i18n";
import NotificationsPage from "./NotificationsPage";
import { useClientModeStore } from "@/stores/use-client-mode-store";
import { isAndroid } from "@/utils/platform";

vi.mock("@/utils/platform", () => ({ isAndroid: vi.fn(() => true) }));
vi.mock("@/api/push", async (original) => ({
  ...(await original<typeof import("@/api/push")>()),
  pushState: vi.fn(async () => ({ enabled: true, project_id: "p" })),
}));
vi.mock("@/hooks/use-notification-switches", () => ({
  useNotificationSwitches: () => ({ switches: [], error: null, toggle: vi.fn() }),
}));

const desktopStays: { seconds: number | null; error: string | null; change: (next: number) => void } = {
  seconds: null,
  error: null,
  change: vi.fn(),
};
vi.mock("@/hooks/use-desktop-result-stays", () => ({
  useDesktopResultStays: () => desktopStays,
}));

let stored = 3;
const bridge = {
  available: () => true,
  allowed: () => true,
  requestPermission: vi.fn(),
  fetchToken: vi.fn(),
  openSettings: vi.fn(),
  resultSeconds: () => stored,
  setResultSeconds: vi.fn((seconds: number) => { stored = seconds; }),
  takeOpenedNotification: () => "",
};

const field = () => screen.findByRole("spinbutton", { name: /stays on screen/ });

beforeEach(() => {
  vi.clearAllMocks();
  stored = 3;
  desktopStays.seconds = null;
  vi.mocked(isAndroid).mockReturnValue(true);
  Reflect.set(window, "ArleshPush", bridge);
  useClientModeStore.setState({
    status: { mode: "client", first_run: false, api_version: 1, standalone_available: true, server: null },
  });
});
afterEach(() => { Reflect.deleteProperty(window, "ArleshPush"); });

describe("how long a notification's result stays", () => {
  it("shows what the device holds and stores a new number", async () => {
    render(<NotificationsPage />);
    const input = await field();
    expect(input).toHaveValue(3);

    await userEvent.clear(input);
    await userEvent.type(input, "12{Enter}");

    expect(bridge.setResultSeconds).toHaveBeenLastCalledWith(12);
    expect(input).toHaveValue(12);
  });

  it("keeps the number between 1 and 30", async () => {
    render(<NotificationsPage />);
    const input = await field();

    await userEvent.clear(input);
    await userEvent.type(input, "90{Enter}");

    expect(bridge.setResultSeconds).toHaveBeenLastCalledWith(30);
  });

  it("shows and stores this desktop's own number", async () => {
    vi.mocked(isAndroid).mockReturnValue(false);
    desktopStays.seconds = 7;

    render(<NotificationsPage />);
    const input = await field();
    expect(input).toHaveValue(7);
    await userEvent.clear(input);
    await userEvent.type(input, "12{Enter}");

    expect(desktopStays.change).toHaveBeenLastCalledWith(12);
    expect(bridge.setResultSeconds).not.toHaveBeenCalled();
  });

  it("is not offered on a desktop whose notifications have no buttons", () => {
    vi.mocked(isAndroid).mockReturnValue(false);

    render(<NotificationsPage />);

    expect(screen.queryByRole("spinbutton")).toBeNull();
  });
});
