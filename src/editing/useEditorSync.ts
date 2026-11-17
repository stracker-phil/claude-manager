import { useEffect } from "react";
import { api } from "../api";
import { revertList, useList } from "../list/state";
import { confirmDiscard } from "./actions";
import { isDirty, useEditor } from "./state";

export function useEditorSync() {
  useRestoredReviewLayout();
  useUnsavedChangesSync();
  useSelectionGuard();
  useEnvironmentChangeGuard();
}

function useRestoredReviewLayout() {
  useEffect(() => {
    let alive = true;
    void api
      .reviewLayout()
      .then((layout) => alive && useEditor.setState({ layout }))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
}

/** Tells Rust whether there are unsaved changes, so closing the window or opening a project asks first. */
function useUnsavedChangesSync() {
  useEffect(() => {
    let unsaved = false;
    return useEditor.subscribe((state) => {
      const dirty = isDirty(state);
      if (dirty === unsaved) return;
      unsaved = dirty;
      void api.setUnsavedChanges(dirty).catch(() => {});
    });
  }, []);
}

/** Ends editing when the selection leaves the edited row; with changes, stays on the row and asks first. */
function useSelectionGuard() {
  useEffect(
    // Every way of selecting (clicks, keys, Back, Go To, links in the overview) ends up here.
    () =>
      useList.subscribe((state, before) => {
        const editor = useEditor.getState();
        const id = editor.form?.id;
        if (!id || before.selected !== id || state.selected === id) return;
        if (!isDirty(editor)) {
          editor.close();
          return;
        }
        revertList(before);
        void confirmDiscard().then((discard) => {
          if (!discard) return;
          useEditor.getState().close();
          revertList(state);
        });
      }),
    [],
  );
}

/** Ends editing when another environment opens. */
function useEnvironmentChangeGuard() {
  useEffect(() => {
    const stop = api.on("environment_changed", (change) => {
      if (change === "selection") useEditor.getState().close();
    });
    return () => void stop.then((unlisten) => unlisten());
  }, []);
}
