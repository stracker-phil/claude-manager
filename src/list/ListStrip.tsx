import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ArrowDownWideNarrow, Plus, Search, Zap } from "lucide-react";
import type { ListView } from "../api";
import { runPageCommand, runVia, SearchField } from "@burrow/ui";
import { restoreFocus } from "../lib/focus";
import { useList } from "./state";

/** The search field, in the titles' place while it is open. Esc clears and closes it. */
function ListSearch({ onClose }: { onClose: () => void }) {
  const search = useList((s) => s.search);
  const setSearch = useList((s) => s.setSearch);
  const focusRequest = useList((s) => s.searchFocus);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [focusRequest]);
  // Captured, since Burrow's field keeps the Esc that clears it to itself.
  const closeOnEscape = (e: KeyboardEvent) => {
    // WebKit reports the key press that ends a composition with `isComposing` false and key code 229.
    if (e.key !== "Escape" || e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
    e.stopPropagation();
    setSearch("");
    onClose();
    restoreFocus();
  };
  const closeWhenEmpty = () => {
    if (!useList.getState().search) onClose();
  };
  return (
    <div className="list-search" onKeyDownCapture={closeOnEscape} onBlur={closeWhenEmpty}>
      <SearchField inputRef={field} label="Search" placeholder="Search this list" value={search} onChange={setSearch} />
    </div>
  );
}

/** The sidebar selection's name and what it holds, from Rust's list view. */
function Titles({ view }: { view?: ListView }) {
  return (
    <div className="list-head__titles">
      <span className="list-head__title" title={view?.title}>{view?.title}</span>
      <span className="list-head__subtitle" title={view?.subtitle}>{view?.subtitle}</span>
    </div>
  );
}

/** A round header button; a toggle shows its state by color only, so it keeps its size (docs/ux.md → Stable
 *  controls). Its tooltip ends with the key of the menu item `command`. */
function HeadButton({ label, tip, command, pressed, disabled, className, keepsFocus, onClick, children }: {
  label: string;
  tip: string;
  command: string;
  pressed?: boolean;
  disabled?: boolean;
  className?: string;
  /** A press leaves the focus where it is (the search field stays open while its button closes it). */
  keepsFocus?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={`icon-btn list-head__btn${className ? ` ${className}` : ""}`}
      aria-label={label}
      aria-pressed={pressed}
      title={tip}
      data-command={command}
      disabled={disabled}
      onMouseDown={keepsFocus ? (e) => e.preventDefault() : undefined}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

/** New Item… in Sources and Types mode, New File… (off without a file or folder to start from) in Files mode. */
function NewButton() {
  const files = useList((s) => s.mode === "files");
  // Rust marks the rows New File can start from.
  const offered = useList((s) => !!s.selectedRow?.newFile);
  const [command, label, tip] = files
    ? ["file.new", "New File…", "Create a file in the selected file's folder"]
    : ["item.new", "New Item…", "Create a skill, agent, rule or other item"];
  return (
    <HeadButton
      label={label}
      tip={tip}
      command={`page:${command}`}
      className="list-head__new"
      disabled={files && !offered}
      onClick={() => runVia("button", () => runPageCommand(command))}
    >
      <Plus size={16} aria-hidden />
    </HeadButton>
  );
}

/** The list pane's header: the selection's title and subtitle (or the search field), then New, Search, Every Session
 *  Only and Sort by Cost, each in its own slot. */
export function ListStrip({ view }: { view?: ListView }) {
  const search = useList((s) => s.search);
  const setSearch = useList((s) => s.setSearch);
  const focusRequest = useList((s) => s.searchFocus);
  const everySessionOnly = useList((s) => s.everySessionOnly);
  const sortByCost = useList((s) => s.sortByCost);
  const toggleEverySessionOnly = useList((s) => s.toggleEverySessionOnly);
  const toggleSortByCost = useList((s) => s.toggleSortByCost);
  const [opened, setOpened] = useState(false);
  const searching = opened || search !== "";
  // ⌘F opens the field; the field takes the focus when it mounts.
  useEffect(() => {
    if (focusRequest > 0) setOpened(true);
  }, [focusRequest]);
  const toggleSearch = () => {
    if (!searching) {
      setOpened(true);
      return;
    }
    setSearch("");
    setOpened(false);
    restoreFocus();
  };
  return (
    <>
      <div className="list-head">
        {searching ? <ListSearch onClose={() => setOpened(false)} /> : <Titles view={view} />}
      </div>
      <NewButton />
      <HeadButton
        label="Search"
        tip="Search this list"
        command="page:list.search"
        pressed={searching}
        className="list-toggle"
        keepsFocus
        onClick={toggleSearch}
      >
        <Search size={15} aria-hidden />
      </HeadButton>
      <HeadButton
        label="Every Session Only"
        tip="Every Session Only"
        command="page:list.everySessionOnly"
        pressed={everySessionOnly}
        className="list-toggle"
        onClick={toggleEverySessionOnly}
      >
        <Zap size={15} aria-hidden />
      </HeadButton>
      <HeadButton
        label="Sort by Cost"
        tip="Sort by Cost"
        command="page:list.sortByCost"
        pressed={sortByCost}
        className="list-toggle"
        onClick={toggleSortByCost}
      >
        <ArrowDownWideNarrow size={15} aria-hidden />
      </HeadButton>
    </>
  );
}
