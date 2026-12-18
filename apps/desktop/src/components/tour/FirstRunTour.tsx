import { useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Translate } from "../../i18n";
import { setStatistics } from "../../shared/commands";
import type { AppSettingsState } from "../../shared/useAppSettings";
import { tourSteps } from "./tour-steps";
import { useStepLayout } from "./useStepLayout";

const PRODUCT = "VDS Guardian";

interface FirstRunTourProps { app: AppSettingsState; t: Translate; onFinish: () => void }

/**
 * The first-run tour (studio standard `set-first-run`): one step per main part of the window, Skip
 * always there, and the statistics question (`stat-consent`) as the last step when it has not been
 * answered. Skipping leaves statistics off. A modal dialog: nothing behind it can be used meanwhile.
 */
export function FirstRunTour({ app, t, onFinish }: FirstRunTourProps) {
  const [withConsent] = useState(() => !app.settings?.statisticsAsked);
  const [index, setIndex] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const card = useRef<HTMLElement>(null);
  const total = tourSteps.length + (withConsent ? 1 : 0);
  const step = tourSteps[index];
  // Opened before the card is measured: a closed dialog has no size.
  useLayoutEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => { if (element?.open) element.close(); };
  }, []);
  const layout = useStepLayout(step?.anchor, card, index);
  useLayoutEffect(() => card.current?.querySelector<HTMLElement>("[data-main]")?.focus(), [index]);
  const onKeyDown = (event: KeyboardEvent<HTMLDialogElement>) => {
    if (event.key !== "Escape") return;
    event.preventDefault(); event.stopPropagation(); onFinish();
  };
  const answer = async (enabled: boolean) => { if (await app.apply(() => setStatistics(enabled))) onFinish(); };
  const count = t("tour.step").replace("{n}", String(index + 1)).replace("{total}", String(total));
  return (
    <dialog ref={dialog} className="tour" aria-labelledby="tour-title" onKeyDown={onKeyDown} onCancel={(event) => { event.preventDefault(); onFinish(); }}>
      {layout.part && <div className="tour__spot" style={{ left: layout.part.x, top: layout.part.y, width: layout.part.width, height: layout.part.height }} />}
      <section ref={card} key={index} className="tour__card pa-toast-in" data-alone={!layout.part || undefined} style={{ left: layout.x, top: layout.y }}>
        <header className="tour__head">
          <small>{count}</small>
          <button className="tour__skip" type="button" onClick={onFinish}>{t("tour.skip")}</button>
        </header>
        {step ? (
          <>
            <strong id="tour-title">{t(step.title)}</strong>
            <p>{t(step.body)}</p>
            <StepActions index={index} last={index === total - 1} onMove={setIndex} onDone={onFinish} t={t} />
          </>
        ) : <ConsentStep failed={app.failed} onAnswer={(enabled) => void answer(enabled)} t={t} />}
      </section>
    </dialog>
  );
}

interface StepActionsProps { index: number; last: boolean; onMove: (index: number) => void; onDone: () => void; t: Translate }

function StepActions({ index, last, onMove, onDone, t }: StepActionsProps) {
  return (
    <footer className="tour__actions">
      {index > 0 && <button className="button button--secondary" type="button" onClick={() => onMove(index - 1)}>{t("tour.back")}</button>}
      <button className="button button--primary" type="button" data-main onClick={() => (last ? onDone() : onMove(index + 1))}>{t(last ? "tour.done" : "tour.next")}</button>
    </footer>
  );
}

/** The one statistics question: two equal answers and what each one means. */
function ConsentStep({ failed, onAnswer, t }: { failed: boolean; onAnswer: (enabled: boolean) => void; t: Translate }) {
  return (
    <>
      <strong id="tour-title">{t("consent.title").replace("{product}", PRODUCT)}</strong>
      <p>{t("consent.body").replace("{product}", PRODUCT)}</p>
      <p className="tour__note">{t("consent.updates")}</p>
      {failed && <p className="tour__error" role="alert">{t("settingSaveFailed")}</p>}
      <footer className="tour__actions tour__actions--equal">
        <button className="button button--secondary" type="button" data-main onClick={() => onAnswer(false)}>{t("consent.no")}</button>
        <button className="button button--secondary" type="button" onClick={() => onAnswer(true)}>{t("consent.yes")}</button>
      </footer>
    </>
  );
}
