//! The composite operations on Agents: attaching, claiming, viewing, reporting usage and the
//! capacity they derive.
//!
//! Each gathers what a rule needs — the board's shape, the user's roots, the other agents' Claims,
//! the accounts' reports — and hands it to [`super::rules`]; the rules decide. Times arrive as
//! `now`, never read here, except [`normalise_time`], which turns a client's spelling of an
//! instant into the local one the tables keep.

use std::collections::HashMap;

use chrono::NaiveDateTime;

use super::{
    error::AgentError,
    model::{
        Account, Agent, AgentAction, AgentId, AgentStanding, AgentSummary, AgentsOverview,
        CapacityCause, ClaimStatus, IssuedPin, UsageWindow,
    },
    rules::{
        children,
        claims::{self, Held, Lineage, Refusal},
        expiry, names, pins,
        usage::{self, Window},
    },
    secret,
};
use crate::{
    access::{self, model::NodeKey, resolve::AccessMap},
    capacity::blocks::Blocking,
    database::session::{Db, SessionFactory, SessionMode},
};

/// The stored spelling of an instant: local, to the second, ISO 8601.
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";

/// The name an agent gets when it gives none.
const DEFAULT_NAME: &str = "agent";

/// The account an agent works under when it names none.
const DEFAULT_ACCOUNT: &str = "default";

/// The name a child agent gets when its subagent has no description.
const DEFAULT_CHILD_NAME: &str = "subagent";

/// The longest session id kept.
const MAX_SESSION_ID: usize = 128;

/// What an attach presents to be let in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Credential {
    /// A one-time PIN from a signed-in client: makes a new Agent, or, for a session that already
    /// has one, becomes that Agent again with a fresh token.
    Pin(String),
    /// The token a previous attach answered: brings the same Agent back.
    Token(String),
}

/// A request to attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachRequest {
    /// What lets it in.
    pub credential: Credential,
    /// The client's session id.
    pub session_uuid: String,
    /// The name it asks for; made unique. Ignored when it attaches with a token.
    pub name: Option<String>,
    /// The account it works under. Ignored when it attaches with a token.
    pub account: Option<String>,
}

/// The answer to an attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    /// The Agent, as it stands.
    pub agent: Agent,
    /// The agent token, shown this once: only when a PIN made or renewed the Agent.
    pub token: Option<String>,
}

/// An Agent's view of the board and where its Claim stands.
#[derive(Debug, Clone)]
pub struct AgentView {
    /// The Agent.
    pub agent: Agent,
    /// What it may see and write: its Claim's subtree, or nothing.
    pub map: AccessMap,
    /// Where its Claim stands.
    pub standing: AgentStanding,
}

fn format_time(time: NaiveDateTime) -> String {
    time.format(TIME_FORMAT).to_string()
}

fn parse_time(text: &str) -> Result<NaiveDateTime, AgentError> {
    NaiveDateTime::parse_from_str(text, TIME_FORMAT)
        .map_err(|_| AgentError::Corrupt(format!("stored time {text:?}")))
}

/// `text` — an ISO 8601 instant, with or without an offset — as the local time the tables keep:
/// the wall clock of the zone the server was told ([`crate::clock`]), which is the one `now` is
/// read in, so a usage window resets when its report said.
pub fn normalise_time(text: &str) -> Result<String, AgentError> {
    normalise_time_in(text, crate::clock::time_zone())
}

/// [`normalise_time`] into `zone`, or the machine's local zone when there is none.
fn normalise_time_in(text: &str, zone: Option<chrono_tz::Tz>) -> Result<String, AgentError> {
    if let Ok(zoned) = chrono::DateTime::parse_from_rfc3339(text) {
        return Ok(format_time(crate::clock::wall_clock_at(
            zoned.with_timezone(&chrono::Utc),
            zone,
        )));
    }
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f")
        .map(format_time)
        .map_err(|_| AgentError::Invalid(format!("{text:?} is not an ISO 8601 date and time")))
}

