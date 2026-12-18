import { useEffect, useState } from "react";
import type { Translate } from "../../i18n";
import { Icon } from "../Icon";

// Written at build time by scripts/third-party.mjs (studio standard `about-third`). A development
// build has no list: the glob is then empty and About opens the notices in the repository instead.
const lists = import.meta.glob<string>("../../generated/third-party-licences.txt", { query: "?raw", import: "default" });
const loadList = Object.values(lists)[0];

export const hasBundledLicences = loadList !== undefined;

/** The licences of everything this build ships, read in place. */
export function LicencesView({ onBack, t }: { onBack: () => void; t: Translate }) {
  const [text, setText] = useState<string>();
  useEffect(() => {
    let live = true;
    loadList?.().then((value) => { if (live) setText(value); }, () => undefined);
    return () => { live = false; };
  }, []);
  return (
    <div className="settings-group licences">
      <button className="text-button" type="button" onClick={onBack}><Icon name="arrow-left" size={16} />{t("tour.back")}</button>
      <strong>{t("about.licences")}</strong>
      <pre className="licences__text" tabIndex={0}>{text ?? "…"}</pre>
    </div>
  );
}
