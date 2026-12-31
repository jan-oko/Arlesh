import { useCallback, useEffect, useState } from "react";
import { onBoardChanged } from "@/api/board";
import { getErrorMessage } from "@/api/errors";
import { cancelReply, keepReplyDraft, replyWindowView, sendReply } from "@/api/reply-window";
import type { ReplyView } from "@/api/reply-window";

/**
 * A reply window's state: the wait as the board has it (read again on every change of the board, so
 * one answered elsewhere says so), the text being typed, and why a send did not land.
 */
export function useReplyWindow() {
  const [view, setView] = useState<ReplyView | null>(null);
  const [text, setText] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [gone, setGone] = useState(false);
  const [sending, setSending] = useState(false);

  const fail = useCallback((error: unknown) => { setFailure(getErrorMessage(error)); }, []);

  useEffect(() => {
    let subscribed = true;
    let stop: (() => void) | null = null;
    function read(): void {
      replyWindowView()
        .then((next) => {
          if (!subscribed) return;
          setView(next);
          setText((typed) => typed ?? next.draft);
        })
        .catch(fail);
    }
    read();
    void onBoardChanged(read).then((unlisten) => {
      if (subscribed) stop = unlisten;
      else unlisten();
    });
    return () => {
      subscribed = false;
      stop?.();
    };
  }, [fail]);

  const type = useCallback((next: string) => {
    setText(next);
    keepReplyDraft(next).catch(fail);
  }, [fail]);

  const closedToSending = gone || view?.open === false;
  const canSend = !sending && !closedToSending && (text ?? "").trim() !== "";

  const send = useCallback(() => {
    if (!canSend || text === null) return;
    setSending(true);
    setFailure(null);
    sendReply(text)
      .then((result) => {
        // One that landed is closing this window.
        if (result.sent) return;
        setFailure(result.line);
        setGone(result.gone);
        setSending(false);
      })
      .catch((error: unknown) => {
        fail(error);
        setSending(false);
      });
  }, [canSend, text, fail]);

  const cancel = useCallback(() => { cancelReply().catch(fail); }, [fail]);

  return { view, text: text ?? "", type, send, cancel, canSend, sending, failure, closedToSending };
}
