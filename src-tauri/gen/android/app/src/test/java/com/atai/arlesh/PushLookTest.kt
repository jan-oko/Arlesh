package com.atai.arlesh

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What a notification shows before, during and after a press. */
class PushLookTest {
  private val task = Notice(
    channel = "task_overdue",
    tag = "overdue:4",
    task = "task-4",
    title = "Ship",
    actions = listOf("done", "start"),
    basis = "abc",
  )

  private fun after(reply: Reply, pressed: Button = Button.DONE) =
    PushLook.of(task, State.Answered(pressed, reply))

  @Test
  fun aTaskBornOverdueShowsAsNewOnlyWithOverdueSwitchedOff() {
    val off = { id: String -> id == "task_overdue" }

    assertEquals("task_generated", PushLook.channelOf("task_overdue", true, off))
    assertEquals("task_overdue", PushLook.channelOf("task_overdue", true) { false })
    assertEquals("task_overdue", PushLook.channelOf("task_overdue", false, off))
  }

  @Test
  fun aMessageDrawsTheButtonsThisAppKnows() {
    val look = PushLook.of(task.copy(actions = listOf("done", "a_later_one", "skip")), State.Fresh)

    assertEquals(listOf(Button.DONE, Button.SKIP), look.buttons)
    assertNull(look.line)
    assertEquals(false, look.silent)
  }

  private val question = Notice(
    channel = "agent_question",
    tag = "question:7",
    task = "task-4",
    title = "Name?",
    actions = listOf("reply"),
    basis = null,
    kind = "question",
    body = "Name?\n\nWhich one?",
  )

  @Test
  fun theButtonsThatSpeakToAnAgentNeedTheUnlock() {
    assertEquals(
      listOf(
        Button.APPROVE, Button.REQUEST_CHANGES, Button.REPLY, Button.UNLOCK, Button.UNDO_ANSWER,
      ),
      Button.entries.filter { it.needsUnlock },
    )
    assertEquals(listOf(Button.REQUEST_CHANGES, Button.REPLY), Button.entries.filter { it.needsText })
  }

  @Test
  fun aCutQuestionSaysWhereTheRestIs() {
    assertEquals(false, PushLook.of(question, State.Fresh).cut)
    assertEquals(true, PushLook.of(question.copy(cut = true, actions = emptyList()), State.Fresh).cut)
  }

  @Test
  fun aTypedTextIsShownWithEveryFailureAndTryAgainSendsIt() {
    for (state in listOf(
      State.Answered(Button.REPLY, Reply("not_reached")),
      State.TooLate(Button.REPLY),
      State.Locked(Button.REPLY),
    )) {
      val look = PushLook.of(question, state, typed = "Ana")

      assertEquals("Ana", look.typed)
      assertEquals(Button.REPLY, look.retry)
      assertEquals(listOf(Button.REPLY), look.buttons)
    }
  }

  @Test
  fun anAcceptedTextIsNotShownAgain() {
    val look = PushLook.of(question, State.Answered(Button.REPLY, Reply("done")), typed = "Ana")

    assertEquals(Line.REPLIED, look.line)
    assertNull(look.typed)
    assertEquals(false, PushLook.keepsText(Reply("done")))
    assertEquals(false, PushLook.keepsText(Reply("already")))
    assertEquals(true, PushLook.keepsText(Reply("not_reached")))
  }

  @Test
  fun aTextForAQuestionAnsweredElsewhereStaysOnTheScreen() {
    val look = PushLook.of(
      question, State.Answered(Button.REPLY, Reply("gone", what = "answered")), typed = "Ana",
    )

    assertEquals("Ana", look.typed)
    assertNull(look.goesAfterMillis)
    assertTrue(look.buttons.isEmpty())
  }

  private val commitment = Notice(
    "commitment_due", "commitment:3", "commitment-3", "No screens",
    listOf("kept", "broken", "ask_later"), null,
  )

  @Test
  fun aCommitmentIsJudgedOrPutOffWithoutTheUnlock() {
    val look = PushLook.of(commitment, State.Fresh)

    assertEquals(listOf(Button.KEPT, Button.BROKEN, Button.ASK_LATER), look.buttons)
    assertTrue(look.buttons.none { it.needsUnlock })
  }

