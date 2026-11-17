import { useEffect } from "react";
import { api, type Draft, type EditForm, type ItemDetail } from "../api";
import { GlyphIcon } from "../lib/icons";
import { AutoTextarea, FieldMessage } from "./controls";
import { EditableProperties } from "./EditableProperties";
import { errorFor, fieldValue, useEditor, withField, withText, type FieldErrors } from "./state";

const CHECK_DELAY_MS = 200;
const DESCRIPTION_KEY = "description";

/** Asks Rust for the draft's errors and cost change once typing pauses. */
function useDraftCheck(form: EditForm, draft: Draft) {
  useEffect(() => {
    if (draft === form.draft) {
      useEditor.getState().setCheck(form.check);
      return;
    }
    const timer = setTimeout(() => {
      api
        .checkDraft(form.id, draft)
        .then((check) => {
          if (useEditor.getState().draft === draft) useEditor.getState().setCheck(check);
        })
        .catch(() => {});
    }, CHECK_DELAY_MS);
    return () => clearTimeout(timer);
  }, [form, draft]);
}

/** The detail pane while editing: title, description, properties and body as editors, with Rust's errors. */
export function ItemEditor({ form, draft, detail }: { form: EditForm; draft: Draft; detail: ItemDetail | undefined }) {
  const check = useEditor((s) => s.check);
  const saveError = useEditor((s) => s.saveError);
  const setDraft = useEditor((s) => s.setDraft);
  useDraftCheck(form, draft);
  const errors: FieldErrors = { check, saveError };
  const titleSpec = form.specs.find((spec) => spec.key === form.titleField);
  const descriptionSpec = form.specs.find((spec) => spec.key === DESCRIPTION_KEY);
  const tableSpecs = form.specs.filter((spec) => spec !== titleSpec && spec !== descriptionSpec);
  const title = titleSpec && fieldValue(draft, titleSpec.key);
  const description = descriptionSpec && fieldValue(draft, descriptionSpec.key);
  const text = draft.kind === "markdown" ? draft.body : draft.text;
  const textField = draft.kind === "markdown" ? "body" : "text";
  const kind = [form.kindLabel, detail?.sourceLabel, "Editing"].filter(Boolean).join(" · ");
  return (
    <article className="detail detail--editing" aria-label={`Editing ${form.title}`}>
      <header className="detail-head">
        <div className="detail-head__kind">
          {detail && <GlyphIcon icon={detail.icon} size={14} />}
          <span>{kind}</span>
        </div>
        {titleSpec && title?.kind === "text" ? (
          <input
            className={`edit-title${errorFor(errors, titleSpec.key) ? " edit-control--invalid" : ""}`}
            aria-label={titleSpec.label}
            value={title.text}
            spellCheck={false}
            onChange={(e) => setDraft(withField(draft, titleSpec.key, { kind: "text", text: e.target.value }))}
          />
        ) : (
          <h2 className="detail-head__title" title={form.title}>
            {form.title}
          </h2>
        )}
        {titleSpec && <FieldMessage error={errorFor(errors, titleSpec.key)} />}
        {descriptionSpec && description?.kind === "text" && (
          <>
            <AutoTextarea
              className={`edit-lead${errorFor(errors, DESCRIPTION_KEY) ? " edit-control--invalid" : ""}`}
              aria-label={descriptionSpec.label}
              placeholder={descriptionSpec.description}
              value={description.text}
              onChange={(e) => setDraft(withField(draft, DESCRIPTION_KEY, { kind: "text", text: e.target.value }))}
            />
            <FieldMessage error={errorFor(errors, DESCRIPTION_KEY)} />
          </>
        )}
        <p className="detail-head__cost" aria-live="polite">
          {check?.cost?.text ?? " "}
        </p>
      </header>
      {tableSpecs.length + form.kept.length > 0 && (
        <EditableProperties
          specs={tableSpecs}
          kept={form.kept}
          draft={draft}
          errors={errors}
          onChange={(key, value) => setDraft(withField(draft, key, value))}
        />
      )}
      <AutoTextarea
        className={`edit-body${errorFor(errors, textField) ? " edit-control--invalid" : ""}`}
        aria-label={draft.kind === "markdown" ? "Body" : "Text"}
        value={text}
        spellCheck={false}
        onChange={(e) => setDraft(withText(draft, e.target.value))}
      />
      <FieldMessage error={errorFor(errors, textField)} />
      <p className="detail-path" title={detail?.path ?? undefined}>
        {form.displayPath}
      </p>
    </article>
  );
}
