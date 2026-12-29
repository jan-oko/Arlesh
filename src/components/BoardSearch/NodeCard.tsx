import { useTranslation } from "react-i18next";
import { useFoldReading } from "@/hooks/use-fold-reading";
import type { AnswerActions } from "@/hooks/use-answer-drafts";
import { pathToNode } from "@/utils/mindmap-tree";
import { aspectColorOf } from "@/utils/node-visuals";
import { hasNodeEditor } from "@/utils/node-meta";
import { commitmentGlyphState } from "@/utils/commitment-glyph";
import { stepChildCounts } from "@/utils/steps-card";
import { isNodeBlocked } from "@/utils/tree-layout";
import type { MindmapNode } from "@/utils/tree-layout";
import type { ZenTextSize } from "@/utils/zen-grid";
import CommitmentIcon from "@/components/NodeIcon/CommitmentIcon";
import ExpectationIcon from "@/components/NodeIcon/ExpectationIcon";
import ZenTaskCard from "@/components/ZenView/ZenTaskCard";
import ZenJudgedCard from "@/components/ZenView/ZenJudgedCard";
import StepCard from "@/components/StepsView/StepCard";
import styles from "./NodeCardModal.module.css";

const CARD_WIDTH = 440;
const ZEN_TEXT: ZenTextSize = { title: 22, path: 13, badge: 17, padding: 24, titleLines: 3 };
/** The height a Steps card is told it has, which decides how many Info notes it lists. */
const STEP_CARD_HEIGHT = 280;

const noop = (): void => {};

interface Props {
  tree: MindmapNode;
  node: MindmapNode;
  answers: AnswerActions;
  onStep: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
}

/**
 * A node as the card its kind has: a Task the Zen View's, a Commitment or a wait the same card
 * around its own glyph, and every other kind the Steps View's.
 */
export default function NodeCard({ tree, node, answers, onStep, onOpenEditor }: Props) {
  const { t } = useTranslation(["listView", "stepsView"]);
  const reading = useFoldReading();
  const aspectColor = node.color ?? aspectColorOf(tree, node.id);
  const ancestors = pathToNode(tree, node.id).slice(1, -1);
  const path = ancestors.map((ancestor) => ancestor.title);
  const washed: MindmapNode = aspectColor === undefined ? node : { ...node, color: aspectColor };
  const openEditor = () => onOpenEditor(node.id);
  const step = () => onStep(node.id);

  if (node.kind === "task") {
    const reasons = [...(node.blockReasons ?? []), ...(node.virtualBlockers ?? [])].join("; ");
    return (
      <ZenTaskCard
        row={{ node: washed, ancestors: [...ancestors] }}
        blockedReason={isNodeBlocked(node) ? reasons : undefined}
        corners="" width={CARD_WIDTH} height={null} text={ZEN_TEXT}
        showBadges showOverdueBorder isSelected={false} isFocusExempt={false} isEditingTitle={false}
        onSelect={noop} onOpenEditor={openEditor} onCommitTitle={noop} onCancelTitleEdit={noop}
        onCycleStatus={onStep} answers={answers}
      />
    );
  }

  if (node.kind === "commitment" || node.kind === "expectation") {
    const isCommitment = node.kind === "commitment";
    return (
      <ZenJudgedCard
        node={washed} path={path} width={CARD_WIDTH} text={ZEN_TEXT}
        renderGlyph={(drawn, r) => isCommitment ? (
          <CommitmentIcon
            cx={r} cy={r} r={r * 0.9} color="var(--card-text-strong)" opacity={1}
            state={commitmentGlyphState(drawn.verdict, drawn.expired === true)}
          />
        ) : (
          <ExpectationIcon cx={r} cy={r} r={r * 0.9} color="var(--card-text-strong)" opacity={1} status={drawn.status} />
        )}
        onStep={step}
        stepLabel={isCommitment ? t("listView:cycleVerdict") : t("listView:releaseToggle")}
        onOpenEditor={openEditor}
      />
    );
  }

  return (
    <div className={styles.step}>
      <StepCard
        node={node} path={path} aspectColor={aspectColor} cardHeight={STEP_CARD_HEIGHT}
        // Only a Goal's glyph steps: a Project's status is text, and a template's glyph a picture.
        {...(node.kind === "goal" ? { onStepStatus: onStep } : {})}
        isHeader={false} isSelected={false}
        counts={stepChildCounts(reading.drawHost(node), node)}
        onSelect={noop} onDescend={noop}
        onOpenEditor={hasNodeEditor(node) ? openEditor : undefined}
        isEditingTitle={false} onCommitTitle={noop} onCancelTitleEdit={noop}
      />
    </div>
  );
}
