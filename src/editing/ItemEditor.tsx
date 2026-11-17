import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { api, type Draft, type DraftCheck, type EditForm, type FieldError, type Issue, type ItemDetail } from "../api";
import { KindLine } from "../detail/KindLine";
import { usePublishIssues, useRevealInEditing } from "../issues/reveal";
import { ISSUE_PLACE } from "../issues/places";
import { AutoTextarea, FieldMessage } from "./controls";
import { EditableProperties } from "./EditableProperties";
import { MarkdownSourceEditor, type RangeRequest } from "./MarkdownSourceEditor";
import type { IssueMark } from "./sourceView";
import { checkIssues, editingIssues, errorFor, fieldValue, issuesFor, unplacedIssues, useEditor, withField, withText, type FieldErrors } from "./state";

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

/** Every issue of the draft for Next Issue: the check's errors (or the one the last save was refused with), then
 *  its warnings and hints. */
function useDraftIssues(row: string, check: DraftCheck | null, saveError: FieldError | null) {
  const issues = useMemo((): Issue[] => {
    const errors = check?.errors ?? [];
    const refused = saveError && !errors.some((error) => error.field === saveError.field) ? [saveError] : [];
    return editingIssues([...errors, ...refused], checkIssues(check));
  }, [check, saveError]);
  usePublishIssues(row, issues);
}

function useBodyMarks(check: DraftCheck | null, field: string): IssueMark[] {
  return useMemo(
    () => issuesFor(check, field).flatMap((issue) => (issue.ranges ?? []).map((range) => ({ ...range, severity: issue.severity }))),
    [check, field],
  );
}

/** Next Issue while editing: the body's issues become a range for the source editor to select (its start without
 *  a range); the other fields are focused by `useRevealInEditing`. */
function useEditorReveal(article: RefObject<HTMLElement | null>): RangeRequest | null {
  const [reveal, setReveal] = useState<RangeRequest | null>(null);
  useRevealInEditing(article, (issue) => {
    const range = issue.ranges?.[0] ?? { from: 0, to: 0 };
    setReveal((last) => ({ ...range, count: (last?.count ?? 0) + 1 }));
  });
  return reveal;
}

/** The editor's head: kind line, the title and description as editors with their messages, the cost change and
 *  the issues about no field. */
function EditorHeader({ form, draft, detail, errors }: { form: EditForm; draft: Draft; detail: ItemDetail | undefined; errors: FieldErrors }) {
  const setDraft = useEditor((s) => s.setDraft);
  const { check } = errors;
  const titleSpec = form.specs.find((spec) => spec.key === form.titleField);
  const descriptionSpec = form.specs.find((spec) => spec.key === DESCRIPTION_KEY);
  const title = titleSpec && fieldValue(draft, titleSpec.key);
  const description = descriptionSpec && fieldValue(draft, descriptionSpec.key);
  const kind = [form.kindLabel, detail?.sourceLabel, "Editing"].filter(Boolean).join(" · ");
  const unplaced = unplacedIssues(check);
  return (
    <header className="detail-head">
      <KindLine icon={detail?.icon} kind={kind} shortPath={detail?.shortPath ?? form.displayPath} path={detail?.path} />
      {titleSpec && title?.kind === "text" ? (
        <input
          className={`edit-title${errorFor(errors, titleSpec.key) ? " edit-control--invalid" : ""}`}
          aria-label={titleSpec.label}
          data-issue-field={titleSpec.key}
          value={title.text}
          spellCheck={false}
          onChange={(e) => setDraft(withField(draft, titleSpec.key, { kind: "text", text: e.target.value }))}
        />
      ) : (
        <h2 className="detail-head__title" title={form.title}>
          {form.title}
        </h2>
      )}
      {titleSpec && <FieldMessage error={errorFor(errors, titleSpec.key)} issues={issuesFor(check, titleSpec.key)} />}
      {descriptionSpec && description?.kind === "text" && (
        <>
          <AutoTextarea
            className={`edit-lead${errorFor(errors, DESCRIPTION_KEY) ? " edit-control--invalid" : ""}`}
            aria-label={descriptionSpec.label}
            data-issue-field={DESCRIPTION_KEY}
            placeholder={descriptionSpec.description}
            value={description.text}
            onChange={(e) => setDraft(withField(draft, DESCRIPTION_KEY, { kind: "text", text: e.target.value }))}
          />
          <FieldMessage error={errorFor(errors, DESCRIPTION_KEY)} issues={issuesFor(check, DESCRIPTION_KEY)} />
        </>
      )}
      <p className="detail-head__cost" aria-live="polite">
        {check?.cost?.text ?? " "}
      </p>
      {unplaced.length > 0 && (
        <div className="edit-unplaced" data-issue-field={ISSUE_PLACE.unplaced}>
          <FieldMessage error={undefined} issues={unplaced} />
        </div>
      )}
    </header>
  );
}

/** The detail pane while editing: title, description, properties and body as editors, with Rust's errors, warnings
 *  and hints under each. */
export function ItemEditor({ form, draft, detail }: { form: EditForm; draft: Draft; detail: ItemDetail | undefined }) {
  const check = useEditor((s) => s.check);
  const saveError = useEditor((s) => s.saveError);
  const setDraft = useEditor((s) => s.setDraft);
  useDraftCheck(form, draft);
  useDraftIssues(form.id, check, saveError);
  const article = useRef<HTMLElement>(null);
  const reveal = useEditorReveal(article);
  const errors: FieldErrors = { check, saveError };
  const tableSpecs = form.specs.filter((spec) => spec.key !== form.titleField && spec.key !== DESCRIPTION_KEY);
  const text = draft.kind === "markdown" ? draft.body : draft.text;
  const textField = draft.kind === "markdown" ? ISSUE_PLACE.body : ISSUE_PLACE.text;
  const marks = useBodyMarks(check, textField);
  return (
    <article ref={article} className="detail detail--editing" aria-label={`Editing ${form.title}`}>
      <EditorHeader form={form} draft={draft} detail={detail} errors={errors} />
      {tableSpecs.length + form.kept.length > 0 && (
        <EditableProperties
          specs={tableSpecs}
          kept={form.kept}
          draft={draft}
          errors={errors}
          onChange={(key, value) => setDraft(withField(draft, key, value))}
        />
      )}
      <MarkdownSourceEditor
        className="edit-body"
        label={draft.kind === "markdown" ? "Body" : "Text"}
        language={form.language}
        invalid={!!errorFor(errors, textField)}
        marks={marks}
        reveal={reveal}
        value={text}
        onChange={(next) => setDraft(withText(draft, next))}
      />
      <FieldMessage error={errorFor(errors, textField)} issues={issuesFor(check, textField)} />
    </article>
  );
}