  @Test
  fun askLaterNamesTheTimeItAsksAgain() {
    val reply = Reply("done", asksAt = "2026-12-30T23:05:00")
    val pressed = State.Answered(Button.ASK_LATER, reply)
    val look = PushLook.of(commitment, pressed, today = "2026-12-30")

    assertEquals(Line.ASK_AGAIN_AT, look.line)
    assertEquals("23:05", look.argument)
    assertEquals(listOf(Button.UNDO), look.buttons)
  }

  private val working = Notice(
    "task_progress", "progress:4", "task-4", "Ship", listOf("done", "pause"), "abc",
  )

  @Test
  fun aTaskInProgressIsSilentAndNeedsNoUnlock() {
    val look = PushLook.of(working, State.Fresh)

    assertEquals(listOf(Button.DONE, Button.PAUSE), look.buttons)
    assertTrue(look.buttons.none { it.needsUnlock })
    assertTrue(look.silent)
    assertTrue(look.mirrors)
  }

  @Test
  fun pauseSaysSoAndGoesByItself() {
    val look = PushLook.of(working, State.Answered(Button.PAUSE, Reply("done")))

    assertEquals(Line.PAUSED, look.line)
    assertEquals(3_000L, look.goesAfterMillis)
    assertTrue(look.passing)
    assertEquals(false, look.mirrors)
  }

  @Test
  fun aPressThatFailedLeavesItStandingForTheTask() {
    val look = PushLook.of(working, State.Answered(Button.PAUSE, Reply("not_reached")))

    assertTrue(look.mirrors)
    assertEquals(Button.PAUSE, look.retry)
  }

  @Test
  fun aTaskFoundNoLongerInProgressGoesByItself() {
    val reply = Reply("changed", actions = emptyList())
    val look = PushLook.of(working, State.Answered(Button.PAUSE, reply))

    assertEquals(10_000L, look.goesAfterMillis)
    assertEquals(false, look.mirrors)
  }

  @Test
  fun aMessageOlderThanItsWithdrawalIsDropped() {
    assertTrue(PushLook.outdated(sentAt = 10, withdrawnAt = 20))
    assertEquals(false, PushLook.outdated(sentAt = 30, withdrawnAt = 20))
  }

  @Test
  fun theSummaryStaysWhileAnyTaskIsShown() {
    assertTrue(PushLook.summaryWanted(emptySet(), posted = "progress:4", left = null))
    assertTrue(PushLook.summaryWanted(setOf("progress:4", "progress:5"), null, "progress:4"))
    assertEquals(false, PushLook.summaryWanted(setOf("progress:4"), null, "progress:4"))
  }

  @Test
  fun aPressThatWroteOffersUndo() {
    val reply = Reply("done", step = "abc")
    val look = PushLook.of(working, State.Answered(Button.PAUSE, reply))

    assertEquals(listOf(Button.UNDO), look.buttons)
    assertEquals(3_000L, look.goesAfterMillis)
    assertEquals("abc", look.notice.fields()["step"])
    assertEquals(false, look.mirrors)
  }

  @Test
  fun anUndoneNotificationHasItsButtonsBack() {
    val result = working.copy(step = "abc")
    val look = PushLook.of(result, State.Answered(Button.UNDO, Reply("undone")))

    assertEquals(Line.UNDONE, look.line)
    assertEquals(listOf(Button.DONE, Button.PAUSE), look.buttons)
    assertTrue(look.mirrors)
  }

  @Test
  fun anUndoOverAChangeSaysSoAndOneNotReachedCanBeTriedAgain() {
    val result = working.copy(step = "abc")
    val stale = PushLook.of(result, State.Answered(Button.UNDO, Reply("stale")))
    val unsent = PushLook.of(result, State.Answered(Button.UNDO, Reply("not_reached")))

    assertEquals(Line.NOT_UNDONE, stale.line)
    assertTrue(stale.buttons.isEmpty())
    assertEquals(listOf(Button.UNDO), unsent.buttons)
    assertEquals("abc", unsent.notice.step)
  }

  @Test
  fun askLaterCanBeCancelled() {
    val reply = Reply("done", asksAt = "2026-12-30T23:05:00")
    val look = PushLook.of(commitment, State.Answered(Button.ASK_LATER, reply))

    assertEquals(listOf(Button.UNDO), look.buttons)
    assertEquals(null, look.notice.step)
  }

