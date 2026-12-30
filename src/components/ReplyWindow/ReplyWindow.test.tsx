import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import "@/i18n/index";
import { isReplyWindowLabel } from "@/api/reply-window";
import type { ReplyView, SendResult } from "@/api/reply-window";
import ReplyWindow from "@/components/ReplyWindow/ReplyWindow";

let changed: (() => void) | null = null;
vi.mock("@/api/board", () => ({
  onBoardChanged: (handler: () => void) => {
    changed = handler;
    return Promise.resolve(() => { changed = null; });
  },
}));

const question: ReplyView = {
  task: "Fix it",
  heading: "Which one?",
  details: "The long note",
  requestsChanges: false,
  draft: "",
  open: true,
};
let view = question;
let result: SendResult = { sent: true, line: null, gone: false };
const sendReply = vi.fn((_text: string) => Promise.resolve(result));
const cancelReply = vi.fn(() => Promise.resolve());
const keepReplyDraft = vi.fn((_text: string) => Promise.resolve());

vi.mock("@/api/reply-window", async (original) => ({
  ...(await original<typeof import("@/api/reply-window")>()),
  replyWindowView: () => Promise.resolve(view),
  sendReply: (text: string) => sendReply(text),
  cancelReply: () => cancelReply(),
  keepReplyDraft: (text: string) => keepReplyDraft(text),
}));

const field = () => screen.findByRole("textbox");

beforeEach(() => {
  vi.clearAllMocks();
  view = question;
  result = { sent: true, line: null, gone: false };
});

describe("ReplyWindow", () => {
  it("shows the question with the cursor in the field, and Ctrl+Enter sends the text", async () => {
    render(<ReplyWindow />);
    const input = await field();

    expect(screen.getByText("Which one?")).toBeInTheDocument();
    expect(screen.getByText("The long note")).toBeInTheDocument();
    expect(input).toHaveFocus();
    await userEvent.type(input, "the first{Control>}{Enter}{/Control}");

    expect(sendReply).toHaveBeenCalledWith("the first");
    expect(keepReplyDraft).toHaveBeenLastCalledWith("the first");
  });

  it("sends nothing while the text is blank", async () => {
    render(<ReplyWindow />);
    await userEvent.type(await field(), "   {Control>}{Enter}{/Control}");

    expect(screen.getByRole("button", { name: "Send" })).toBeDisabled();
    expect(sendReply).not.toHaveBeenCalled();
  });

  it("cancels on Escape and on the button", async () => {
    render(<ReplyWindow />);
    await userEvent.type(await field(), "{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(cancelReply).toHaveBeenCalledTimes(2);
  });

  it("stays with the text and says why when a send does not land", async () => {
    result = { sent: false, line: "Not sent: the server could not be reached", gone: false };
    render(<ReplyWindow />);
    await userEvent.type(await field(), "yes");
    await userEvent.click(screen.getByRole("button", { name: "Send" }));

    expect(screen.getByRole("alert")).toHaveTextContent("Not sent");
    expect(await field()).toHaveValue("yes");
    expect(screen.getByRole("button", { name: "Send" })).toBeEnabled();
  });

  it("puts the caret after a kept text", async () => {
    view = { ...question, draft: "half" };
    render(<ReplyWindow />);
    const input = await field();

    expect(input).toHaveFocus();
    expect(input).toHaveProperty("selectionStart", 4);
    expect(input).toHaveProperty("selectionEnd", 4);
  });

  it("says so and sends no more once the wait is answered elsewhere, keeping what was typed", async () => {
    view = { ...question, draft: "half" };
    render(<ReplyWindow />);
    expect(await field()).toHaveValue("half");

    view = { ...view, open: false };
    await act(async () => { changed?.(); await Promise.resolve(); });

    expect(screen.getByRole("alert")).toHaveTextContent("answered or withdrawn");
    expect(screen.getByRole("button", { name: "Send" })).toBeDisabled();
    expect(await field()).toHaveValue("half");
  });

  it("is told apart from a board window by its label", () => {
    expect(isReplyWindowLabel("reply-1")).toBe(true);
    expect(isReplyWindowLabel("main")).toBe(false);
  });
});