/// Asks for a PIN to give an agent. The caller must be a signed-in client.
#[tracing::instrument(skip(db))]
pub async fn issue_pin<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<IssuedPin, AgentError> {
    db.agents().purge_pins(&format_time(now)).await?;
    if db.agents().pending_pins().await? >= pins::MAX_PENDING {
        return Err(AgentError::TooManyPins);
    }
    let expires_at = format_time(now + pins::lifetime());
    for _ in 0..20 {
        let pin = secret::random_pin()?;
        if db
            .agents()
            .insert_pin(&pin, &format_time(now), &expires_at)
            .await?
        {
            return Ok(IssuedPin { pin, expires_at });
        }
    }
    Err(AgentError::TooManyPins)
}

/// Counts the PIN against the door and uses it up. A wrong PIN is counted, and a run of them
/// empties the table of PINs, so a guess cannot be followed by a lucky second.
async fn redeem_pin<M: SessionMode>(
    db: &mut Db<M>,
    pin: &str,
    now: NaiveDateTime,
) -> Result<(), AgentError> {
    let stamp = format_time(now);
    db.agents().purge_pins(&stamp).await?;
    let since = format_time(now - pins::failure_memory());
    if door_shut(db, &since, now).await? {
        return Err(AgentError::PinLockedOut);
    }
    let Some(expires) = db.agents().take_pin(pin).await? else {
        db.agents().record_pin_failure(&stamp).await?;
        if door_shut(db, &since, now).await? {
            db.agents().clear_pins().await?;
        }
        return Err(AgentError::PinInvalid);
    };
    if pins::live(parse_time(&expires)?, now) {
        Ok(())
    } else {
        Err(AgentError::PinInvalid)
    }
}

async fn door_shut<M: SessionMode>(
    db: &mut Db<M>,
    since: &str,
    now: NaiveDateTime,
) -> Result<bool, AgentError> {
    let failures: Result<Vec<_>, _> = db
        .agents()
        .pin_failures(since)
        .await?
        .iter()
        .map(|text| parse_time(text))
        .collect();
    Ok(pins::locked_out(&failures?, now))
}

/// Attaches a session: with a PIN it makes an Agent and answers its token; with a token it brings
/// the Agent back. Claiming is a step of its own ([`claim`]), made once the session is bound, so a
/// caller that has not proved itself learns nothing about the board.
///
/// A wrong PIN is counted even though the attach fails.
#[tracing::instrument(skip(factory, request), fields(session = %request.session_uuid))]
pub async fn attach(
    factory: &SessionFactory,
    now: NaiveDateTime,
    request: AttachRequest,
) -> Result<Attached, AgentError> {
    let session = request.session_uuid.trim().to_owned();
    if session.is_empty() || session.chars().count() > MAX_SESSION_ID {
        return Err(AgentError::Invalid(
            "session_id must be the client's session id, up to 128 characters".to_owned(),
        ));
    }
    let mut db = factory.begin().await?;
    let stamp = format_time(now);
    let (id, token) = match &request.credential {
        Credential::Pin(pin) => {
            if let Err(error) = redeem_pin(&mut db, pin, now).await {
                // Commit so the failure counts, though the attach does not go through.
                db.commit().await?;
                return Err(error);
            }
            // Only a PIN that was just redeemed gets here: a session id alone never becomes an
            // Agent. A session that already has a top-level Agent is that Agent again, with a
            // fresh token (the old one stops working), not a `name-2` beside it.
            match db.agents().by_session(&session).await? {
                Some(existing) => {
                    let token = secret::random_token()?;
                    db.agents()
                        .set_token(existing.id, &secret::digest(&token), &stamp)
                        .await?;
                    (existing.id, Some(token))
                }
                None => make_agent(&mut db, &request, &session, &stamp).await?,
            }
        }
        Credential::Token(token) => {
            let agent = db
                .agents()
                .by_token(&secret::digest(token))
                .await?
                .ok_or(AgentError::TokenInvalid)?;
            db.agents().rebind(agent.id, &session, &stamp).await?;
            (agent.id, None)
        }
    };
    expire_unseen(&mut db, now).await?;
    let agent = db.agents().get(id).await?.ok_or(AgentError::NotFound(id))?;
    db.commit().await?;
    Ok(Attached { agent, token })
}

