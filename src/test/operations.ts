import type { Landing, LandingRow, NewFileForm, NewItemForm, Operation, OperationCheck, PlaceInfo, PlaceRef, TransferForm } from "../api";
import { goToItem } from "./goTo";
import { FOLDER_ID, FOLDER_PATH } from "./listView";

export const USER_PLACE: PlaceRef = { kind: "user", root: "/Users/demo/.claude" };
export const PROJECT_PLACE: PlaceRef = { kind: "project", root: "/Users/demo/work/northwind-notes" };
export const LOCAL_PLACE: PlaceRef = { kind: "projectLocal", root: "/Users/demo/work/northwind-notes" };

/** A place as the pickers list it; `patch` overrides any field. */
export function placeInfo(patch: Partial<PlaceInfo> = {}): PlaceInfo {
  return { place: USER_PLACE, label: "User · Default", displayPath: "~/.claude", current: true, claudeMdOnly: false, ...patch };
}

/** The places of a user with an open project: User, Project, and Project (Only You), which takes CLAUDE.md only. */
export const PLACES: PlaceInfo[] = [
  placeInfo(),
  placeInfo({ place: PROJECT_PLACE, label: "Project · northwind-notes", displayPath: "~/work/northwind-notes" }),
  placeInfo({ place: LOCAL_PLACE, label: "Project (Only You) · northwind-notes", displayPath: "~/work/northwind-notes", claudeMdOnly: true }),
];

/** What Rust's check says of a sheet nothing blocks; `patch` overrides any field. */
export function operationCheck(patch: Partial<OperationCheck> = {}): OperationCheck {
  return { target: null, errors: [], warning: null, ...patch };
}

/** The New Item sheet's start: a skill in the User place. */
export function newItemForm(patch: Partial<NewItemForm> = {}): NewItemForm {
  return {
    types: [
      { type: "skill", label: "Skill" },
      { type: "agent", label: "Agent" },
      { type: "rule", label: "Rule" },
      { type: "outputStyle", label: "Output Style" },
      { type: "claudeMd", label: "CLAUDE.md" },
    ],
    places: PLACES,
    type: "skill",
    place: USER_PLACE,
    check: operationCheck({ errors: [{ field: "name", message: "Give it a name" }] }),
    ...patch,
  };
}

/** The sheet of the operation on the Release Notes skill; `patch` overrides any field. */
export function transferForm(patch: Partial<TransferForm> = {}): TransferForm {
  const operation: Operation = patch.operation ?? "duplicate";
  const base: Record<Operation, Partial<TransferForm>> = {
    duplicate: { title: "Duplicate Release Notes", action: "Duplicate", name: "release-notes-copy", nameEditable: true, places: PLACES, place: USER_PLACE },
    move: { title: "Move Release Notes", action: "Move", name: "release-notes", nameEditable: false, places: PLACES, place: PROJECT_PLACE },
    rename: { title: "Rename Release Notes", action: "Rename", name: "release-notes", nameEditable: true, places: [], place: null },
    convert: { title: "Convert Release Notes to a Skill", action: "Convert", name: "release-notes", nameEditable: true, places: [], place: null },
  };
  return {
    operation,
    id: "skill:release-notes",
    title: "",
    action: "",
    name: "",
    nameEditable: true,
    places: [],
    place: null,
    check: operationCheck({ target: "~/.claude/skills/release-notes-copy/SKILL.md" }),
    ...base[operation],
    ...patch,
  };
}

/** The New File sheet for the skills folder of the demo list. */
export function newFileForm(patch: Partial<NewFileForm> = {}): NewFileForm {
  return {
    row: FOLDER_ID,
    folder: FOLDER_PATH,
    displayFolder: "~/.claude/skills",
    check: operationCheck({ errors: [{ field: "name", message: "Give it a name" }] }),
    ...patch,
  };
}

/** Where an applied operation landed: a file of the open environment. */
export function landing(patch: Partial<Landing> = {}): Landing {
  return {
    path: "/Users/demo/.claude/skills/release-notes-copy/SKILL.md",
    profile: "/Users/demo/.claude",
    project: "/Users/demo/work/northwind-notes",
    label: "User · Default",
    inCurrent: true,
    message: "Duplicate Release Notes",
    ...patch,
  };
}

/** The row for a landed file: the item it holds. */
export function landingRow(): LandingRow {
  return { kind: "item", item: goToItem({ id: "skill:release-notes-copy", name: "Release Notes Copy", slug: "release-notes-copy" }) };
}
