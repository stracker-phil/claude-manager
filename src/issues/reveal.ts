import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { Issue } from "../api";
import { ISSUE_PLACE } from "./places";
import { useIssues } from "./state";

const FLASH_ATTRIBUTE = "data-flash";
const BODY_FIELDS: string[] = [ISSUE_PLACE.body, ISSUE_PLACE.text];

/** Publishes the shown row's issues while the view is mounted; unmounting says no item shows. */
export function usePublishIssues(row: string, issues: Issue[]) {
  useEffect(() => {
    useIssues.getState().publish(row, issues);
  }, [row, issues]);
  useEffect(() => () => useIssues.getState().publish(null, []), []);
}

/** Runs `show` for each Next Issue request after the view mounted. */
function useIssueRequests(show: (issue: Issue) => void) {
  const latest = useRef(show);
  useLayoutEffect(() => {
    latest.current = show;
  });
  useEffect(() => {
    let last = useIssues.getState().request?.count ?? 0;
    return useIssues.subscribe((s) => {
      if (!s.request || s.request.count === last) return;
      last = s.request.count;
      latest.current(s.request.issue);
    });
  }, []);
}

/** A brief wash over `element`; showing it again restarts the wash. */
function flash(element: HTMLElement) {
  element.removeAttribute(FLASH_ATTRIBUTE);
  void element.offsetWidth;
  element.setAttribute(FLASH_ATTRIBUTE, "");
  element.addEventListener("animationend", () => element.removeAttribute(FLASH_ATTRIBUTE), { once: true });
}

const byField = (root: HTMLElement, field: string) => root.querySelector<HTMLElement>(`[data-issue-field="${CSS.escape(field)}"]`);

/** Scrolls `target` to the middle and washes it. */
function showPlace(target: HTMLElement) {
  target.scrollIntoView?.({ block: "center" });
  flash(target);
}

/** Reading: scrolls to the issue's property row, title, description or body caption and washes it briefly; an
 *  issue without a place there shows the fact row's count. */
export function useRevealInReading(article: RefObject<HTMLElement | null>) {
  useIssueRequests((issue) => {
    const root = article.current;
    if (!root) return;
    const target = (issue.field && byField(root, issue.field)) || byField(root, ISSUE_PLACE.facts);
    if (target) showPlace(target);
  });
}

/** Editing: the body's range is selected by `selectBody`; any other field's control takes the focus; an issue about
 *  no field of the form shows the head's list of them. */
export function useRevealInEditing(article: RefObject<HTMLElement | null>, selectBody: (issue: Issue) => void) {
  useIssueRequests((issue) => {
    const root = article.current;
    if (!root) return;
    if (issue.field && BODY_FIELDS.includes(issue.field)) {
      selectBody(issue);
      return;
    }
    const target = issue.field ? byField(root, issue.field) : null;
    if (!target) {
      const unplaced = byField(root, ISSUE_PLACE.unplaced);
      if (unplaced) showPlace(unplaced);
      return;
    }
    const control = target.matches("input, textarea, select, button") ? target : target.querySelector<HTMLElement>("input, textarea, select, button");
    target.scrollIntoView?.({ block: "center" });
    control?.focus({ preventScroll: true });
  });
}
