//! Each button through the database: done, already (the same press twice), changed, gone and
//! refused, and each taken back by one undo.

use super::*;
use crate::database::open::{open, OpenMode};
use crate::domains::model::{CreateDomainRequest, DomainSubtype};
use crate::flows::model::{
    ClockKind, CreateFlowRequest, FlowId, InstanceType, MissPolicy, SetRecurrenceRequest,
};
use crate::nodes::id::RowId;
use crate::nodes::origin::Origin;
use crate::push::model::{Action, CAPACITY_KEY};
use crate::scopes::{key::ScopeKey, model::ScopeKind};
use crate::tasks::answer_drafts::{save_draft, DraftRequest};
use crate::tasks::model::{
    AgenticStatus, CreateCommitmentRequest, CreateExpectationRequest, CreateTaskRequest,
    ReviewDetails, Status, TaskAgentic, TaskStatus, TimeScope,
};
use crate::undo::stacks::UndoStacks;
use chrono::NaiveDate;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 4).unwrap()
}

fn noon() -> NaiveDateTime {
    today().and_hms_opt(12, 0, 0).unwrap()
}

/// A board on disk, a Project on it, and the undo stacks of the phone that presses.
struct Board {
    factory: SessionFactory,
    project: RowId,
    stacks: UndoStacks,
}