  @Test
  fun anAnswerIsUndoneOnlyFromAnUnlockedPhone() {
    val done = PushLook.of(question, State.Answered(Button.REPLY, Reply("done", step = "abc")))

    assertEquals(listOf(Button.UNDO_ANSWER), done.buttons)
    assertEquals(3_000L, done.goesAfterMillis)

    val locked = PushLook.of(done.notice, State.Locked(Button.UNDO_ANSWER))

    assertEquals(Line.UNLOCK_FIRST, locked.line)
    assertEquals(listOf(Button.UNDO_ANSWER), locked.buttons)
    assertEquals("abc", locked.notice.step)
    // It waits for the unlock: on the result's timer the Undo would be lost.
    assertNull(locked.goesAfterMillis)

    val undone = PushLook.of(done.notice, State.Answered(Button.UNDO_ANSWER, Reply("undone")))

    assertEquals(listOf(Button.REPLY), undone.buttons)
  }

  @Test
  fun aStagedAnswerThatWasNotSentStaysOnTheScreen() {
    val reply = Reply("done", step = "abc", unsent = "Green")
    val look = PushLook.of(question, State.Answered(Button.REPLY, reply))

    assertEquals("Green", look.unsent)
    assertEquals(null, look.goesAfterMillis)
    assertEquals(listOf(Button.UNDO_ANSWER), look.buttons)
  }

  @Test
  fun anEmptyTextIsNotSent() {
    val look = PushLook.of(question, State.Empty)

    assertEquals(Line.NOTHING_TYPED, look.line)
    assertEquals(listOf(Button.REPLY), look.buttons)
  }

  @Test
  fun sendingHasNoButtons() {
    val look = PushLook.of(task, State.Sending)

    assertEquals(Line.SENDING, look.line)
    assertTrue(look.buttons.isEmpty())
    assertTrue(look.silent)
  }

  @Test
  fun doneAndAlreadyReadTheSameAndGoByThemselves() {
    for (outcome in listOf("done", "already")) {
      val look = after(Reply(outcome), Button.START)

      assertEquals(Line.STARTED, look.line)
      assertTrue(look.buttons.isEmpty())
      assertEquals(3_000L, look.goesAfterMillis)
    }
  }

  @Test
  fun aUsageLimitIsSaidWithTheTimeItResets() {
    val look = after(Reply("done", resetsAt = "2026-12-30T18:05:00"), Button.UNLOCK)

    assertEquals(Line.UNLOCKED_BUT_LIMITED, look.line)
    assertEquals("12-30 18:05", look.argument)
    assertNull(look.goesAfterMillis)
  }

  @Test
  fun whatIsGoneIsNamedAndGoesLater() {
    assertEquals(Line.GONE_NOT_THERE, after(Reply("gone", what = "not_there")).line)
    assertEquals(Line.GONE_ANSWERED, after(Reply("gone", what = "answered")).line)
    val judged = after(Reply("gone", what = "judged", verdict = "broken"))
    assertEquals(Line.GONE_JUDGED_BROKEN, judged.line)
    assertEquals(10_000L, judged.goesAfterMillis)
  }

  @Test
  fun aChangeIsDrawnWithTheNewTitleAndButtons() {
    val look = after(Reply("changed", title = "Ship it", actions = listOf("done"), basis = "def"))

    assertEquals(Line.CHANGED, look.line)
    assertEquals(listOf(Button.DONE), look.buttons)
    assertEquals("Ship it", look.notice.title)
    assertEquals("def", look.notice.basis)
  }

  @Test
  fun aRefusalSaysWhyAndKeepsWhatIsStillOffered() {
    val look = after(Reply("refused", reason = "blocked", actions = emptyList()))

    assertEquals(Line.REFUSED_BLOCKED, look.line)
    assertTrue(look.buttons.isEmpty())

    val writer = after(Reply("refused", reason = "writer", message = "no window"))
    assertEquals(Line.REFUSED_BY_WRITER, writer.line)
    assertEquals("no window", writer.argument)
  }

  @Test
  fun aFailurePutsTryAgainWhereTheButtonWas() {
    val look = after(Reply("not_reached"), Button.START)

    assertEquals(Line.NOT_REACHED, look.line)
    assertEquals(listOf(Button.START, Button.DONE), look.buttons)
    assertEquals(Button.START, look.retry)
    assertNull(look.goesAfterMillis)
    assertEquals("abc", look.notice.basis)
  }