/// Makes the Agent a PIN attach asked for, named uniquely, and answers it with its first token.
async fn make_agent<M: SessionMode>(
    db: &mut Db<M>,
    request: &AttachRequest,
    session: &str,
    stamp: &str,
) -> Result<(AgentId, Option<String>), AgentError> {
    let name = names::tidy(request.name.as_deref().unwrap_or(DEFAULT_NAME))
        .unwrap_or_else(|| DEFAULT_NAME.to_owned());
    let taken: Vec<String> = db
        .agents()
        .all()
        .await?
        .into_iter()
        .map(|agent| agent.name)
        .collect();
    let account = names::tidy(request.account.as_deref().unwrap_or(DEFAULT_ACCOUNT))
        .unwrap_or_else(|| DEFAULT_ACCOUNT.to_owned());
    db.agents().ensure_account(&account).await?;
    let token = secret::random_token()?;
    let id = db
        .agents()
        .insert(
            &names::unique(&name, &taken),
            &account,
            session,
            &secret::digest(&token),
            stamp,
        )
        .await?;
    Ok((id, Some(token)))
}

/// Removes every top-level Agent that holds no Claim and was not seen for
/// [`expiry::UNSEEN_DAYS`] days, with its children, as a removal by hand does ([`act`]). Answers
/// how many went. An Agent that holds a Claim, active or paused, or has a child that does, stays.
#[tracing::instrument(skip(db))]
pub async fn expire_unseen<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<usize, AgentError> {
    let agents = db.agents().all().await?;
    let mut removed = 0;
    for agent in agents.iter().filter(|agent| agent.parent_id.is_none()) {
        let last_seen = agent.last_seen_at.as_deref().unwrap_or(&agent.created_at);
        let Ok(last_seen) = parse_time(last_seen) else {
            continue;
        };
        let standing = expiry::Standing {
            holds_claim: agent.claim.is_some(),
            child_holds_claim: agents
                .iter()
                .any(|child| child.parent_id == Some(agent.id) && child.claim.is_some()),
            last_seen,
        };
        if expiry::expired(standing, now) && db.agents().delete(agent.id).await? {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Notes that the Agent's session made a call at `now`, so a long-lived session is not taken for
/// a leftover.
#[tracing::instrument(skip(db))]
pub async fn note_activity<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
    now: NaiveDateTime,
) -> Result<(), AgentError> {
    db.agents().touch(id, &format_time(now)).await
}

/// The facts a Claim is judged against: the board's shape, what the user's roots open, and every
/// agent.
struct Ground {
    lineage: Lineage,
    user_map: AccessMap,
    agents: Vec<Agent>,
    nodes: Vec<crate::access::model::StoredNode>,
}

impl Ground {
    async fn read<M: SessionMode>(db: &mut Db<M>) -> Result<Self, AgentError> {
        let nodes = access::stored_nodes(db).await?;
        let roots = db.access().roots().await?;
        Ok(Self {
            lineage: Lineage::of(&nodes),
            user_map: AccessMap::resolve(&nodes, &roots),
            agents: db.agents().all().await?,
            nodes,
        })
    }

    /// Every active Claim, as the rules hold them.
    fn held(&self) -> Vec<Held> {
        self.agents
            .iter()
            .filter_map(|agent| {
                let claim = agent.claim.as_ref()?;
                (claim.status == ClaimStatus::Active).then(|| Held {
                    agent: agent.id,
                    parent: agent.parent_id,
                    root: claim.root,
                    claimed_at: claim.claimed_at.clone(),
                })
            })
            .collect()
    }

    fn name_of(&self, id: AgentId) -> String {
        self.agents
            .iter()
            .find(|agent| agent.id == id)
            .map_or_else(|| id.to_string(), |agent| agent.name.clone())
    }

    fn find(&self, id: AgentId) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    /// The parent of a child agent, if `agent` is one and its parent is still there.
    fn parent_of(&self, agent: &Agent) -> Option<&Agent> {
        agent.parent_id.and_then(|parent| self.find(parent))
    }

    /// Whether `agent` may hold an active Claim on `node`. A child may only claim inside its
    /// parent's Claim, which plays for it the part the user's MCP roots play for an agent.
    fn permit(&self, agent: AgentId, node: NodeKey) -> Result<(), AgentError> {
        let readable = self.user_map.can_read(node);
        let parent = self.find(agent).and_then(|found| found.parent_id);
        if parent.is_some() && !(readable && self.parent_claim_contains(agent, node)) {
            return Err(AgentError::OutsideParentClaim(node));
        }
        claims::check(&self.lineage, node, readable, &self.held(), agent, parent).map_err(
            |refusal| match refusal {
                Refusal::OutsideRoots => AgentError::OutsideRoots(node),
                Refusal::Overlaps { holder } => AgentError::Overlaps {
                    node,
                    holder: self.name_of(holder),
                },
            },
        )
    }

    /// Whether `node` lies inside the Claim of `child`'s parent, while that Claim gives the parent
    /// a view (active or paused).
    fn parent_claim_contains(&self, child: AgentId, node: NodeKey) -> bool {
        let Some(parent) = self.find(child).and_then(|found| self.parent_of(found)) else {
            return false;
        };
        let shadowed = claims::shadowed(&self.lineage, &self.held());
        let gives_view = matches!(
            self.standing_of(parent, &shadowed),
            AgentStanding::Active | AgentStanding::Paused
        );
        let inside = parent
            .claim
            .as_ref()
            .is_some_and(|claim| self.lineage.within(node, claim.root));
        gives_view && inside
    }

    /// Where an agent's Claim stands, given the Claims that are shadowed.
    fn standing_of(
        &self,
        agent: &Agent,
        shadowed: &std::collections::HashSet<AgentId>,
    ) -> AgentStanding {
        let claim = agent.claim.as_ref().map(|claim| (claim.status, claim.root));
        let readable = agent
            .claim
            .as_ref()
            .is_some_and(|claim| self.user_map.can_read(claim.root));
        let is_shadowed = shadowed.contains(&agent.id);
        let Some(parent) = agent.parent_id else {
            return claims::standing(claim, readable, is_shadowed);
        };
        let parent_standing = self
            .find(parent)
            .map_or(AgentStanding::Unreachable, |found| {
                self.standing_of(found, shadowed)
            });
        let inside_parent = readable
            && self
                .parent_of(agent)
                .and_then(|found| found.claim.as_ref())
                .zip(agent.claim.as_ref())
                .is_some_and(|(held, own)| self.lineage.within(own.root, held.root));
        claims::child_standing(claim, inside_parent, parent_standing, is_shadowed)
    }

    /// The agent whose account and locks decide `agent`'s capacity: itself, or its parent for a
    /// child.
    fn capacity_basis<'ground>(&'ground self, agent: &'ground Agent) -> &'ground Agent {
        self.parent_of(agent).unwrap_or(agent)
    }
}

/// Gives the Agent an active Claim on `node`, replacing any it held, if the rules allow.
async fn claim_in<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
    node: NodeKey,
    now: NaiveDateTime,
) -> Result<(), AgentError> {
    let ground = Ground::read(db).await?;
    let agent = ground
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .ok_or(AgentError::NotFound(id))?;
    if let Some(claim) = &agent.claim {
        if claim.root == node && claim.status == ClaimStatus::Active {
            return Ok(());
        }
    }
    ground.permit(id, node)?;
    db.agents().set_claim(id, node, &format_time(now)).await?;
    Ok(())
}

/// Gives the Agent an active Claim on `node`, replacing any it held. Refused when `node` is not
/// inside the user's MCP roots, or overlaps another agent's active Claim.
#[tracing::instrument(skip(db))]
pub async fn claim<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
    node: NodeKey,
    now: NaiveDateTime,
) -> Result<Agent, AgentError> {
    claim_in(db, id, node, now).await?;
    db.agents().get(id).await?.ok_or(AgentError::NotFound(id))
}

