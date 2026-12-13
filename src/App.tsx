import { listen } from "@tauri-apps/api/event";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  type KeyboardEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { api, type Result, type Status } from "./api";
import { badgeOf, describe } from "./describe";
import { canOpenMenu, menuEntries, menuKey } from "./actionsMenu";
import { choiceOf, completes, footerActions } from "./footer";
import { appIconUrl } from "./icons";
import { flatten, groupResults } from "./groups";
import { helpTopicOf } from "./help";
import { HotkeyNotice } from "./HotkeyNotice";
import { type Key, type Message, t, toMessage } from "./i18n";
import { appendChunk, type Job } from "./job";
import { PreviewPane } from "./PreviewPane";
import { PREVIEW_DELAY_MS, type PreviewData, previewable, WIDE_WIDTH, windowWidth } from "./preview";
import { moveSelection } from "./selection";
import { applyTheme } from "./theme";

/** The icon of an application; its first letter shows until the icon arrives, or if it never does. */
function Tile({ result, title }: { result: Result; title: string }) {
  const [url, setUrl] = useState<string | null>(null);
  const icon = result.icon;
  useEffect(() => {
    setUrl(null);
    if (!icon) return;
    let outdated = false;
    appIconUrl(icon).then(
      (found) => !outdated && setUrl(found),
      () => undefined,
    );
    return () => {
      outdated = true;
    };
  }, [icon]);
  return url ? (
    <span className="badge icon">
      <img src={url} alt="" width={32} height={32} draggable={false} />
    </span>
  ) : (
    <span className="badge">{badgeOf(result, title)}</span>
  );
}
/** How long the panel takes to appear. */
const OPEN_MS = 140;