  @Test
  fun aPhoneTheServerNoLongerKnowsOffersNothing() {
    for ((outcome, line) in listOf(
      "signed_out" to Line.SIGNED_OUT,
      "server_too_old" to Line.SERVER_TOO_OLD,
      "app_too_old" to Line.APP_TOO_OLD,
    )) {
      val look = after(Reply(outcome))
      assertEquals(line, look.line)
      assertTrue(look.buttons.isEmpty())
    }
  }

  @Test
  fun aPressAndroidRanTooLateIsNotSent() {
    assertTrue(PushLook.tooLate(pressedAt = 1_000, now = 122_000))
    assertTrue(PushLook.tooLate(pressedAt = 1_000, now = 500))
    assertEquals(false, PushLook.tooLate(pressedAt = 1_000, now = 100_000))

    val look = PushLook.of(task, State.TooLate(Button.DONE))

    assertEquals(Line.TOO_LATE, look.line)
    assertEquals(Button.DONE, look.retry)
  }

  @Test
  fun aLockedPhoneKeepsItsButtons() {
    val look = PushLook.of(task, State.Locked(Button.DONE))

    assertEquals(Line.UNLOCK_FIRST, look.line)
    assertEquals(listOf(Button.DONE, Button.START), look.buttons)
  }

  @Test
  fun aNoticeSurvivesBeingCarriedAsStrings() {
    assertEquals(task, Notice.of(task.fields()))
    val capacity = Notice("capacity_locked", "capacity", null, null, listOf("unlock"), "ff")
    assertEquals(capacity, Notice.of(capacity.fields()))
    val review = question.copy(kind = "review", merges = true, cut = true)
    assertEquals(review, Notice.of(review.fields()))
    assertNull(Notice.of(mapOf("tag" to "capacity")))
  }

  @Test
  fun aResultStaysAsLongAsTheDeviceSays() {
    val twelve = PushLook.staysMillis(12)
    val withUndo = PushLook.of(working, State.Answered(Button.PAUSE, Reply("done", step = "a")), stays = twelve)
    val without = PushLook.of(working, State.Answered(Button.PAUSE, Reply("done")), stays = twelve)

    assertEquals(12_000L, withUndo.goesAfterMillis)
    assertEquals(12_000L, without.goesAfterMillis)
  }

  @Test
  fun whyNothingHappenedStaysTenSecondsWhateverTheSetting() {
    val gone = PushLook.of(working, State.Answered(Button.DONE, Reply("gone")), stays = 1_000L)

    assertEquals(10_000L, gone.goesAfterMillis)
  }

  @Test
  fun aMissingSettingIsThreeSecondsAndAnyOtherIsKeptInRange() {
    assertEquals(3_000L, PushLook.staysMillis(null))
    assertEquals(1_000L, PushLook.staysMillis(0))
    assertEquals(30_000L, PushLook.staysMillis(99))
  }

  @Test
  fun whatReplacesATimedNotificationAndStaysOutlivesItsTimer() {
    assertEquals(3_000L, PushLook.timeout(goesAfter = 3_000L, shownTimeout = 0L))
    assertNull(PushLook.timeout(goesAfter = null, shownTimeout = 0L))
    assertEquals(PushLook.OUTLIVES_MILLIS, PushLook.timeout(goesAfter = null, shownTimeout = 3_000L))
  }

  @Test
  fun onlyASwipeOfAStandingTaskInProgressSnoozes() {
    fun after(state: State) = PushLook.of(working, state).mirrors

    assertTrue(after(State.Fresh))
    assertTrue(after(State.Answered(Button.DONE, Reply("not_reached"))))
    // A press on its way, its result, and one that leaves by itself go without a snooze.
    assertEquals(false, after(State.Sending))
    assertEquals(false, after(State.Answered(Button.PAUSE, Reply("done", step = "a"))))
    assertEquals(false, after(State.Answered(Button.DONE, Reply("gone"))))
    assertEquals(false, PushLook.of(task, State.Fresh).mirrors)
  }

  private val swipedAt = 1_000_000L
  private val hour = 60L * 60 * 1000