/// Applies a change to an Agent: what the agent does to itself, and what the user does by hand.
#[tracing::instrument(skip(db))]
pub async fn act<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
    action: AgentAction,
) -> Result<Option<Agent>, AgentError> {
    let agent = db.agents().get(id).await?.ok_or(AgentError::NotFound(id))?;
    match action {
        AgentAction::Pause => {
            agent.claim.as_ref().ok_or(AgentError::NoClaim(id))?;
            db.agents().set_paused(id, true).await?;
        }
        AgentAction::Resume => {
            let held = agent.claim.as_ref().ok_or(AgentError::NoClaim(id))?;
            if held.status == ClaimStatus::Paused {
                Ground::read(db).await?.permit(id, held.root)?;
                db.agents().set_paused(id, false).await?;
            }
        }
        AgentAction::Release => {
            agent.claim.as_ref().ok_or(AgentError::NoClaim(id))?;
            db.agents().clear_claim(id).await?;
        }
        AgentAction::Lock { .. } if agent.parent_id.is_some() => {
            return Err(AgentError::NotForChild(
                "a child agent's capacity follows its parent, so it cannot be locked",
            ));
        }
        AgentAction::Lock { locked } => db.agents().set_locked(id, locked).await?,
        AgentAction::Remove => {
            db.agents().delete(id).await?;
            return Ok(None);
        }
    }
    db.agents().get(id).await
}

