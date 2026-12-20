import { useState } from "react";
import type { Translate } from "../../i18n";
import { openLink, type AboutLink, type AppSettingsView } from "../../shared/commands";
import { BrandMark } from "../BrandMark";
import { Icon, type IconName } from "../Icon";
import { FeedbackForm } from "./FeedbackForm";
import { hasBundledLicences, LicencesView } from "./LicencesView";

const links: { link: AboutLink; icon: IconName; label: "about.site" | "updateNotes" | "aboutSource" | "about.licences" | "aboutLicense" | "about.privacy" | "about.legal" }[] = [
  { link: "site", icon: "globe", label: "about.site" },
  { link: "notes", icon: "file-text", label: "updateNotes" },
  { link: "source", icon: "file-code", label: "aboutSource" },
  { link: "license", icon: "scale", label: "aboutLicense" },
  { link: "licences", icon: "book-open", label: "about.licences" },
  { link: "privacy", icon: "eye-off", label: "about.privacy" },
  { link: "legal", icon: "building", label: "about.legal" },
];

interface AboutProps { settings: AppSettingsView | null; locale: string; t: Translate }

/** About (about-content): name, version and channel, by ProAnima, links, details, feedback. */
export function AboutSection({ settings, locale, t }: AboutProps) {
  const [copied, setCopied] = useState(false);
  const [licences, setLicences] = useState(false);
  const version = settings?.version ?? "";
  // The build number beside the version (about-version): the commit it was made from.
  const build = settings?.build ? ` (${settings.build})` : "";
  const channel = settings && settings.updatesChannel !== "stable" ? ` · ${t("settings.updates.beta")}` : "";
  const details = `VDS Guardian ${version}${build}${channel}\nSystem: ${settings ? `${settings.os} ${settings.arch}` : "unknown"}\nLanguage: ${locale}\n`;
  const copy = () => void navigator.clipboard.writeText(details).then(() => setCopied(true), () => setCopied(false));
  const open = (link: AboutLink) => (link === "licences" && hasBundledLicences ? setLicences(true) : void openLink(link, locale, version));
  if (licences) return <LicencesView onBack={() => setLicences(false)} t={t} />;
  return (
    <div className="settings-group">
      <div className="about-head">
        <BrandMark label="VDS Guardian" />
        <div>
          <strong>VDS Guardian</strong>
          <small>{t("about.version").replace("{version}", `${version}${build}`)}{channel} · by ProAnima</small>
          <small>© 2026 ProAnima Studio</small>
        </div>
      </div>
      <div className="about-links">
        {links.map(({ link, icon, label }) => (
          <button key={link} className="text-button" type="button" onClick={() => open(link)}><Icon name={icon} size={16} />{t(label)}</button>
        ))}
        <button className="text-button" type="button" onClick={copy}><Icon name={copied ? "check" : "copy"} size={16} />{copied ? t("aboutCopied") : t("about.copy")}</button>
      </div>
      <FeedbackForm locale={locale} t={t} />
    </div>
  );
}
