import { listen } from "@tauri-apps/api/event";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type KeyboardEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type Result, type Status } from "./api";
import { HotkeyNotice } from "./HotkeyNotice";
import { type Message, t, toMessage } from "./i18n";
import { moveSelection } from "./selection";

const WIDTH = 680;

export function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Result[]>([]);
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<Message | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const panel = useRef<HTMLElement>(null);
  const input = useRef<HTMLInputElement>(null);

  const report = useCallback((reason: unknown) => setError(toMessage(reason)), []);
  const locale = status?.locale ?? "en";

  // Screen readers pronounce the text according to this.
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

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
        setError(null);
        refresh();
      }),
      listen("settings-changed", refresh),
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
    }, report);
    return () => {
      outdated = true;
    };
  }, [query, report]);

  // The window is exactly as tall as its content.
  useLayoutEffect(() => {
    const element = panel.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      const size = new LogicalSize(WIDTH, element.offsetHeight);
      getCurrentWindow().setSize(size).catch(report);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [report]);

  const run = (result: Result) => {
    setError(null);
    api.run(result.id).catch(report);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      api.hide().catch(report);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setSelected((current) => moveSelection(current, step, results.length));
    } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
      const result = results[selected];
      if (result) run(result);
    }
  };

  const active = results[selected];

  return (
    <main ref={panel} className="panel">
      <input
        ref={input}
        className="query"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder={t(locale, "search.placeholder")}
        role="combobox"
        aria-label={t(locale, "search.placeholder")}
        aria-expanded={results.length > 0}
        aria-controls="results"
        aria-activedescendant={active ? `result-${selected}` : undefined}
        autoComplete="off"
        spellCheck={false}
        autoFocus
      />
      {error && (
        <p className="notice" role="alert">
          {t(locale, error.key, error.params)}
        </p>
      )}
      {status?.problem && (
        <HotkeyNotice locale={locale} problem={status.problem} onChange={setStatus} />
      )}
      <ul id="results" className="results" role="listbox" aria-label={t(locale, "search.results")}>
        {results.map((result, index) => (
          <li
            key={result.id}
            id={`result-${index}`}
            role="option"
            aria-selected={index === selected}
            onMouseMove={() => setSelected(index)}
            // Keeps the focus in the input.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => run(result)}
          >
            <span className="title">{result.title}</span>
            <span className="subtitle">{t(locale, `result.${result.kind}`)}</span>
          </li>
        ))}
      </ul>
      {query.trim() !== "" && results.length === 0 && (
        <p className="empty">{t(locale, "search.empty")}</p>
      )}
    </main>
  );
}