/// Locks or unlocks a whole account by hand.
#[tracing::instrument(skip(db))]
pub async fn set_account_locked<M: SessionMode>(
    db: &mut Db<M>,
    label: &str,
    locked: bool,
) -> Result<(), AgentError> {
    let label = names::tidy(label)
        .ok_or_else(|| AgentError::Invalid("an account needs a label".to_owned()))?;
    db.agents().set_account_locked(&label, locked).await
}

/// Records what an agent reports of its account's limit windows. Each window is kept as its last
/// report; a report for a window already known replaces it.
#[tracing::instrument(skip(db, windows))]
pub async fn report_usage<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
    windows: &[UsageWindow],
    now: NaiveDateTime,
) -> Result<(), AgentError> {
    let agent = db.agents().get(id).await?.ok_or(AgentError::NotFound(id))?;
    if agent.parent_id.is_some() {
        return Err(AgentError::NotForChild(
            "a child agent's usage is its parent's account's",
        ));
    }
    for window in windows {
        let kind = names::tidy(&window.kind)
            .ok_or_else(|| AgentError::Invalid("a usage window needs a kind".to_owned()))?;
        if !window.percent_used.is_finite() || window.percent_used < 0.0 {
            return Err(AgentError::Invalid(format!(
                "percent_used for {kind} must be a number from 0 up"
            )));
        }
        let reported = UsageWindow {
            kind,
            percent_used: window.percent_used,
            resets_at: normalise_time(&window.resets_at)?,
        };
        db.agents()
            .record_usage(&agent.account, &reported, &format_time(now))
            .await?;
    }
    Ok(())
}

