import { invokeOutsideGesture } from "@/api/gesture";

/** The reply window's commands (`src-tauri/src/commands/reply_window.rs`). */

/** What the label of a reply window starts with. */
const LABEL_PREFIX = "reply-";

/** Whether the window labelled `label` is a reply window rather than a board window. */
export function isReplyWindowLabel(label: string): boolean {
  return label.startsWith(LABEL_PREFIX);
}

/** What the window shows of the wait it is for. */
export interface ReplyView {
  task: string;
  heading: string;
  details: string;
  requestsChanges: boolean;
  /** What was typed for this wait before and not sent. */
  draft: string;
  /** `false` once the wait was answered or withdrawn elsewhere. */
  open: boolean;
}

/** What a send came to. A send that lands closes the window from the backend. */
export interface SendResult {
  sent: boolean;
  line: string | null;
  gone: boolean;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isReplyView(value: unknown): value is ReplyView {
  return isRecord(value)
    && typeof value["task"] === "string"
    && typeof value["heading"] === "string"
    && typeof value["details"] === "string"
    && typeof value["requestsChanges"] === "boolean"
    && typeof value["draft"] === "string"
    && typeof value["open"] === "boolean";
}

function isSendResult(value: unknown): value is SendResult {
  return isRecord(value)
    && typeof value["sent"] === "boolean"
    && (value["line"] === null || typeof value["line"] === "string")
    && typeof value["gone"] === "boolean";
}

export async function replyWindowView(): Promise<ReplyView> {
  const view = await invokeOutsideGesture<unknown>("reply_window_view");
  if (!isReplyView(view)) throw new Error("reply_window_view answered something else");
  return view;
}

export async function keepReplyDraft(text: string): Promise<void> {
  await invokeOutsideGesture<null>("reply_window_draft", { text });
}

export async function sendReply(text: string): Promise<SendResult> {
  const result = await invokeOutsideGesture<unknown>("reply_window_send", { text });
  if (!isSendResult(result)) throw new Error("reply_window_send answered something else");
  return result;
}

export async function cancelReply(): Promise<void> {
  await invokeOutsideGesture<null>("reply_window_cancel");
}