  @Test
  fun aSwipeHidesForAnHourAndNoLonger() {
    val until = swipedAt + PushLook.snoozeMinutes(null) * 60_000L

    assertEquals(swipedAt + hour, until)
    assertTrue(PushLook.snoozing(until, now = swipedAt))
    assertTrue(PushLook.snoozing(until, now = swipedAt + hour - 1))
    assertEquals(false, PushLook.snoozing(until, now = swipedAt + hour))
    // The phone was off when it ended.
    assertEquals(false, PushLook.snoozing(until, now = swipedAt + 5 * hour))
  }

  @Test
  fun aClockSetBackDoesNotStretchASnoozePastTheLongest() {
    assertEquals(false, PushLook.snoozing(swipedAt + 24 * hour, now = swipedAt - 1))
  }

  @Test
  fun whatIsKeptIsTheTasksInProgressShownOrStillSnoozed() {
    val shown = listOf("progress:4", "overdue:5", "progress-summary")
    val ends = mapOf("progress:6" to swipedAt + hour, "progress:4" to swipedAt + hour)

    assertEquals(listOf("progress:4", "progress:6"), PushLook.kept(shown, ends, now = swipedAt))
    assertEquals(listOf("progress:4"), PushLook.kept(shown, ends, now = swipedAt + hour))
  }

  @Test
  fun eachTaskIsSnoozedOnItsOwn() {
    val ends = mapOf("progress:6" to swipedAt + hour, "progress:7" to swipedAt + hour + 60_000)

    assertEquals(listOf("progress:7"), PushLook.kept(emptyList(), ends, now = swipedAt + hour))
  }

  @Test
  fun aMissingOrInvalidSnoozeTimeIsAnHour() {
    assertEquals(60, PushLook.snoozeMinutes(null))
    assertEquals(60, PushLook.snoozeMinutes(4))
    assertEquals(60, PushLook.snoozeMinutes(1441))
    assertEquals(5, PushLook.snoozeMinutes(5))
    assertEquals(1440, PushLook.snoozeMinutes(1440))
  }

  @Test
  fun askLaterSaysTheDayWhenItIsNotToday() {
    val reply = Reply("done", asksAt = "2026-12-31T14:05:00")
    fun said(today: String) =
      PushLook.of(task, State.Answered(Button.ASK_LATER, reply), today = today).argument

    assertEquals("14:05", said("2026-12-31"))
    assertEquals("12-31 14:05", said("2026-12-30"))
  }

  @Test
  fun onlyAServerNotReachedOrFailingIsAskedAgain() {
    assertTrue(PushLook.asksAgain("not_reached"))
    assertTrue(PushLook.asksAgain("failed"))
    for (outcome in listOf("restoring", "rejected", "signed_out", "server_too_old", "app_too_old")) {
      assertEquals(outcome, false, PushLook.asksAgain(outcome))
    }
  }

  @Test
  fun aWithdrawalTakesDownWhatHoldsNothing() {
    assertEquals(Withdrawn.TAKE_DOWN, PushLook.onWithdrawal(false, false, false))
    // A press on its way, or a result that goes by itself.
    assertEquals(Withdrawn.KEEP, PushLook.onWithdrawal(true, false, false))
    assertEquals(Withdrawn.SAY_ANSWERED, PushLook.onWithdrawal(false, false, true))
    assertEquals(Withdrawn.KEEP, PushLook.onWithdrawal(false, true, false))
  }

  @Test
  fun aResultThatStaysWithAStagedAnswerIsNotWithdrawn() {
    val stayed = after(Reply("done", step = "s", unsent = "later"))

    assertEquals(false, stayed.passing)
    assertEquals(true, stayed.result)
    assertEquals(false, PushLook.of(question, State.Fresh).result)
  }

  @Test
  fun aWaitClosedElsewhereKeepsTheTypedTextOnScreen() {
    val look = PushLook.answeredElsewhere(question, "Ana")

    assertEquals(Line.GONE_ANSWERED, look.line)
    assertEquals("Ana", look.typed)
    assertEquals(emptyList<Button>(), look.buttons)
    assertNull(look.goesAfterMillis)
    assertEquals(true, look.silent)
  }

  @Test
  fun onlyTheLockClearingEndsWhatItsTagShowed() {
    assertTrue(PushLook.supersedes("capacity_cleared"))
    assertEquals(false, PushLook.supersedes("capacity_locked"))
    assertEquals(false, PushLook.supersedes("agent_question"))
  }
}