/// What an Agent sees and where its Claim stands, as the board stands now.
///
/// Its view is its Claim's subtree **intersected** with what the user's MCP roots open, so a Claim
/// whose root has since left them, gone private or been deleted sees nothing, and a Claim set
/// aside because an older one now overlaps it sees nothing either. A paused Claim reads and writes
/// nothing. Judged afresh on every call: a node moved into or out of the subtree changes the next
/// answer.
#[tracing::instrument(skip(db))]
pub async fn view<M: SessionMode>(
    db: &mut Db<M>,
    id: AgentId,
) -> Result<Option<AgentView>, AgentError> {
    let ground = Ground::read(db).await?;
    let Some(agent) = ground.agents.iter().find(|agent| agent.id == id).cloned() else {
        return Ok(None);
    };
    let shadowed = claims::shadowed(&ground.lineage, &ground.held());
    let standing = ground.standing_of(&agent, &shadowed);
    let roots: Vec<NodeKey> = match (&agent.claim, standing) {
        (Some(claim), AgentStanding::Active | AgentStanding::Paused) => vec![claim.root],
        _ => Vec::new(),
    };
    let map = AccessMap::resolve(&ground.nodes, &roots);
    let map = if standing == AgentStanding::Paused {
        map.read_only()
    } else {
        map
    };
    Ok(Some(AgentView {
        agent,
        map,
        standing,
    }))
}

/// The accounts, with the windows each has reported.
async fn accounts<M: SessionMode>(db: &mut Db<M>) -> Result<Vec<Account>, AgentError> {
    let mut windows: HashMap<String, Vec<UsageWindow>> = HashMap::new();
    for (account, window) in db.agents().usage().await? {
        windows.entry(account).or_default().push(window);
    }
    let mut known = db.agents().accounts().await?;
    for account in windows.keys() {
        if !known.iter().any(|(label, _)| label == account) {
            known.push((account.clone(), false));
        }
    }
    known.sort();
    Ok(known
        .into_iter()
        .map(|(label, locked)| Account {
            windows: windows.remove(&label).unwrap_or_default(),
            label,
            locked,
        })
        .collect())
}

fn usage_windows(account: &Account) -> Result<Vec<Window>, AgentError> {
    account
        .windows
        .iter()
        .map(|window| {
            Ok(Window {
                kind: window.kind.clone(),
                percent_used: window.percent_used,
                resets_at: parse_time(&window.resets_at)?,
            })
        })
        .collect()
}

/// Why `agent` is at capacity at `now`, given the accounts, or `None`.
fn cause_for(
    agent: &Agent,
    accounts: &[Account],
    now: NaiveDateTime,
) -> Result<Option<CapacityCause>, AgentError> {
    let account = accounts
        .iter()
        .find(|account| account.label == agent.account);
    let windows = account.map(usage_windows).transpose()?.unwrap_or_default();
    Ok(usage::cause(
        agent.locked,
        account.is_some_and(|account| account.locked),
        &windows,
        now,
    ))
}

/// Every Agent and account, as Settings → Agents lists them.
#[tracing::instrument(skip(db))]
pub async fn overview<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<AgentsOverview, AgentError> {
    let ground = Ground::read(db).await?;
    let accounts = accounts(db).await?;
    let shadowed = claims::shadowed(&ground.lineage, &ground.held());
    let agents = ground
        .agents
        .iter()
        .map(|agent| {
            Ok(AgentSummary {
                standing: ground.standing_of(agent, &shadowed),
                at_capacity: cause_for(ground.capacity_basis(agent), &accounts, now)?,
                agent: agent.clone(),
            })
        })
        .collect::<Result<Vec<_>, AgentError>>()?;
    Ok(AgentsOverview { agents, accounts })
}

/// Settings → Agents' list: first the Agents that expired are removed ([`expire_unseen`]), then
/// every Agent and account as they stand. Answers the overview and how many Agents went, so the
/// caller commits and announces only when something did.
#[tracing::instrument(skip(db))]
pub async fn overview_after_expiry<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<(AgentsOverview, usize), AgentError> {
    let removed = expire_unseen(db, now).await?;
    Ok((overview(db, now).await?, removed))
}