/** A quick fade and a slight rise, unless the system asks for less motion. */
function playOpening(element: HTMLElement | null) {
  if (!element || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  element.animate(
    [
      { opacity: 0, transform: "translateY(-6px) scale(0.985)" },
      { opacity: 1, transform: "none" },
    ],
    { duration: OPEN_MS, easing: "cubic-bezier(0.2, 0, 0, 1)" },
  );
}

/** How long "Copied" stays before the launcher closes. */
const NOTICE_MS = 900;

/** The heading above the results of a kind, if it has one. */
const SECTIONS: Partial<Record<Result["kind"], Key>> = {
  keyword: "section.keyword",
  application: "section.application",
  project: "section.project",
  port: "section.port",
  file: "section.file",
  clip: "section.clip",
  snippet: "section.snippet",
  emoji: "section.emoji",
  help: "section.help",
};

export function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Result[]>([]);
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<Message | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [done, setDone] = useState<Message | null>(null);
  const closing = useRef<ReturnType<typeof setTimeout>>(undefined);
  const log = useRef<HTMLPreElement>(null);
  const panel = useRef<HTMLElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const menuInput = useRef<HTMLInputElement>(null);
  // What the preview pane shows, for the result it was asked for.
  const [preview, setPreview] = useState<{ id: string; data: PreviewData | null } | null>(null);
  // The actions menu (Ctrl+K): null while closed.
  const [menu, setMenu] = useState<{ filter: string; index: number } | null>(null);

  const report = useCallback((reason: unknown) => setError(toMessage(reason)), []);
  const locale = status?.locale ?? "en";

  // Screen readers pronounce the text according to this.
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  useEffect(() => {
    if (status) applyTheme(status.theme);
  }, [status]);

  // Start afresh every time the launcher opens.
  useEffect(() => {
    const refresh = () => {
      api.status().then(setStatus, report);
      input.current?.focus();
    };
    refresh();
    const listeners = [
      listen("launcher-shown", () => {
        setQuery("");
        setMenu(null);
        setError(null);
        setDone(null);
        clearTimeout(closing.current);
        playOpening(panel.current);
        // A command that is still running keeps the window until it ends.
        setJob((current) => (current && !current.end ? current : null));
        refresh();
      }),
      listen("settings-changed", refresh),
      listen<{ id: number; name: string }>("run-started", ({ payload }) =>
        setJob({ id: payload.id, name: payload.name, chunks: [], end: null }),
      ),
      listen<{ id: number; stream: "out" | "err"; text: string }>("run-output", ({ payload }) =>
        // Late words of an older command are not the new one's.
        setJob((current) =>
          current?.id === payload.id
            ? { ...current, chunks: appendChunk(current.chunks, payload) }
            : current,
        ),
      ),
      listen<{ id: number; ok: boolean; message: unknown }>("run-finished", ({ payload }) =>
        setJob((current) =>
          current?.id === payload.id
            ? { ...current, end: { ok: payload.ok, message: toMessage(payload.message) } }
            : current,
        ),
      ),
    ];
    return () => {
      for (const listener of listeners) listener.then((stop) => stop(), report);
    };
  }, [report]);

  useEffect(() => {
    // A slow answer must not replace the results of a newer query.
    let outdated = false;
    api.search(query).then((found) => {
      if (outdated) return;
      setResults(found);
      setSelected(0);
      setMenu(null);
    }, report);
    return () => {
      outdated = true;
    };
  }, [query, report]);

  // In the order they are shown, which is not always the order they were found.
  const groups = useMemo(() => groupResults(results), [results]);
  const ordered = useMemo(() => flatten(groups), [groups]);

  // The pane is there while any result can be previewed, so the width does not
  // jump as the selection moves; a command's output has the whole window.
  const previewing = status?.preview === true && !job;
  const width = windowWidth(previewing, ordered);

  // The window is exactly as tall as its content, and as wide as the layout needs.
  // Observing again after a change of width sets the size once more.
  useLayoutEffect(() => {
    const element = panel.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      const size = new LogicalSize(width, element.offsetHeight);
      getCurrentWindow().setSize(size).catch(report);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [report, width]);

  // The arrow keys can go past the visible part of a long list.
  useEffect(() => {
    document.getElementById(`result-${selected}`)?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  // Follows the output as it grows.
  useEffect(() => {
    const element = log.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [job?.chunks, job?.end]);

  const run = (result: Result, choice = 0) => {
    setError(null);
    api.run(result.id, choice).then((ran) => {
      // Picking a command from the list types its keyword, to go on from there.
      if (ran.complete !== null) {
        setQuery(ran.complete);
        input.current?.focus();
      }
      // Something with nothing to see, such as a copy, says it was done and closes.
      if (ran.notice) {
        setDone(ran.notice);
        clearTimeout(closing.current);
        closing.current = setTimeout(() => api.hide().catch(report), NOTICE_MS);
      }
    }, report);
  };

  const active = ordered[selected];
  const previewId = previewing && previewable(active) ? active?.id : undefined;

  // Asked for once the selection rests, and an answer for a result that is no
  // longer selected is dropped.
  useEffect(() => {
    if (!previewId) {
      setPreview(null);
      return;
    }
    let outdated = false;
    const timer = setTimeout(() => {
      api.preview(previewId).then(
        (data) => !outdated && setPreview({ id: previewId, data }),
        () => !outdated && setPreview({ id: previewId, data: null }),
      );
    }, PREVIEW_DELAY_MS);
    return () => {
      outdated = true;
      clearTimeout(timer);
    };
  }, [previewId]);

  const actions = job ? [] : footerActions(active);
  const entries = menu
    ? menuEntries(actions, (action) => t(locale, action.label), menu.filter)
    : [];

  // With nothing typed, the footer tells where the help is.
  const showHelpHint = !job && query === "";

  const closeMenu = () => {
    setMenu(null);
    input.current?.focus();
  };

  // The menu has its own filter field, so typing there filters the actions.
  const onMenuKeyDown = (event: KeyboardEvent) => {
    if (!menu) return;
    const outcome = menuKey(
      { key: event.key, ctrlKey: event.ctrlKey, isComposing: event.nativeEvent.isComposing },
      menu.index,
      entries.length,
    );
    if (outcome.kind !== "none") event.preventDefault();
    // Esc must not reach the launcher, which would close.
    if (outcome.kind !== "none") event.stopPropagation();
    if (outcome.kind === "close") closeMenu();
    else if (outcome.kind === "move") setMenu({ ...menu, index: outcome.index });
    else if (outcome.kind === "run") runEntry(outcome.position);
  };

  const runEntry = (position: number) => {
    const entry = entries[position];
    if (active && entry) run(active, entry.choice);
    closeMenu();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "F1") {
      // Help about the selected result; without one, the list of help pages.
      event.preventDefault();
      if (query.trim() === "" || !active || job) {
        setQuery("?");
      } else {
        api.openHelp(helpTopicOf(active)).catch(report);
      }
    } else if (event.ctrlKey && event.key.toLowerCase() === "i") {
      // Toggles the preview pane, and remembers it.
      event.preventDefault();
      if (status) api.setPreview(!status.preview).then(setStatus, report);
    } else if (event.ctrlKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (canOpenMenu(actions)) setMenu({ filter: "", index: 0 });
    } else if (event.key === "Escape") {
      // The first Esc stops a command that is running; the next one closes.
      (job && !job.end ? api.cancelRun() : api.hide()).catch(report);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setSelected((current) => moveSelection(current, step, ordered.length));
    } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
      const result = job ? undefined : ordered[selected];
      // Ctrl, Shift and Alt choose what else to do with a project: the terminal, Claude Code, VS Code for Windows.
      const choice = choiceOf(result, {
        ctrl: event.ctrlKey,
        shift: event.shiftKey,
        alt: event.altKey,
      });
      if (result) run(result, choice);
    } else if (event.key === "Tab" && !job) {
      // Completes a command, as in a terminal.
      const result = ordered[selected];
      if (completes(result)) {
        event.preventDefault();
        run(result);
      }
    }
  };

  useEffect(() => {
    if (menu) menuInput.current?.focus();
  }, [menu === null]);

  return (
    <main ref={panel} className="panel">
      <div className="search">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
          <circle cx="11" cy="11" r="7" />
          <path d="M20 20l-4-4" />
        </svg>
        <input
          ref={input}
          className="query"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            // Typing again keeps the launcher open, whatever was about to close it.
            clearTimeout(closing.current);
            setDone(null);
            // Typing again leaves the output of a command that has ended.
            if (job?.end) setJob(null);
          }}
          onKeyDown={onKeyDown}
          placeholder={t(locale, "search.placeholder")}
          role="combobox"
          aria-label={t(locale, "search.placeholder")}
          aria-expanded={ordered.length > 0}
          aria-controls="results"
          aria-activedescendant={active ? `result-${selected}` : undefined}
          autoComplete="off"
          spellCheck={false}
          autoFocus
        />
      </div>
      {error && (
        <p className="notice" role="alert">
          {t(locale, error.key, error.params)}
        </p>
      )}
      {done && (
        <p className="done" role="status">
          {t(locale, done.key, done.params)}
        </p>
      )}
      {status?.problem && (
        <HotkeyNotice locale={locale} problem={status.problem} onChange={setStatus} />
      )}
      {job && (
        <section className="job" aria-label={job.name}>
          <p
            className={`job-status ${job.end ? (job.end.ok ? "ok" : "bad") : ""}`}
            role="status"
          >
            {job.end
              ? t(locale, job.end.message.key, job.end.message.params)
              : t(locale, "run.running", { name: job.name })}
          </p>
          <pre ref={log} className="job-output" role="log" tabIndex={0}>
            {job.chunks.length === 0 && job.end
              ? t(locale, "run.noOutput")
              : job.chunks.map((chunk, index) => (
                  // The pieces only ever grow at the end, so the position is stable.
                  <span key={index} className={chunk.stream}>
                    {chunk.text}
                  </span>
                ))}
          </pre>
        </section>
      )}
      <div className={width === WIDE_WIDTH ? "body wide" : "body"}>
      <ul
        id="results"
        className="results"
        role="listbox"
        hidden={job !== null}
        aria-label={t(locale, "search.results")}
      >
        {groups.map((group) => {
          const heading = SECTIONS[group.kind];
          return (
            <li key={group.kind} role="presentation" className="group">
              {heading && <p className="section">{t(locale, heading)}</p>}
              <ul role="presentation">
                {group.results.map((result) => {
                  const index = ordered.indexOf(result);
                  const { title, subtitle } = describe(result, locale);
                  return (
                    <li
                      key={result.id}
                      id={`result-${index}`}
                      role="option"
                      data-kind={result.kind}
                      aria-selected={index === selected}
                      onMouseMove={() => setSelected(index)}
                      // Keeps the focus in the input.
                      onMouseDown={(event) => event.preventDefault()}
                      onClick={() => run(result)}
                    >
                      <Tile result={result} title={title} />
                      <span className="text">
                        <span className="title">{title}</span>
                        <span className="subtitle">{subtitle}</span>
                      </span>
                    </li>
                  );
                })}
              </ul>
            </li>
          );
        })}
      </ul>
      {previewing && width === WIDE_WIDTH && (
        <PreviewPane locale={locale} data={!previewId ? null : preview?.id === previewId ? preview.data : undefined} />
      )}
      </div>
      {!job && query.trim() !== "" && ordered.length === 0 && (
        <div className="empty" role="status">
          <svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="M20 20l-4-4M8.5 11h5" />
          </svg>
          <p className="empty-title">{t(locale, "search.empty")}</p>
          <p className="empty-hint">{t(locale, "search.emptyHint")}</p>
        </div>
      )}
      {(actions.length > 0 || showHelpHint) && (
        <footer className="footer">
          <ul className="actions">
            {actions.map((action, index) => (
              <li key={action.label} className={index === 0 ? "primary" : undefined}>
                <span>{t(locale, action.label)}</span>
                {action.keys.map((key) => (
                  <kbd key={key}>{key}</kbd>
                ))}
              </li>
            ))}
          </ul>
          <div className="footer-end">
            {showHelpHint && (
              <button
                type="button"
                className="footer-button"
                // Keeps the focus where it is.
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => {
                  setQuery("?");
                  input.current?.focus();
                }}
              >
                <span>{t(locale, "footer.help")}</span>
                <kbd>?</kbd>
              </button>
            )}
            {previewable(active) && (
              <button
                type="button"
                className="footer-button"
                aria-pressed={status?.preview === true}
                // Keeps the focus where it is.
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => status && api.setPreview(!status.preview).then(setStatus, report)}
              >
                <span>{t(locale, "footer.preview")}</span>
                <kbd>Ctrl</kbd>
                <kbd>I</kbd>
              </button>
            )}
            {canOpenMenu(actions) && (
              <button
                type="button"
                className="footer-button"
                aria-haspopup="menu"
                aria-expanded={menu !== null}
                // Keeps the focus where it is.
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => (menu ? closeMenu() : setMenu({ filter: "", index: 0 }))}
              >
                <span>{t(locale, "footer.actions")}</span>
                <kbd>Ctrl</kbd>
                <kbd>K</kbd>
              </button>
            )}
          </div>
        </footer>
      )}
      {menu && (
        <div className="menu" role="menu" aria-label={t(locale, "footer.actions")}>
          <ul>
            {entries.map((entry, position) => (
              <li
                key={entry.choice}
                role="menuitem"
                aria-selected={position === menu.index}
                onMouseMove={() => setMenu({ ...menu, index: position })}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => runEntry(position)}
              >
                <span>{entry.text}</span>
                <span className="menu-keys">
                  {entry.action.keys.map((key) => (
                    <kbd key={key}>{key}</kbd>
                  ))}
                </span>
              </li>
            ))}
            {entries.length === 0 && (
              <li className="menu-empty" role="none">
                {t(locale, "footer.actionsEmpty")}
              </li>
            )}
          </ul>
          <input
            ref={menuInput}
            className="menu-filter"
            value={menu.filter}
            onChange={(event) => setMenu({ filter: event.target.value, index: 0 })}
            onKeyDown={onMenuKeyDown}
            onBlur={() => setMenu(null)}
            placeholder={t(locale, "footer.actionsFilter")}
            aria-label={t(locale, "footer.actionsFilter")}
            autoComplete="off"
            spellCheck={false}
          />
        </div>
      )}
    </main>
  );
}
