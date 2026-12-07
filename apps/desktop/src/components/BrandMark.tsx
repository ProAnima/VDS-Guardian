import markUrl from "../brand/vds-guardian-small.svg";

/** The product tile from ProAnima Brand (icons/products/vds-guardian-small.svg, copied by
    scripts/brand-assets.mjs). It is the same dark tile in both themes, like the app icon. */
export function BrandMark({ label }: { label: string }) {
  return <img className="brand__mark" src={markUrl} alt={label} width={28} height={28} draggable={false} />;
}