/// What the capacity blocks cover now: the Claim of each agent that is at capacity.
///
/// Only a Claim that is active and in force counts. A paused Claim is free for another agent, and
/// a shadowed or unreachable one covers nothing.
#[tracing::instrument(skip(db))]
pub async fn blocking<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<Blocking, AgentError> {
    if db.agents().all().await?.is_empty() {
        return Ok(Blocking::default());
    }
    let ground = Ground::read(db).await?;
    let accounts = accounts(db).await?;
    let shadowed = claims::shadowed(&ground.lineage, &ground.held());
    let mut subtrees = Vec::new();
    for agent in ground
        .agents
        .iter()
        .filter(|agent| agent.parent_id.is_none())
    {
        let Some(claim) = &agent.claim else { continue };
        if ground.standing_of(agent, &shadowed) != AgentStanding::Active {
            continue;
        }
        if cause_for(agent, &accounts, now)?.is_some() {
            subtrees.push(claim.root);
        }
    }
    Ok(Blocking { subtrees })
}

/// What holds the capacity lock set: the hand locks a user can clear, and the usage windows they
/// cannot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapacityHold {
    /// The agents locked by hand.
    pub locked_agents: Vec<AgentId>,
    /// The accounts locked by hand, by label.
    pub locked_accounts: Vec<String>,
    /// When the last full usage window holding the lock resets.
    pub usage_resets_at: Option<String>,
}

/// Why the capacity lock reads set, over the agents [`blocking`] counts: a lock or a full window
/// on an agent with no active Claim holds nothing.
#[tracing::instrument(skip(db))]
pub async fn capacity_hold<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<CapacityHold, AgentError> {
    let ground = Ground::read(db).await?;
    let accounts = accounts(db).await?;
    let shadowed = claims::shadowed(&ground.lineage, &ground.held());
    let mut hold = CapacityHold::default();
    let mut resets: Vec<NaiveDateTime> = Vec::new();
    for agent in ground.agents.iter().filter(|agent| {
        agent.parent_id.is_none()
            && agent.claim.is_some()
            && ground.standing_of(agent, &shadowed) == AgentStanding::Active
    }) {
        let account = accounts
            .iter()
            .find(|account| account.label == agent.account);
        if agent.locked {
            hold.locked_agents.push(agent.id);
        }
        if account.is_some_and(|account| account.locked) {
            hold.locked_accounts.push(agent.account.clone());
        }
        let windows = account.map(usage_windows).transpose()?.unwrap_or_default();
        resets.extend(usage::full_until(&windows, now).map(|window| window.resets_at));
    }
    hold.locked_accounts.sort();
    hold.locked_accounts.dedup();
    hold.usage_resets_at = resets.into_iter().max().map(format_time);
    Ok(hold)
}

/// Registers a subagent of the Agent `parent` as a child Agent, named `name` (made unique) and
/// working under the parent's account, for the client's subagent `client_id`. Answers the child
/// and its sub-token, shown this once. Registering the same `client_id` again answers the same
/// child with a **new** sub-token and the old one stops working: the parent has lost the token and
/// no one else can ask. A child cannot register children.
#[tracing::instrument(skip(db))]
pub async fn register_child<M: SessionMode>(
    db: &mut Db<M>,
    parent: AgentId,
    name: &str,
    client_id: &str,
    now: NaiveDateTime,
) -> Result<(Agent, Option<String>), AgentError> {
    let client_id = client_id.trim();
    if client_id.is_empty() || client_id.chars().count() > MAX_SESSION_ID {
        return Err(AgentError::Invalid(
            "client_id must be the client's id for the subagent, up to 128 characters".to_owned(),
        ));
    }
    let owner = db
        .agents()
        .get(parent)
        .await?
        .ok_or(AgentError::NotFound(parent))?;
    if owner.parent_id.is_some() {
        return Err(AgentError::NotForChild(
            "a child agent cannot register children",
        ));
    }
    let stamp = format_time(now);
    if let Some(known) = db.agents().child_by_client(parent, client_id).await? {
        // The parent registering a subagent it already registered has lost the token (a mod that
        // lost its record), and only the parent can ask: it gets a new one and the old stops.
        let token = secret::random_token()?;
        db.agents()
            .set_child_token(known.id, &secret::digest(&token), &stamp)
            .await?;
        let known = db
            .agents()
            .get(known.id)
            .await?
            .ok_or(AgentError::NotFound(known.id))?;
        return Ok((known, Some(token)));
    }
    let name = names::tidy(name).unwrap_or_else(|| DEFAULT_CHILD_NAME.to_owned());
    let taken: Vec<String> = db
        .agents()
        .all()
        .await?
        .into_iter()
        .map(|agent| agent.name)
        .collect();
    let token = secret::random_token()?;
    let id = db
        .agents()
        .insert_child(
            parent,
            &names::unique(&name, &taken),
            &owner.account,
            client_id,
            &secret::digest(&token),
            &stamp,
        )
        .await?;
    let child = db.agents().get(id).await?.ok_or(AgentError::NotFound(id))?;
    Ok((child, Some(token)))
}

