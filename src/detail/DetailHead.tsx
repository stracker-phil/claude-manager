import type { ReactNode } from "react";

/** The head of a detail page that isn't an item's: its kind, title, then lines such as a slug, cost or lead. */
export function DetailHead({ kind, title, titleClassName, children }: {
  kind: string;
  title: string;
  titleClassName?: string;
  children?: ReactNode;
}) {
  return (
    <header className="detail-head">
      <div className="detail-head__kind">
        <span>{kind}</span>
      </div>
      <h2 className={titleClassName ? `detail-head__title ${titleClassName}` : "detail-head__title"}>{title}</h2>
      {children}
    </header>
  );
}