async fn board() -> Board {
    let directory = std::env::temp_dir().join(format!(
        "arlesh-push-act-test-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let factory = open(
        &directory.join("arlesh.db"),
        OpenMode::Write {
            client: "phone".parse().unwrap(),
            force: false,
        },
    )
    .await
    .unwrap();
    let mut db = factory.begin().await.unwrap();
    let aspect = db
        .domains()
        .list(Some(DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    let project = db
        .domains()
        .create(CreateDomainRequest {
            id: None,
            title: "Home".into(),
            description: None,
            subtype: DomainSubtype::Project,
            parent_id: Some(aspect),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id;
    db.commit().await.unwrap();
    Board {
        factory,
        project,
        stacks: UndoStacks::new(),
    }
}

impl Board {
    async fn session(&self) -> Db<Transactional> {
        self.factory.begin().await.unwrap()
    }

    async fn task_as(&self, request: CreateTaskRequest) -> NodeId {
        let mut db = self.session().await;
        let id = write::create_task(&mut db, request, noon())
            .await
            .unwrap()
            .id;
        db.commit().await.unwrap();
        id
    }

    fn request(&self, title: &str) -> CreateTaskRequest {
        CreateTaskRequest {
            title: title.into(),
            parent_type: "project".into(),
            parent_id: self.project.into(),
            ..Default::default()
        }
    }

    async fn task(&self, title: &str) -> NodeId {
        self.task_as(self.request(title)).await
    }

    async fn read_task(&self, id: &NodeId) -> Task {
        let mut db = self.session().await;
        write::task(&mut db, id, noon()).await.unwrap()
    }

    async fn load(&self) -> MindmapLoad {
        let mut db = self.session().await;
        mindmap::current(&mut db, noon()).await.unwrap()
    }

    /// What the phone would have been sent for the notification `key`.
    async fn basis(&self, key: &str) -> Option<String> {
        match self
            .send(key, Action::Done, Some("stale".into()), None)
            .await
        {
            ActOutcome::Changed { offer, .. } => offer.basis,
            _ => None,
        }
    }

    async fn send(
        &self,
        key: &str,
        action: Action,
        basis: Option<String>,
        text: Option<&str>,
    ) -> ActOutcome {
        let request = ActRequest {
            key: key.to_owned(),
            action,
            basis,
            text: text.map(str::to_owned),
        };
        press(&self.factory, &request, noon()).await.unwrap()
    }

    /// Presses as the server does, as one Gesture of the phone.
    async fn gesture(
        &self,
        key: &str,
        action: Action,
        basis: Option<String>,
        text: Option<&str>,
    ) -> ActOutcome {
        let mut db = self.factory.connect().await.unwrap();
        db.undo().open_gesture().await.unwrap();
        drop(db);
        let mut outcome = self.send(key, action, basis, text).await;
        crate::undo::close_gesture(&self.factory, &self.stacks)
            .await
            .unwrap();
        // The step a press names is minted per run; only that it names one is checked here.
        if let ActOutcome::Done { step, .. } = &mut outcome {
            let takes_back = action != Action::Unlock;
            assert_eq!(step.take().is_some(), takes_back, "{action:?}");
        }
        outcome
    }

    async fn undo(&self) {
        crate::undo::undo(&self.factory, &self.stacks)
            .await
            .unwrap();
    }

    async fn commitment(&self) -> NodeId {
        let mut db = self.session().await;
        let request = CreateCommitmentRequest {
            title: "No screens".into(),
            parent_type: "project".into(),
            parent_id: self.project.into(),
            time_scope: Some(TimeScope::single(ScopeKey::day(today()))),
            ..Default::default()
        };
        let id = write::create_commitment(&mut db, request, noon())
            .await
            .unwrap()
            .id;
        db.commit().await.unwrap();
        id
    }

    async fn verdict(&self, id: &NodeId) -> Verdict {
        let mut db = self.session().await;
        write::commitment(&mut db, id, noon())
            .await
            .unwrap()
            .verdict
    }

    async fn agentic_task(&self) -> NodeId {
        self.task_as(CreateTaskRequest {
            agentic: Some(TaskAgentic::Yes),
            ..self.request("Work")
        })
        .await
    }

    async fn wait(&self, task: &NodeId, review: bool) -> NodeId {
        let mut db = self.session().await;
        let request = CreateExpectationRequest {
            title: "Look".into(),
            parent_type: "task".into(),
            parent_id: task.clone(),
            agentic: true,
            agentic_note: Some("Which one?".into()),
            review: review.then(ReviewDetails::default),
            ..Default::default()
        };
        let id = write::create_expectation(&mut db, request, noon())
            .await
            .unwrap()
            .id;
        db.commit().await.unwrap();
        id
    }

    async fn read_wait(&self, id: &NodeId) -> Expectation {
        let load = self.load().await;
        load.expectations
            .into_iter()
            .find(|wait| wait.id == *id)
            .unwrap()
    }

    /// The root of a weekly Habit's current iteration.
    async fn occurrence(&self) -> NodeId {
        let mut db = self.session().await;
        let flow = db
            .flows()
            .create(CreateFlowRequest {
                title: "Long run".into(),
                instance_type: Some(InstanceType::Task),
                parent_type: "project".into(),
                parent_id: self.project,
                flow_duration_n: Some(1),
                flow_duration_kind: Some("week".into()),
                ..Default::default()
            })
            .await
            .unwrap();
        crate::flows::set_flow_recurrence(
            &mut db,
            FlowId(flow.id),
            SetRecurrenceRequest {
                start_scope_id: ScopeKey::containing(ScopeKind::Week, today()).unwrap(),
                gap_n: None,
                gap_kind: None,
                end_scope_id: None,
                clock: ClockKind::Window,
                miss_policy: Some(MissPolicy::Archive),
                cooldown_n: None,
                cooldown_kind: None,
            },
        )
        .await
        .unwrap();
        db.commit().await.unwrap();
        self.load()
            .await
            .tasks
            .into_iter()
            .find(|task| matches!(task.origin, Origin::Habit(_)))
            .unwrap()
            .id
    }
}

const WRITTEN: ActOutcome = ActOutcome::Done {
    note: None,
    step: None,
};
const HELD: ActOutcome = ActOutcome::Already { note: None };

fn todo() -> Status {
    Status::Ordinary(TaskStatus::Todo)
}

#[tokio::test]
async fn done_is_written_once_and_one_undo_takes_it_back() {
    let board = board().await;
    let id = board.task("Call").await;
    let key = format!("overdue:{id}");
    let basis = board.basis(&key).await;

    let first = board.gesture(&key, Action::Done, basis.clone(), None).await;
    let again = board.gesture(&key, Action::Done, basis, None).await;

    assert_eq!((first, again), (WRITTEN, HELD));
    assert!(board.read_task(&id).await.status.is_done());
    board.undo().await;
    assert_eq!(board.read_task(&id).await.status, todo());
}

#[tokio::test]
async fn start_begins_once() {
    let board = board().await;
    let id = board.task("Call").await;
    let key = format!("overdue:{id}");
    let basis = board.basis(&key).await;

    let first = board
        .gesture(&key, Action::Start, basis.clone(), None)
        .await;
    let again = board.gesture(&key, Action::Start, basis, None).await;

    assert_eq!((first, again), (WRITTEN, HELD));
    assert_eq!(
        board.read_task(&id).await.status,
        Status::Ordinary(TaskStatus::InProgress)
    );
    board.undo().await;
    assert_eq!(board.read_task(&id).await.status, todo());
}

#[tokio::test]
async fn a_press_on_a_state_that_moved_writes_nothing() {
    let board = board().await;
    let id = board.task("Call").await;
    let key = format!("overdue:{id}");

    let outcome = board
        .send(&key, Action::Done, Some("stale".into()), None)
        .await;

    let ActOutcome::Changed { title, offer } = outcome else {
        panic!("expected changed, got {outcome:?}");
    };
    assert_eq!(title.as_deref(), Some("Call"));
    assert_eq!(offer.actions, [Action::Done, Action::Start]);
    assert_eq!(board.read_task(&id).await.status, todo());
}

#[tokio::test]
async fn a_task_that_is_not_there_is_gone() {
    let board = board().await;
    let id = board.task("Call").await;
    let mut db = board.session().await;
    let archive = UpdateTaskRequest {
        archival: Some(TaskArchival::Archived),
        ..Default::default()
    };
    write::update_task(&mut db, &id, archive, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();

    let outcome = board
        .send(&format!("overdue:{id}"), Action::Done, None, None)
        .await;

    assert_eq!(
        outcome,
        ActOutcome::Gone {
            now: Gone::NotThere
        }
    );
}

#[tokio::test]
async fn a_blocked_task_is_refused_and_keeps_its_status() {
    let board = board().await;
    let id = board.task("Call").await;
    let mut db = board.session().await;
    write::set_block_reasons(&mut db, "task", &id, &["No phone".to_owned()], noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
    let key = format!("overdue:{id}");
    let basis = board.basis(&key).await;

    let outcome = board.send(&key, Action::Done, basis, None).await;

    assert!(matches!(
        outcome,
        ActOutcome::Refused {
            reason: ActionRefusal::Blocked,
            ..
        }
    ));
    assert_eq!(board.read_task(&id).await.status, todo());
}

#[tokio::test]
async fn skip_archives_the_occurrence_once() {
    let board = board().await;
    let id = board.occurrence().await;
    let key = format!("generated:{id}");
    let basis = board.basis(&key).await;

    let first = board.gesture(&key, Action::Skip, basis.clone(), None).await;
    let again = board.gesture(&key, Action::Skip, basis, None).await;

    assert_eq!(first, WRITTEN);
    assert_eq!(again, HELD);
    board.undo().await;
    assert_eq!(board.read_task(&id).await.archival, TaskArchival::Live);
}

#[tokio::test]
async fn a_verdict_is_recorded_once_and_never_cleared() {
    let board = board().await;
    let id = board.commitment().await;
    let key = format!("commitment:{id}");

    let first = board.gesture(&key, Action::Kept, None, None).await;
    let again = board.gesture(&key, Action::Kept, None, None).await;
    let other = board.gesture(&key, Action::Broken, None, None).await;

    assert_eq!((first, again), (WRITTEN, HELD));
    assert_eq!(
        other,
        ActOutcome::Gone {
            now: Gone::Judged {
                verdict: Verdict::Kept
            }
        }
    );
    assert_eq!(board.verdict(&id).await, Verdict::Kept);
    board.undo().await;
    assert_eq!(board.verdict(&id).await, Verdict::Unresolved);
}

#[tokio::test]
async fn approve_releases_its_own_review_once_and_leaves_other_drafts() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let other = board.wait(&task, false).await;
    let mut db = board.session().await;
    for (wait, verdict, answer) in [
        (&review, Some(ReviewVerdict::ChangesRequested), Some("no")),
        (&other, None, Some("blue")),
    ] {
        let draft = crate::tasks::answer_drafts::DraftRequest {
            answer: answer.map(str::to_owned),
            verdict,
        };
        crate::tasks::answer_drafts::save_draft(&mut db, wait, draft, noon())
            .await
            .unwrap();
    }
    db.commit().await.unwrap();
    let key = format!("question:{review}");

    let first = board.gesture(&key, Action::Approve, None, None).await;
    let again = board.gesture(&key, Action::Approve, None, None).await;

    let told = ActOutcome::Done {
        note: Some(ActNote::StagedNotSent { text: "no".into() }),
        step: None,
    };
    assert_eq!((first, again), (told, HELD));
    let released = board.read_wait(&review).await;
    assert_eq!(released.status, ExpectationStatus::Released);
    assert_eq!(
        released.review.and_then(|review| review.verdict),
        Some(ReviewVerdict::Approved)
    );
    let mut db = board.session().await;
    let drafts = db.answer_drafts().list().await.unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].wait_id, other);
    drop(db);
    board.undo().await;
    assert_eq!(
        board.read_wait(&review).await.status,
        ExpectationStatus::Pending
    );
}

#[tokio::test]
async fn request_changes_needs_a_note_and_is_sent_once() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let key = format!("question:{review}");

    let empty = board
        .send(&key, Action::RequestChanges, None, Some("  "))
        .await;
    let first = board
        .send(&key, Action::RequestChanges, None, Some("Rename it"))
        .await;
    let again = board
        .send(&key, Action::RequestChanges, None, Some("Rename it"))
        .await;
    let approve = board.send(&key, Action::Approve, None, None).await;

    assert!(matches!(
        empty,
        ActOutcome::Refused {
            reason: ActionRefusal::EmptyText,
            ..
        }
    ));
    assert_eq!((first, again), (WRITTEN, HELD));
    assert_eq!(
        approve,
        ActOutcome::Gone {
            now: Gone::Answered
        }
    );
}

#[tokio::test]
async fn reply_answers_a_question_once_and_the_task_goes_back_to_its_agent() {
    let board = board().await;
    let task = board.agentic_task().await;
    let mut db = board.session().await;
    let claim = UpdateTaskRequest {
        status: Some(Status::Agentic(AgenticStatus::Todo)),
        ..Default::default()
    };
    write::update_task(&mut db, &task, claim, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
    let question = board.wait(&task, false).await;
    let key = format!("question:{question}");

    let first = board.gesture(&key, Action::Reply, None, Some("Blue")).await;
    let again = board.gesture(&key, Action::Reply, None, Some("Blue")).await;
    let differs = board.send(&key, Action::Reply, None, Some("Red")).await;

    assert_eq!((first, again), (WRITTEN, HELD));
    assert_eq!(
        differs,
        ActOutcome::Gone {
            now: Gone::Answered
        }
    );
    assert_eq!(
        board.read_wait(&question).await.answer.as_deref(),
        Some("Blue")
    );
    board.undo().await;
    assert_eq!(
        board.read_wait(&question).await.status,
        ExpectationStatus::Pending
    );
}

#[tokio::test]
async fn unlock_clears_the_hand_locks_that_hold_and_only_those() {
    let board = board().await;
    board.agentic_task().await;
    let mut db = board.session().await;
    let root =
        crate::access::model::NodeKey::new(crate::access::model::NodeTable::Domain, board.project);
    db.access().add_root(root).await.unwrap();
    let at = "2026-11-04T09:00:00";
    let holding = db
        .agents()
        .insert("holding", "work", "one", "digest", at)
        .await
        .unwrap();
    db.agents().set_claim(holding, root, at).await.unwrap();
    db.agents().set_locked(holding, true).await.unwrap();
    db.agents().set_account_locked("work", true).await.unwrap();
    let idle = db
        .agents()
        .insert("idle", "home", "two", "other", at)
        .await
        .unwrap();
    db.agents().set_locked(idle, true).await.unwrap();
    db.commit().await.unwrap();
    let basis = match board
        .send(CAPACITY_KEY, Action::Unlock, Some("stale".into()), None)
        .await
    {
        ActOutcome::Changed { offer, .. } => offer.basis,
        other => panic!("expected changed, got {other:?}"),
    };
    // A desktop offers Unlock by the agents listing, and must name the same state.
    let mut db = board.session().await;
    let listing = crate::agents::service::overview(&mut db, noon())
        .await
        .unwrap();
    drop(db);
    let listed = Subject::Capacity(actions::hand_locks_of(&listing));
    assert_eq!(actions::basis(&listed), basis);

    let first = board
        .gesture(CAPACITY_KEY, Action::Unlock, basis.clone(), None)
        .await;
    let again = board
        .gesture(CAPACITY_KEY, Action::Unlock, basis, None)
        .await;

    assert_eq!((first, again), (WRITTEN, HELD));
    let mut db = board.session().await;
    let agents = db.agents().all().await.unwrap();
    let locked: Vec<&str> = agents
        .iter()
        .filter(|agent| agent.locked)
        .map(|agent| agent.name.as_str())
        .collect();
    assert_eq!(locked, ["idle"]);
}

#[tokio::test]
async fn a_key_no_notification_has_is_refused_as_a_request() {
    let board = board().await;
    let request = ActRequest {
        key: "nonsense".into(),
        action: Action::Done,
        basis: None,
        text: None,
    };

    let error = press(&board.factory, &request, noon()).await.unwrap_err();

    assert_eq!(error.kind(), WireErrorKind::InvalidRequest);
}

/// Presses on a wait as the server does, and answers the step the press names.
async fn answered(board: &Board, key: &str, action: Action) -> crate::undo::model::GestureId {
    let mut db = board.factory.connect().await.unwrap();
    db.undo().open_gesture().await.unwrap();
    drop(db);
    let outcome = board.send(key, action, None, Some("Blue")).await;
    crate::undo::close_gesture(&board.factory, &board.stacks)
        .await
        .unwrap();
    let ActOutcome::Done {
        step: Some(step), ..
    } = outcome
    else {
        panic!("the press named no step: {outcome:?}");
    };
    crate::undo::model::GestureId(step)
}

#[tokio::test]
async fn an_approval_is_taken_back_and_the_review_reopens() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let key = format!("question:{review}");
    let step = answered(&board, &key, Action::Approve).await;

    let undone = undo(&board.factory, &board.stacks, &step, noon())
        .await
        .unwrap();
    let again = board.send(&key, Action::Approve, None, None).await;

    assert_eq!(undone, UndoOutcome::Undone);
    assert!(matches!(again, ActOutcome::Done { .. }), "{again:?}");
}

#[tokio::test]
async fn an_approval_is_not_taken_back_once_the_agent_has_finished_its_task() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let key = format!("question:{review}");
    let step = answered(&board, &key, Action::Approve).await;
    let mut db = board.session().await;
    let finish = UpdateTaskRequest {
        status: Some(Status::Agentic(AgenticStatus::Done)),
        ..Default::default()
    };
    write::update_task(&mut db, &task, finish, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();

    let undone = undo(&board.factory, &board.stacks, &step, noon())
        .await
        .unwrap();
    let still = board.send(&key, Action::Approve, None, None).await;

    assert_eq!(undone, UndoOutcome::Stale);
    assert!(matches!(still, ActOutcome::Already { .. }), "{still:?}");
}

async fn staged(board: &Board) -> Vec<(Option<String>, Option<ReviewVerdict>)> {
    let mut db = board.session().await;
    let drafts = db.answer_drafts().list().await.unwrap();
    drafts
        .into_iter()
        .map(|draft| (draft.answer, draft.verdict))
        .collect()
}

#[tokio::test]
async fn an_undone_answer_is_staged_again_and_a_new_press_replaces_it() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let key = format!("question:{review}");
    let step = answered(&board, &key, Action::RequestChanges).await;
    assert!(staged(&board).await.is_empty());

    undo(&board.factory, &board.stacks, &step, noon())
        .await
        .unwrap();

    assert_eq!(
        staged(&board).await,
        [(
            Some("Blue".to_owned()),
            Some(ReviewVerdict::ChangesRequested)
        )]
    );

    let approved = board.send(&key, Action::Approve, None, None).await;

    assert_eq!(
        approved,
        ActOutcome::Done {
            note: Some(ActNote::StagedNotSent {
                text: "Blue".into()
            }),
            step: None,
        }
    );
    assert!(staged(&board).await.is_empty());
}

#[tokio::test]
async fn a_staged_answer_written_in_the_app_is_told_of_and_comes_back_with_undo() {
    let board = board().await;
    let task = board.agentic_task().await;
    let question = board.wait(&task, false).await;
    let key = format!("question:{question}");
    let mut db = board.session().await;
    let typed = DraftRequest {
        answer: Some("Green, probably".into()),
        verdict: None,
    };
    save_draft(&mut db, &question, typed, noon()).await.unwrap();
    db.commit().await.unwrap();

    let step = answered(&board, &key, Action::Reply).await;
    undo(&board.factory, &board.stacks, &step, noon())
        .await
        .unwrap();

    assert_eq!(
        staged(&board).await,
        [(Some("Blue\n\nGreen, probably".to_owned()), None)]
    );
}

#[tokio::test]
async fn an_undone_approval_is_staged_again() {
    let board = board().await;
    let task = board.agentic_task().await;
    let review = board.wait(&task, true).await;
    let key = format!("question:{review}");
    let step = answered(&board, &key, Action::Approve).await;

    undo(&board.factory, &board.stacks, &step, noon())
        .await
        .unwrap();

    assert_eq!(
        staged(&board).await,
        [(None, Some(ReviewVerdict::Approved))]
    );
}