/// What happened when a parent finished with the child of its stopped subagent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finished {
    /// Whether the child was removed.
    pub removed: bool,
    /// What it still holds, when it was kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<children::Holds>,
}

/// The parent is done with the subagent `client_id`, which has stopped: its child is **removed
/// unless it still holds something open** (see [`children`]). A child of that name that is not
/// there is already gone, which is the same answer.
#[tracing::instrument(skip(db))]
pub async fn finish_child<M: SessionMode>(
    db: &mut Db<M>,
    parent: AgentId,
    client_id: &str,
) -> Result<Finished, AgentError> {
    // Looked for under every Agent of the session, so a child left under an earlier Agent of the
    // same session (a session that was given a second one) is still finished.
    let Some(child) = db
        .agents()
        .child_in_session(parent, client_id.trim())
        .await?
    else {
        return Ok(Finished {
            removed: true,
            holds: None,
        });
    };
    let claimed = match &child.claim {
        None => children::Claimed::Nothing,
        Some(claim) if claim.root.node_kind == crate::access::model::NodeTable::Task => {
            match db.agents().task_holding(claim.root.node_id).await? {
                Some((status, open_waits)) => children::Claimed::Task {
                    on_agent: status == "on_agent",
                    open_waits,
                },
                None => children::Claimed::Nothing,
            }
        }
        Some(_) => children::Claimed::Other,
    };
    let holds = children::holds(claimed);
    if holds.is_none() {
        db.agents().delete(child.id).await?;
    }
    Ok(Finished {
        removed: holds.is_none(),
        holds,
    })
}

/// The child of `parent` whose sub-token this is. Refused unless one is.
#[tracing::instrument(skip_all)]
pub async fn child_for_sub_token<M: SessionMode>(
    db: &mut Db<M>,
    parent: AgentId,
    token: &str,
) -> Result<AgentId, AgentError> {
    db.agents()
        .child_by_token(parent, &secret::digest(token))
        .await?
        .map(|child| child.id)
        .ok_or(AgentError::SubTokenInvalid)
}

/// The Agent whose token this is, when it still exists.
#[tracing::instrument(skip_all)]
pub async fn agent_for_token<M: SessionMode>(
    db: &mut Db<M>,
    token: &str,
) -> Result<Option<AgentId>, AgentError> {
    Ok(db
        .agents()
        .by_token(&secret::digest(token))
        .await?
        .map(|agent| agent.id))
}

/// Issues the server's connect token, replacing the old one, and answers it: shown this once.
#[tracing::instrument(skip(db))]
pub async fn issue_connect_token<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
) -> Result<String, AgentError> {
    let token = secret::random_token()?;
    db.agents()
        .set_connect_token(&secret::digest(&token), &format_time(now))
        .await?;
    Ok(token)
}

/// Whether `token` is the server's connect token. A use is recorded.
#[tracing::instrument(skip_all)]
pub async fn connect_token_is_valid<M: SessionMode>(
    db: &mut Db<M>,
    token: &str,
    now: NaiveDateTime,
) -> Result<bool, AgentError> {
    db.agents()
        .connect_token_matches(&secret::digest(token), &format_time(now))
        .await
}

#[cfg(test)]
mod tests;
