import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import AboutPage from "./AboutPage";
import { fetchAppVersion } from "@/api/app-version";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, values?: { version: string }) => (values ? `${key} ${values.version}` : key),
  }),
}));
vi.mock("@/api/app-version", () => ({ fetchAppVersion: vi.fn() }));

beforeEach(() => {
  vi.mocked(fetchAppVersion).mockReset();
});

describe("AboutPage", () => {
  it("shows the logo, with alt text", () => {
    vi.mocked(fetchAppVersion).mockReturnValue(new Promise(() => {}));
    render(<AboutPage />);

    expect(screen.getByRole("img", { name: "about.logoAlt" })).toBeInTheDocument();
  });

  it("shows the version the running app reports", async () => {
    vi.mocked(fetchAppVersion).mockResolvedValue("9.8.7");
    render(<AboutPage />);

    expect(await screen.findByText("about.version 9.8.7")).toBeInTheDocument();
  });

  it("shows no version while it is still being read", () => {
    vi.mocked(fetchAppVersion).mockReturnValue(new Promise(() => {}));
    render(<AboutPage />);

    expect(screen.queryByText(/about\.version/)).not.toBeInTheDocument();
  });

  it("shows no version, and logs, when it cannot be read", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.mocked(fetchAppVersion).mockRejectedValue(new Error("no backend"));
    render(<AboutPage />);

    await waitFor(() => expect(warn).toHaveBeenCalled());
    expect(screen.queryByText(/about\.version/)).not.toBeInTheDocument();
    warn.mockRestore();
  });
});
